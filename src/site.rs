//! The web server in front of a panel on this machine: its files get the part for /assets/, the worker and PHP take over the new folder.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Nginx,
    Apache,
    Caddy,
}

/// What a file of a web server says about the panel.
#[derive(Debug, PartialEq)]
pub enum Found {
    /// Not a word about this panel.
    Nothing,
    /// The part is there already.
    There,
    /// The file as it has to be.
    New(String),
    /// It is written in a way byp would rather not touch.
    Unclear,
}

const NGINX: &str = "location ^~ /assets/ {\n    gzip on;\n    gzip_comp_level 5;\n    gzip_min_length 1024;\n    gzip_proxied any;\n    gzip_vary on;\n    gzip_types text/css text/javascript application/javascript application/json image/svg+xml;\n\n    location ~ /\\. {\n        deny all;\n    }\n\n    try_files $uri =404;\n}\n";

/// The same as one line, for a part that is there and does not compress. Only for /assets/: what PHP answers can hold secrets, and
/// their length would give them away.
pub const GZIP: &str = "gzip on; gzip_comp_level 5; gzip_min_length 1024; gzip_proxied any; gzip_vary on; gzip_types text/css text/javascript application/javascript application/json image/svg+xml;";

/// Only the PHP module of Apache knows php_admin_flag. With PHP-FPM that line alone would stop Apache, so PHP files are refused by name too.
const APACHE: &str = "<Directory \"{root}/assets\">\n    AllowOverride None\n    <IfModule mod_php.c>\n        php_admin_flag engine off\n    </IfModule>\n    <FilesMatch \"(^\\.|\\.(php|phar|phtml)$)\">\n        Require all denied\n    </FilesMatch>\n</Directory>\n";

const CADDY: &str = "@assets-dotfiles path_regexp ^/assets/(.*/)?\\.\nrespond @assets-dotfiles 403\n\n@php not path /assets/*\n";

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Nginx => "nginx",
            Kind::Apache => "Apache",
            Kind::Caddy => "Caddy",
        }
    }

    /// The part to put in by hand.
    pub fn part(self, root: &str) -> String {
        match self {
            Kind::Nginx => NGINX.into(),
            Kind::Apache => APACHE.replace("{root}", root),
            Kind::Caddy => format!("{CADDY}php_fastcgi @php ... {{"),
        }
    }

    /// `roots` are the ways to write the panel's public folder.
    pub fn look(self, text: &str, roots: &[String]) -> Found {
        match self {
            Kind::Nginx => nginx(text, roots, NGINX),
            Kind::Apache => apache(text, roots),
            Kind::Caddy => caddy(text, roots),
        }
    }

    fn places(self) -> &'static [&'static str] {
        match self {
            Kind::Nginx => &["/etc/nginx/sites-enabled", "/etc/nginx/conf.d", "/etc/nginx/http.d", "/etc/nginx/nginx.conf"],
            Kind::Apache => &["/etc/apache2/sites-enabled", "/etc/apache2/conf-enabled", "/etc/httpd/conf.d", "/etc/httpd/conf/httpd.conf"],
            Kind::Caddy => &["/etc/caddy/Caddyfile", "/etc/caddy/conf.d", "/etc/caddy/sites-enabled"],
        }
    }

    /// Every file it reads, behind all links, each once.
    pub fn files(self) -> Vec<PathBuf> {
        let mut all = Vec::new();
        for place in self.places().iter().map(Path::new) {
            let inside = std::fs::read_dir(place).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_else(|_| vec![place.to_path_buf()]);
            all.extend(inside.iter().filter_map(|p| std::fs::canonicalize(p).ok()).filter(|p| p.is_file()));
        }
        all.sort();
        all.dedup();
        all
    }

    /// Asks the web server itself whether it understands its files.
    pub fn test(self) -> Result<(), String> {
        match self {
            Kind::Nginx => told("nginx", &["-t"]),
            Kind::Apache => told(apachectl(), &["configtest"]),
            Kind::Caddy => told("caddy", &["validate", "--adapter", "caddyfile", "--config", "/etc/caddy/Caddyfile"]),
        }
    }

    /// Without cutting off anybody.
    pub fn reload(self) -> Result<(), String> {
        match self {
            Kind::Nginx => told("nginx", &["-s", "reload"]),
            Kind::Apache => told(apachectl(), &["graceful"]),
            Kind::Caddy => told("caddy", &["reload", "--adapter", "caddyfile", "--config", "/etc/caddy/Caddyfile"]),
        }
    }
}

fn apachectl() -> &'static str {
    if there("apache2ctl") { "apache2ctl" } else { "apachectl" }
}

/// Where a command is, looked up without running it.
pub fn there(name: &str) -> bool {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path).chain(["/usr/sbin".into(), "/usr/local/sbin".into(), "/usr/local/bin".into()]).any(|d| d.join(name).is_file())
}

/// Runs a command of the machine and gives its last words when it fails.
pub fn told(name: &str, args: &[&str]) -> Result<(), String> {
    say(name, args).map(|_| ())
}

pub fn say(name: &str, args: &[&str]) -> Result<String, String> {
    let done = Command::new(name).args(args).stdin(Stdio::null()).output().map_err(|e| format!("{name} does not start: {e}"))?;
    let text = String::from_utf8_lossy(&done.stdout).into_owned();
    if done.status.success() {
        return Ok(text);
    }
    let errors = String::from_utf8_lossy(&done.stderr).into_owned();
    let line = errors.lines().chain(text.lines()).map(str::trim).filter(|l| !l.is_empty()).find(|l| l.contains("emerg") || l.contains("rror")).or_else(|| errors.lines().last()).unwrap_or("it gave no reason");
    Err(crate::package::plain(line))
}

fn bare(value: &str) -> &str {
    let value = value.trim().trim_matches(['"', '\'']);
    if value.len() > 1 { value.trim_end_matches('/') } else { value }
}

/// Puts `part` in front of the line `at` belongs to, as far in as that line is.
fn before(text: &str, at: usize, part: &str) -> String {
    let start = text[..at].rfind('\n').map_or(0, |n| n + 1);
    let deep: String = text[start..].chars().take_while(|c| matches!(c, ' ' | '\t')).collect();
    let part: String = part.lines().map(|l| if l.is_empty() { "\n".into() } else { format!("{deep}{l}\n") }).collect();
    format!("{}{part}\n{}", &text[..start], &text[start..])
}

struct Block<'a> {
    head: &'a str,
    /// Where the head begins, and where the closing bracket is.
    at: usize,
    end: usize,
    parent: Option<usize>,
    lines: Vec<&'a str>,
}

/// The blocks of an nginx file, or nothing when the brackets do not match.
fn blocks(text: &str) -> Option<Vec<Block<'_>>> {
    let mut all: Vec<Block> = Vec::new();
    let mut open: Vec<usize> = Vec::new();
    let mut quote = None;
    let mut start = None;
    let mut last = ' ';
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        let was = std::mem::replace(&mut last, c);
        if let Some(q) = quote {
            if c == '\\' {
                chars.next();
            } else if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '#' if was.is_whitespace() || "{};".contains(was) => {
                while chars.next_if(|(_, c)| *c != '\n').is_some() {}
            }
            '\\' => { chars.next(); }
            '"' | '\'' if was.is_whitespace() => {
                quote = Some(c);
                start = start.or(Some(at));
            }
            // ${name} is a variable, not a block.
            '{' if was == '$' => while chars.next().is_some_and(|(_, c)| c != '}') {},
            '{' => {
                let from = start.take()?;
                all.push(Block { head: text[from..at].trim(), at: from, end: at, parent: open.last().copied(), lines: Vec::new() });
                open.push(all.len() - 1);
            }
            '}' => {
                all[open.pop()?].end = at;
                start = None;
            }
            ';' => {
                if let (Some(from), Some(n)) = (start.take(), open.last()) {
                    all[*n].lines.push(text[from..at].trim());
                }
            }
            c if !c.is_whitespace() => start = start.or(Some(at)),
            _ => {}
        }
    }
    open.is_empty().then_some(all)
}

/// The part for /assets/ as the settings of a new panel have it, when it compresses.
pub fn assets_part(text: &str) -> Option<String> {
    let all = blocks(text)?;
    let one = all.iter().find(|b| b.head == "location ^~ /assets/" && b.lines.contains(&"gzip on"))?;
    let start = text[..one.at].rfind('\n').map_or(0, |n| n + 1);
    let deep = &text[start..one.at];
    Some(text[start..=one.end].lines().map(|l| format!("{}\n", l.strip_prefix(deep).unwrap_or(l.trim_start()))).collect())
}

/// `part` is what a server without a part for /assets/ gets.
pub fn nginx(text: &str, roots: &[String], part: &str) -> Found {
    let ours = |b: &Block| b.lines.iter().any(|l| l.strip_prefix("root").filter(|r| r.starts_with(char::is_whitespace)).is_some_and(|r| roots.iter().any(|root| bare(r) == root)));
    let Some(all) = blocks(text) else { return if roots.iter().any(|r| text.contains(r.as_str())) { Found::Unclear } else { Found::Nothing } };
    let mut places = Vec::new();
    let (mut there, mut unclear) = (false, false);
    for (n, server) in all.iter().enumerate().filter(|(_, b)| b.head == "server") {
        let inside: Vec<&Block> = all.iter().filter(|b| b.parent == Some(n)).collect();
        if !ours(server) && !inside.iter().any(|b| ours(b)) {
            continue;
        }
        if inside.iter().any(|b| b.head.starts_with("location") && b.head.contains("/assets/")) {
            there = true;
        } else if let Some(php) = inside.iter().find(|b| b.head.starts_with("location") && b.head.contains("php")) {
            places.push(php.at);
        } else if server.lines.iter().any(|l| l.starts_with("return")) && inside.is_empty() {
            // It only sends people on to https.
        } else {
            unclear = true;
        }
    }
    if places.is_empty() {
        return if unclear { Found::Unclear } else if there { Found::There } else { Found::Nothing };
    }
    places.sort_unstable();
    Found::New(places.iter().rev().fold(text.to_string(), |text, at| before(&text, *at, part)))
}

fn apache(text: &str, roots: &[String]) -> Found {
    let word = |line: &str| line.split_whitespace().next().unwrap_or_default().to_lowercase();
    let rest = |line: &str| bare(line.split_once(char::is_whitespace).map_or("", |(_, r)| r)).to_string();
    let mut at = 0;
    let mut root = None;
    let (mut has, mut inside, mut there) = (false, false, false);
    let mut places = Vec::new();
    for line in text.split_inclusive('\n') {
        let said = line.trim();
        match word(said).as_str() {
            "<virtualhost" => (inside, root, has) = (true, None, false),
            "documentroot" if inside => root = roots.iter().find(|r| **r == rest(said)),
            "<directory" => has |= rest(said.trim_end_matches('>')).ends_with("/public/assets"),
            "</virtualhost>" => {
                if let Some(root) = root.take() {
                    if has { there = true } else { places.push((at, root)) }
                }
                inside = false;
            }
            _ => {}
        }
        at += line.len();
    }
    if places.is_empty() {
        let named = roots.iter().any(|r| text.lines().any(|l| word(l) == "documentroot" && rest(l.trim()) == *r));
        return if there { Found::There } else if named { Found::Unclear } else { Found::Nothing };
    }
    Found::New(places.iter().rev().fold(text.to_string(), |text, (at, root)| {
        let part: String = APACHE.replace("{root}", root).lines().map(|l| format!("    {l}\n")).collect();
        format!("{}\n{part}{}", &text[..*at], &text[*at..])
    }))
}

fn caddy(text: &str, roots: &[String]) -> Found {
    let ours = text.lines().map(str::trim).any(|l| l.strip_prefix("root ").is_some_and(|r| roots.iter().any(|root| bare(r.trim().trim_start_matches('*')) == root)));
    if !ours {
        return Found::Nothing;
    }
    // Several sites in one file, or a line that already chooses what goes to PHP: that needs somebody who knows it.
    let mut at = 0;
    let mut lines = Vec::new();
    for line in text.split_inclusive('\n') {
        if line.trim_start().starts_with("php_fastcgi ") {
            lines.push((at, line));
        }
        at += line.len();
    }
    if text.contains("/assets/") {
        return Found::There;
    }
    let [(at, line)] = lines.as_slice() else { return Found::Unclear };
    let deep = line.len() - line.trim_start().len();
    let rest = line.trim_start().trim_start_matches("php_fastcgi").trim_start();
    if rest.starts_with(['@', '/', '*']) || text.contains("@php") {
        return Found::Unclear;
    }
    let changed = format!("{}{}php_fastcgi @php {rest}{}", &text[..*at], &line[..deep], &text[at + line.len()..]);
    let whole = before(&changed, *at, CADDY.trim_end());
    // The two last lines belong together.
    Found::New(whole.replacen("/assets/*\n\n", "/assets/*\n", 1))
}

/// The version in the name of a socket or a module: php8.3-fpm.sock, libphp8.3.so.
pub fn php_in(text: &str) -> Option<String> {
    text.match_indices("php").find_map(|(at, _)| {
        let number: String = text[at + 3..].chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
        let number = number.trim_end_matches('.');
        number.split_once('.').is_some_and(|(a, b)| !a.is_empty() && !b.is_empty()).then(|| number.to_string())
    })
}

/// A process of this machine. Those in containers have another list of processes and are left out.
pub struct Process {
    pub id: u32,
    parent: u32,
    pub name: String,
    pub line: String,
    folder: String,
}

pub fn processes() -> Vec<Process> {
    let list = std::fs::read_link("/proc/self/ns/pid").ok();
    let read = |id: u32, what: &str| std::fs::read(format!("/proc/{id}/{what}")).map(|b| String::from_utf8_lossy(&b).replace('\0', " ")).unwrap_or_default();
    let ids = std::fs::read_dir("/proc").into_iter().flatten().flatten().filter_map(|e| e.file_name().to_str()?.parse::<u32>().ok());
    ids.filter(|id| *id != std::process::id() && std::fs::read_link(format!("/proc/{id}/ns/pid")).ok() == list).map(|id| Process {
        id,
        parent: read(id, "status").lines().find_map(|l| l.strip_prefix("PPid:")?.trim().parse().ok()).unwrap_or(0),
        name: read(id, "comm").trim().to_string(),
        line: read(id, "cmdline"),
        folder: std::fs::read_link(format!("/proc/{id}/cwd")).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default(),
    }).collect()
}

impl Process {
    /// Whether it runs a command of the panel in one of these folders.
    pub fn of(&self, folders: &[String], word: &str) -> bool {
        self.line.contains("artisan") && self.line.contains(word) && folders.iter().any(|f| self.line.contains(&format!("{f}/artisan")) || (self.folder == *f && self.line.contains(" artisan")))
    }

    pub fn signal(&self, name: &str) -> bool {
        told("kill", &[name, &self.id.to_string()]).is_ok()
    }
}

/// PHP-FPM reads the folders anew: its first process starts itself again when it gets this signal, the way its service does it.
pub fn refresh_php() -> usize {
    let all = processes();
    let fpm = |p: &&Process| p.name.starts_with("php-fpm") || p.line.starts_with("php-fpm:");
    let masters: Vec<&Process> = all.iter().filter(fpm).filter(|p| !all.iter().filter(fpm).any(|q| q.id == p.parent)).collect();
    masters.iter().filter(|p| p.signal("-USR2")).count()
}

/// The services that keep a worker of this panel, by the files of systemd.
pub fn workers(folders: &[String]) -> Vec<String> {
    let places = ["/etc/systemd/system", "/lib/systemd/system", "/usr/lib/systemd/system"];
    let mut found: Vec<String> = places.iter().filter_map(|p| std::fs::read_dir(p).ok()).flatten().flatten().filter_map(|entry| {
        let name = entry.file_name().into_string().ok().filter(|n| n.ends_with(".service") && !n.contains('@'))?;
        keeps(&std::fs::read_to_string(entry.path()).ok()?, folders).then_some(name)
    }).collect();
    found.sort();
    found.dedup();
    found
}

fn keeps(service: &str, folders: &[String]) -> bool {
    service.lines().any(|l| l.trim_start().starts_with("ExecStart") && l.contains("queue:work") && folders.iter().any(|f| l.contains(&format!("{f}/artisan"))))
        || (service.contains("artisan queue:work") && folders.iter().any(|f| service.lines().any(|l| l.trim().strip_prefix("WorkingDirectory=").is_some_and(|w| bare(w) == f))))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roots() -> Vec<String> {
        vec!["/var/www/pterodactyl/public".into()]
    }

    const SITE: &str = r#"server_tokens off; # a { in a comment
server {
    listen 80;
    server_name panel.example.com;
    return 301 https://$server_name$request_uri;
}

server {
    listen 443 ssl http2;
    root /var/www/pterodactyl/public;
    index index.php;
    add_header Content-Security-Policy "frame-ancestors 'self'; x {";
    set $x "${host}a";

    location / {
        try_files $uri $uri/ /index.php?$query_string;
    }

    location ~ \.php$ {
        fastcgi_pass unix:/run/php/php8.3-fpm.sock;
        fastcgi_param PHP_VALUE "upload_max_filesize = 100M \n post_max_size=100M";
    }

    location ~ /\.ht {
        deny all;
    }
}
server { root /srv/other; location ~ \.php$ { } }
"#;

    #[test]
    fn a_panel_from_1_gets_the_part_that_2_brings() {
        // As in the image of 2.0.0, shortened.
        let new = r#"server {
    root /app/public;
    location ^~ /assets/ {
        # It doesn't leak.
        gzip on;

        location ^~ /assets/extensions/ {
            location ~ \.m?js$ {
                try_files $uri =404;
            }
        }

        location ~ "^/assets/(?!extensions/).+\.[A-Za-z0-9_-]{8}\.(?:js|css)$" {
            expires 1y;
        }
    }

    location ~ \.php$ {
    }
}
"#;
        let part = assets_part(new).unwrap();
        assert!(part.starts_with("location ^~ /assets/ {\n    # It doesn't leak.\n    gzip on;\n") && part.ends_with("        expires 1y;\n    }\n}\n"), "{part}");
        let old = SITE.replace("/var/www/pterodactyl", "/app");
        let Found::New(both) = nginx(&old, &["/app/public".into()], &part) else { panic!("nothing to add") };
        assert!(both.contains("\n    location ^~ /assets/ {\n") && both.contains("\n        location ^~ /assets/extensions/ {\n"), "the panel looks for both by these words: {both}");
        assert_eq!(assets_part(&new.replace("gzip on;", "")), None);
        assert_eq!(assets_part(SITE), None);
    }

    #[test]
    fn nginx_gets_the_part_once_and_only_for_the_panel() {
        let nginx = |text: &str, roots: &[String]| nginx(text, roots, NGINX);
        let Found::New(new) = nginx(SITE, &roots()) else { panic!("nothing to add") };
        assert_eq!(new.matches("location ^~ /assets/").count(), 1);
        assert!(new.contains("    }\n\n    location ^~ /assets/ {\n        gzip on;\n") && new.contains("image/svg+xml;\n\n        location ~ /\\. {\n            deny all;\n        }\n\n        try_files $uri =404;\n    }\n\n    location ~ \\.php$ {"), "{new}");
        assert_eq!(new.replacen(&new[new.find("    location ^~").unwrap()..new.find("    location ~ \\.php$").unwrap()], "", 1), SITE, "nothing else changes");
        assert_eq!(nginx(&new, &roots()), Found::There);
        assert_eq!(nginx(SITE, &["/var/www/panel/public".into()]), Found::Nothing);
        assert_eq!(nginx("server { root /var/www/pterodactyl/public;", &roots()), Found::Unclear, "a bracket is missing");
        assert_eq!(nginx("server { root /var/www/pterodactyl/public; location / { proxy_pass http://x; } }", &roots()), Found::Unclear);
        assert!(matches!(nginx("server {\n  root \"/var/www/pterodactyl/public/\";\n  location ~ \\.php$ { }\n}\n", &roots()), Found::New(_)));
    }

    #[test]
    fn apache_gets_the_part_in_each_host_of_the_panel() {
        let host = "<VirtualHost *:80>\n  ServerName x\n  RewriteEngine On\n</VirtualHost>\n<VirtualHost *:443>\n  DocumentRoot \"/var/www/pterodactyl/public\"\n  <Directory \"/var/www/pterodactyl/public\">\n    AllowOverride all\n  </Directory>\n</VirtualHost>\n";
        let Found::New(new) = apache(host, &roots()) else { panic!("nothing to add") };
        assert_eq!(new.matches("public/assets\">").count(), 1);
        assert!(new.ends_with("    </Directory>\n</VirtualHost>\n"), "{new}");
        assert_eq!(apache(&new, &roots()), Found::There);
        assert_eq!(apache("DocumentRoot /srv/x\n", &roots()), Found::Nothing);
        assert_eq!(apache("DocumentRoot /var/www/pterodactyl/public\n", &roots()), Found::Unclear);
    }

    #[test]
    fn caddy_keeps_assets_away_from_php() {
        let site = "panel.example.com {\n    root * /var/www/pterodactyl/public\n    file_server\n\n    php_fastcgi unix//run/php/php8.3-fpm.sock {\n        index index.php\n    }\n}\n";
        let Found::New(new) = caddy(site, &roots()) else { panic!("nothing to add") };
        assert!(new.contains("    respond @assets-dotfiles 403\n\n    @php not path /assets/*\n    php_fastcgi @php unix//run/php/php8.3-fpm.sock {\n        index"), "{new}");
        assert_eq!(caddy(&new, &roots()), Found::There);
        assert_eq!(caddy(&site.replace("php_fastcgi ", "php_fastcgi @x "), &roots()), Found::Unclear);
        assert_eq!(caddy("x {\n root * /srv\n}\n", &roots()), Found::Nothing);
    }

    #[test]
    fn finds_the_version_of_php() {
        assert_eq!(php_in("fastcgi_pass unix:/run/php/php8.3-fpm.sock;"), Some("8.3".into()));
        assert_eq!(php_in("/usr/lib/apache2/modules/libphp8.4.so"), Some("8.4".into()));
        assert_eq!(php_in("unix:/var/run/php-fpm/panel.sock"), None);
    }

    #[test]
    fn finds_the_worker_of_this_panel_only() {
        let service = "[Service]\nUser=www-data\nExecStart=/usr/bin/php /var/www/pterodactyl/artisan queue:work --queue=high,standard,low\n";
        assert!(keeps(service, &["/var/www/pterodactyl".into()]) && !keeps(service, &["/var/www/panel".into()]));
        assert!(keeps("WorkingDirectory=/srv/p\nExecStart=php artisan queue:work", &["/srv/p".into()]));
        let of = |line: &str| Process { id: 1, parent: 0, name: "php".into(), line: line.into(), folder: "/srv/p".into() }.of(&["/var/www/pterodactyl".into(), "/srv/p".into()], "queue:");
        assert!(of("/usr/bin/php /var/www/pterodactyl/artisan queue:work ") && of("php artisan queue:work ") && !of("php /srv/x/artisan queue:work ") && !of("php artisan down "));
    }
}
