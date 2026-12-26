//! What byp reads in a panel, 1.x or 2.x, before and after it moves. None of this changes anything.

use crate::directory::{newer, read};
use crate::package::{hex, plain};
use crate::panel::{Panel, Place};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;

/// The releases byp knows, with the checksum of each. The first is the newest 2.x it was tried with.
const KNOWN: &[(&str, &str)] = &[
    ("2.0.0", "54f265d39621602fd1135ce0498e173b4546102ec255b875102d6455c956c175"),
    ("1.15.3", "0d15913f352ff66c050a81487c2c4cf9790a23dba12fd64cc9d3fec4ded68935"),
    ("1.15.2", "572aacdf896e2dbce3df4c42f055e77a1e419598b224b7d6ebf3bf41462af8cf"),
    ("1.15.1", "62c88c035b3e0f3c3ddd06bc3ef12249d087af0e765f49878b6327a066ed860b"),
    ("1.15.0", "321dbc370ea39114e01bc53732cda6ee1b7b84bfa9864546a915dd2ae0d4b917"),
    ("1.14.1", "b4fa1379d717b7786d99630bea5b1a956b935ca028a0d3d7bcd1c0c527404c9e"),
    ("1.14.0", "38e580f9cdef711487b6e155af01afd77aa4aaffcfef8cac51e9fab501d55e5d"),
    ("1.13.0", "aed9567ea661c92d03f00e4359b633ef72ea3cf20c8028a108521f2b51b8a0cf"),
    ("1.12.4", "56ee53815d11ed596288208998e368f0ed0ae9f82c7b77ff69acccfa675b382d"),
    ("1.12.3", "69a6419c5afde3a968d7fa7504a077c6f9c70a3a51c8fa758e6ff1d2d158536f"),
    ("1.12.2", "415a76a11d01c733aab872bddb2b909c5e383e47bc2e9a63a316bbb7e11ee9b7"),
    ("1.12.1", "e6d26cf4090793ee05cb0857978533dde37d4e524e758093e22bf09d03dedba3"),
    ("1.12.0", "f4d189acb94861cc5bb31b8684e032d1fde6d79ad98b22bcf03661004a92d398"),
];

#[cfg(test)]
pub fn newest_tried() -> &'static str {
    KNOWN[0].0
}

/// Every migration a complete 1.x has noted, and those of 2.0.0.
const OLD: &str = include_str!("migrations-1.txt");
const NEW: &str = include_str!("migrations-2.txt");

/// What 2.x makes itself, so nobody else may have it already.
const TAKEN: &[&str] = &["extensions", "extension_settings", "tags", "taggables"];
const COLUMNS: &[(&str, &str)] = &[("users", "avatar"), ("egg_variables", "sort_order")];

/// What 2.x needs of PHP.
pub const PARTS: &[&str] = &["bcmath", "curl", "gd", "intl", "mbstring", "openssl", "pdo_mysql", "posix", "sodium", "tokenizer", "xml", "zip"];

/// Reads the settings and nothing more: no part of the panel or of an add-on is started, so this works with half a database too.
/// $run gives the database's own programs the password in their environment.
pub const DB: &str = r#"require 'vendor/autoload.php'; $app = require 'bootstrap/app.php';
$app->bootstrapWith([Illuminate\Foundation\Bootstrap\LoadEnvironmentVariables::class, Illuminate\Foundation\Bootstrap\LoadConfiguration::class]);
$c = (new Illuminate\Support\ConfigurationUrlParser)->parseConfiguration(config('database.connections.'.config('database.default')));
if (!in_array($c['driver'] ?? '', ['mysql', 'mariadb'], true)) { fwrite(STDERR, 'the panel uses '.($c['driver'] ?? 'no database')); exit(3); }
$db = function () use ($c) {
  $to = empty($c['unix_socket']) ? 'host='.$c['host'].';port='.$c['port'] : 'unix_socket='.$c['unix_socket'];
  try { $p = new PDO("mysql:$to;dbname=".$c['database'].';charset=utf8mb4', $c['username'], $c['password'], ($c['options'] ?? []) + [PDO::ATTR_ERRMODE => PDO::ERRMODE_EXCEPTION, PDO::ATTR_TIMEOUT => 10, PDO::ATTR_EMULATE_PREPARES => true]); }
  catch (PDOException $e) { fwrite(STDERR, 'the database does not answer: '.$e->getMessage()); exit(5); }
  $p->exec("SET SESSION time_zone = '+00:00', SESSION sql_mode = 'NO_ENGINE_SUBSTITUTION'"); return $p;
};
$run = function (array $names, array $extra, ?string $name = null) use ($c) {
  foreach ($names as $n) { $bin = trim((string) shell_exec('command -v '.escapeshellarg($n).' 2>/dev/null')); if ($bin !== '') break; }
  if ($bin === '') { fwrite(STDERR, implode(' or ', $names).' is not installed'); exit(4); }
  $to = empty($c['unix_socket']) ? ['--host='.$c['host'], '--port='.$c['port'], '--protocol=tcp'] : ['--socket='.$c['unix_socket']];
  $says = (string) shell_exec(escapeshellarg($bin).' --version 2>&1'); $maria = str_contains($says, 'MariaDB');
  $o = $c['options'] ?? []; $tls = [];
  foreach (['ca' => PDO::MYSQL_ATTR_SSL_CA, 'cert' => PDO::MYSQL_ATTR_SSL_CERT, 'key' => PDO::MYSQL_ATTR_SSL_KEY] as $k => $a) if (!empty($o[$a])) $tls[] = "--ssl-$k=".$o[$a];
  if ($maria && !$tls) $tls = ['--skip-ssl-verify-server-cert'];
  if (!$maria && str_contains($names[0], 'dump')) { $extra[] = '--set-gtid-purged=OFF'; if (preg_match('/Ver (8|9)/', $says)) $extra[] = '--column-statistics=0'; }
  $p = proc_open([$bin, '--no-defaults', ...$tls, ...$to, '--user='.$c['username'], ...$extra, $name ?? $c['database']], [STDIN, STDOUT, STDERR], $pipes, null, ['MYSQL_PWD' => (string) $c['password'], 'PATH' => getenv('PATH'), 'BYP_MOVE' => (string) getenv('BYP_MOVE')]);
  return proc_close($p);
};
$key = (string) config('app.key'); $key = str_starts_with($key, 'base64:') ? base64_decode(substr($key, 7)) : $key;
$open = function ($v) use ($key) { try { return (string) (new Illuminate\Encryption\Encrypter($key, config('app.cipher') ?: 'AES-256-CBC'))->decrypt($v); } catch (Throwable) { return null; } };
"#;

const LOOK: &str = r#"$p = $db(); $one = fn ($q) => $p->query($q)->fetchColumn(); $all = fn ($q) => $p->query($q)->fetchAll(PDO::FETCH_ASSOC); $list = fn ($q) => $p->query($q)->fetchAll(PDO::FETCH_COLUMN);
$tables = $list("SELECT table_name FROM information_schema.tables WHERE table_schema = DATABASE()"); $has = fn ($t) => in_array($t, $tables, true);
$count = fn ($q) => (int) $one("SELECT COUNT(*) FROM $q");
$inside = []; $here = realpath('.');
foreach (preg_split('/\R/', (string) @file_get_contents('.env')) as $l) if (preg_match('/^\h*(?:export\h+)?\w+\h*=\h*["\']?([^"\'#\s]+)/', $l, $m)) {
  $f = $m[1]; if (!str_starts_with($f, '/') || !is_file($f)) continue; $f = realpath($f); if (str_starts_with((string) $f, "$here/")) $inside[] = substr($f, strlen($here) + 1);
}
$fail = 0; $good = 0; if ($has('nodes')) foreach ($list('SELECT daemon_token FROM nodes') as $t) $open($t) === null ? $fail++ : $good++;
echo json_encode(['database' => ['name' => $c['database'], 'version' => $one('SELECT VERSION()'), 'user' => $one('SELECT CURRENT_USER()'), 'folder' => $one('SELECT @@datadir'),
  'local' => !empty($c['unix_socket']) || in_array($c['host'], ['127.0.0.1', 'localhost', '::1'], true), 'prefix' => (string) ($c['prefix'] ?? ''),
  'bytes' => (int) $one("SELECT COALESCE(SUM(data_length + index_length), 0) FROM information_schema.tables WHERE table_schema = DATABASE()"),
  'extras' => array_filter(['trigger' => $count('information_schema.triggers WHERE trigger_schema = DATABASE()'), 'routine' => $count('information_schema.routines WHERE routine_schema = DATABASE()'), 'view' => $count('information_schema.views WHERE table_schema = DATABASE()')]) ?: null],
 'migrations' => $has('migrations') ? $list('SELECT migration FROM migrations') : [], 'tables' => $tables,
 'columns' => $list("SELECT CONCAT(table_name, '.', column_name) FROM information_schema.columns WHERE table_schema = DATABASE()"),
 'doubles' => $has('subusers') ? $all('SELECT s.server_id, s.user_id, COUNT(*) AS n, MAX(v.name) AS server, MAX(u.username) AS user FROM subusers s LEFT JOIN servers v ON v.id = s.server_id LEFT JOIN users u ON u.id = s.user_id GROUP BY s.server_id, s.user_id HAVING COUNT(*) > 1 LIMIT 50') : [],
 'users' => $count('users'), 'servers' => $count('servers'), 'nodes' => $count('nodes'), 'unreadable' => $fail, 'readable' => $good,
 'busy' => array_filter(['installation' => $count("servers WHERE status = 'installing'"), 'transfer' => $count('server_transfers WHERE successful IS NULL'), 'backup' => $count('backups WHERE completed_at IS NULL AND deleted_at IS NULL AND created_at > NOW() - INTERVAL 6 HOUR')]) ?: null,
 'php' => PHP_VERSION, 'parts' => array_map('strtolower', get_loaded_extensions()), 'url' => (string) config('app.url'), 'cache' => (string) config('cache.default'), 'queue' => (string) config('queue.default'), 'keyed' => $key !== '',
 'inside' => array_values(array_unique($inside))], JSON_THROW_ON_ERROR | JSON_INVALID_UTF8_SUBSTITUTE);"#;

/// Counts every table, and makes a sum of the values of each. With what an earlier look found as input it looks at the same tables and columns.
const FACTS: &str = r#"$p = $db(); $before = json_decode((string) stream_get_contents(STDIN), true)['tables'] ?? [];
$skip = ['sessions', 'jobs', 'cache', 'cache_locks', 'migrations']; $big = ['activity_logs', 'activity_log_subjects', 'api_logs', 'audit_logs', 'tasks_log'];
$q = fn ($n) => '`'.str_replace('`', '``', $n).'`'; $names = []; $out = [];
foreach ($p->query('SELECT table_name, table_type, COALESCE(data_length, 0) FROM information_schema.tables WHERE table_schema = DATABASE()')->fetchAll(PDO::FETCH_NUM) as [$t, $type, $size]) {
  $names[] = $t; if ($type !== 'BASE TABLE' || in_array($t, $skip, true) || ($before && !isset($before[$t]))) continue;
  $cols = $before[$t]['columns'] ?? null;
  if ($cols === null) { $s = $p->prepare('SELECT column_name FROM information_schema.columns WHERE table_schema = DATABASE() AND table_name = ? ORDER BY ordinal_position'); $s->execute([$t]); $cols = in_array($t, $big, true) || $size > 200 << 20 ? [] : $s->fetchAll(PDO::FETCH_COLUMN); }
  $sum = 'NULL'; if ($cols) { $parts = []; foreach ($cols as $n => $col) $parts[] = ($n + 1)." * CRC32(IFNULL({$q($col)}, '~'))"; $sum = 'SUM('.implode(' + ', $parts).')'; }
  $where = $t === 'settings' ? " WHERE `key` NOT LIKE '%telemetry%'" : '';
  try { [$n, $s] = $p->query("SELECT COUNT(*), $sum FROM {$q($t)}$where")->fetch(PDO::FETCH_NUM); } catch (PDOException) { [$n, $s] = [-1, null]; }
  $out[$t] = ['rows' => (int) $n, 'sum' => $s === null ? null : (string) $s, 'columns' => $cols];
}
echo json_encode(['tables' => (object) $out, 'names' => $names], JSON_THROW_ON_ERROR);"#;

/// Opens stored secrets and gives back only a salted sum of each, so that the old and the new panel can be compared.
const SECRETS: &str = r#"$p = $db(); $salt = trim((string) stream_get_contents(STDIN)); $out = ['keys' => hash('sha256', $salt.$key.'|'.config('hashids.salt').'|'.config('hashids.length').'|'.config('hashids.alphabet'))];
foreach (['node tokens' => 'SELECT daemon_token FROM nodes ORDER BY id LIMIT 200', 'passwords of database hosts' => 'SELECT password FROM database_hosts ORDER BY id LIMIT 50', 'database passwords' => 'SELECT password FROM `databases` ORDER BY id LIMIT 50',
  'API keys' => 'SELECT token FROM api_keys ORDER BY id LIMIT 50', 'two-factor secrets' => 'SELECT totp_secret FROM users WHERE totp_secret IS NOT NULL ORDER BY id LIMIT 50'] as $name => $q) {
  $text = ''; $n = 0; foreach ($p->query($q)->fetchAll(PDO::FETCH_COLUMN) as $v) { $plain = $open($v); $text .= $plain === null ? '?' : hash('sha256', $salt.$plain); $n += $plain !== null; }
  $out[$name] = $n.' '.hash('sha256', $text);
}
echo json_encode($out);"#;

/// Asks every node for its version, all at once. It only reads there.
const NODES: &str = r#"$p = $db(); $m = curl_multi_init(); $all = [];
foreach ($p->query('SELECT name, scheme, fqdn, daemonListen AS port, daemon_token AS token FROM nodes ORDER BY id LIMIT 200')->fetchAll(PDO::FETCH_ASSOC) as $n) {
  $h = curl_init($n['scheme'].'://'.$n['fqdn'].':'.$n['port'].'/api/system'); $safe = config('app.env') === 'production';
  curl_setopt_array($h, [CURLOPT_RETURNTRANSFER => true, CURLOPT_CONNECTTIMEOUT => 5, CURLOPT_TIMEOUT => 8, CURLOPT_SSL_VERIFYPEER => $safe, CURLOPT_SSL_VERIFYHOST => $safe ? 2 : 0, CURLOPT_HTTPHEADER => ['Authorization: Bearer '.$open($n['token']), 'Accept: application/json']]);
  curl_multi_add_handle($m, $h); $all[] = [$n['name'], $h];
}
do { curl_multi_exec($m, $busy); if ($busy) curl_multi_select($m, 0.2); } while ($busy);
echo json_encode(array_map(function ($a) { $code = curl_getinfo($a[1], CURLINFO_RESPONSE_CODE); $said = json_decode((string) curl_multi_getcontent($a[1]), true);
  return ['name' => $a[0], 'version' => $code === 200 ? ($said['version'] ?? null) : null, 'why' => $code ? "it answers with $code" : (curl_error($a[1]) ?: 'no answer')]; }, $all), JSON_INVALID_UTF8_SUBSTITUTE);"#;

#[derive(Debug, Deserialize)]
pub struct Database {
    pub name: String,
    pub version: String,
    pub user: String,
    pub folder: String,
    pub local: bool,
    prefix: String,
    pub bytes: u64,
    extras: Option<BTreeMap<String, u64>>,
}

#[derive(Debug, Deserialize)]
pub struct Double {
    #[serde(deserialize_with = "number")]
    server_id: u64,
    #[serde(deserialize_with = "number")]
    user_id: u64,
    server: Option<String>,
    user: Option<String>,
}

/// The database gives 1 or "1".
fn number<'de, D: serde::Deserializer<'de>>(from: D) -> Result<u64, D::Error> {
    Ok(Value::deserialize(from)?.to_string().trim_matches('"').parse().unwrap_or(0))
}

/// What the panel says about itself.
#[derive(Debug, Deserialize)]
pub struct Seen {
    pub database: Database,
    migrations: Vec<String>,
    tables: Vec<String>,
    columns: Vec<String>,
    doubles: Vec<Double>,
    pub users: u64,
    pub servers: u64,
    pub nodes: u64,
    unreadable: u64,
    readable: u64,
    pub busy: Option<BTreeMap<String, u64>>,
    pub php: String,
    parts: Vec<String>,
    pub url: String,
    pub queue: String,
    keyed: bool,
    /// Files in the panel's folder that its .env names, such as a certificate of the database.
    pub inside: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Table {
    /// Less than nothing when it cannot be read.
    pub rows: i64,
    pub sum: Option<String>,
    columns: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Facts {
    pub tables: BTreeMap<String, Table>,
    /// Everything in the database, with what is not counted.
    pub names: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct Node {
    pub name: String,
    pub version: Option<String>,
    pub why: String,
}

/// One thing to know: a trouble that has to go first, or something to look at.
#[derive(Debug, PartialEq)]
pub enum Word {
    Stop(&'static str, String),
    Care(&'static str, String),
}

fn asked(panel: &Panel, code: &str, input: &[u8]) -> Result<Vec<u8>, String> {
    let got = panel.sh("exec php -d display_errors=stderr -d memory_limit=512M -r \"$1\"", &[&format!("{DB} {code}")], input, true)?;
    if got.ok { Ok(got.out) } else { Err(why(&got.err)) }
}

/// The first words of an error, without a stack of PHP's own lines.
pub fn why(errors: &str) -> String {
    let line = errors.lines().map(str::trim).find(|l| !l.is_empty() && !l.contains("Deprecated")).unwrap_or("no reason given");
    plain(&line.chars().take(300).collect::<String>())
}

fn told<T: for<'a> Deserialize<'a>>(panel: &Panel, code: &str, input: &[u8]) -> Result<T, String> {
    let got = asked(panel, code, input)?;
    // A warning of PHP can stand in front of the answer.
    let text = String::from_utf8_lossy(&got).into_owned();
    let start = text.find(['{', '[']).unwrap_or(0);
    serde_json::from_str(&text[start..]).map_err(|e| format!("the panel gave an answer byp does not understand: {}", plain(&e.to_string())))
}

pub fn seen(panel: &Panel) -> Result<Seen, String> {
    told(panel, LOOK, b"")
}

pub fn facts(panel: &Panel, before: Option<&Facts>) -> Result<Facts, String> {
    let input = before.map_or(Ok(Vec::new()), serde_json::to_vec).map_err(|e| e.to_string())?;
    told(panel, FACTS, &input).map_err(|why| format!("The tables could not be counted: {why}"))
}

/// `salt` keeps the sums worthless for anybody else.
pub fn secrets(panel: &Panel, salt: &str) -> Result<BTreeMap<String, String>, String> {
    told(panel, SECRETS, salt.as_bytes()).map_err(|why| format!("The stored secrets could not be read: {why}"))
}

pub fn nodes(panel: &Panel) -> Result<Vec<Node>, String> {
    told(panel, NODES, b"")
}

/// Which secrets the new panel reads differently.
pub fn unlike(old: &BTreeMap<String, String>, new: &BTreeMap<String, String>) -> Vec<String> {
    old.iter().filter(|(name, sum)| new.get(*name) != Some(*sum)).map(|(name, _)| name.clone()).collect()
}

impl Facts {
    pub fn rows(&self) -> i64 {
        self.tables.values().map(|t| t.rows.max(0)).sum()
    }

    /// What is not the same any more, in plain words.
    pub fn unlike(&self, after: &Facts) -> Vec<String> {
        self.tables.iter().filter_map(|(name, before)| match after.tables.get(name) {
            None => Some(format!("{name} is gone")),
            Some(now) if now.rows != before.rows => Some(format!("{name} had {} rows and has {}", before.rows, now.rows)),
            Some(now) if now.sum != before.sum => Some(format!("a value in {name} is not the same")),
            Some(_) => None,
        }).collect()
    }
}

fn some(names: &[String], most: usize) -> String {
    let shown = names.iter().take(most).map(|n| plain(n)).collect::<Vec<_>>().join(", ");
    if names.len() > most { format!("{shown} and {} more", names.len() - most) } else { shown }
}

pub fn many(n: u64, one: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {one}s") }
}

/// Whether 2.x takes this version of PHP.
pub fn php_fits(version: &str) -> bool {
    let mut n = version.split('.').filter_map(|n| n.parse::<u32>().ok());
    matches!((n.next(), n.next()), (Some(8), Some(3..)))
}

impl Seen {
    pub fn missing_parts(&self) -> Vec<String> {
        PARTS.iter().filter(|p| !self.parts.iter().any(|has| has == *p)).map(|p| (*p).to_string()).collect()
    }

    /// What stands in the way in the database, and what is good to know about it.
    pub fn words(&self) -> Vec<Word> {
        let mut all = Vec::new();
        let stop = |label, text| Word::Stop(label, text);
        let care = |label, text| Word::Care(label, text);
        let noted: BTreeSet<&str> = self.migrations.iter().map(String::as_str).collect();
        let missing: Vec<String> = OLD.lines().filter(|m| !noted.contains(m)).map(str::to_string).collect();
        let begun: Vec<String> = NEW.lines().filter(|m| noted.contains(m)).map(str::to_string).collect();
        let foreign: Vec<String> = self.migrations.iter().filter(|m| !OLD.lines().chain(NEW.lines()).any(|n| n == *m)).cloned().collect();
        if !self.keyed {
            all.push(stop("Keys", "there is no APP_KEY in .env. Without it nothing stored in secret can be read. Put the key back first.".into()));
        }
        if !self.database.prefix.is_empty() {
            all.push(stop("Database", "its tables have a prefix (DB_PREFIX), which byp move was not made for.".into()));
        }
        if !begun.is_empty() {
            all.push(stop("Database", format!("2.x was already begun on this database ({}). Load a copy from before that first.", some(&begun, 1))));
        } else {
            let taken: Vec<String> = TAKEN.iter().filter(|t| self.tables.iter().any(|n| n == *t)).map(|t| (*t).to_string()).collect();
            for table in &taken {
                all.push(stop("Table", format!("{table} belongs to an add-on, and 2.x makes one of the same name. Take the add-on out, or keep its table under another name: RENAME TABLE {table} TO old_{table};")));
            }
            for (table, column) in COLUMNS.iter().filter(|(t, c)| self.columns.contains(&format!("{t}.{c}"))) {
                all.push(stop("Table", format!("{table} has a column {column} from an add-on, and 2.x makes one of the same name. Take the add-on out, or rename the column: ALTER TABLE {table} RENAME COLUMN {column} TO old_{column};")));
            }
        }
        if !missing.is_empty() {
            all.push(stop("Migrations", format!("{} of 1.x {} missing ({}). Run this in the panel's folder: php artisan migrate --force", missing.len(), if missing.len() == 1 { "is" } else { "are" }, some(&missing, 2))));
        }
        for double in &self.doubles {
            let name = |n: &Option<String>, id| n.as_deref().map_or(format!("number {id}"), plain);
            all.push(stop("Helper", format!("{} is on the server {} twice, and 2.x allows that once. Open the Users page of that server and delete one of the two.", name(&double.user, double.user_id), name(&double.server, double.server_id))));
        }
        if !foreign.is_empty() {
            all.push(care("Migrations", format!("{} from add-ons: {}. Their tables stay, 2.x does not use them.", foreign.len(), some(&foreign, 3))));
        }
        if self.unreadable > 0 {
            all.push(care("Keys", format!("{} of {} node tokens cannot be read with the panel's key, already now. It stays like that.", self.unreadable, self.unreadable + self.readable)));
        }
        if let Some(extras) = &self.database.extras {
            let list = extras.iter().map(|(what, n)| many(*n, what)).collect::<Vec<_>>().join(", ");
            all.push(care("Database", format!("it holds {list}, which the panel does not make itself. The rehearsal shows whether they come along.")));
        }
        if let Some(text) = old_database(&self.database.version) {
            all.push(care("Database", text));
        }
        if let Some(busy) = &self.busy {
            let list = busy.iter().map(|(what, n)| many(*n, what)).collect::<Vec<_>>().join(", ");
            all.push(care("Running", format!("{list}. Let them end before the switch: a node cannot tell the panel about it while the panel is off.")));
        }
        all
    }
}

/// `10.11.6-MariaDB-0+deb12u1`, `8.0.36`
fn old_database(version: &str) -> Option<String> {
    let maria = version.contains("MariaDB");
    let version = version.trim_start_matches("5.5.5-");
    let mut n = version.split(['.', '-']).filter_map(|n| n.parse::<u32>().ok());
    let now = (n.next()?, n.next()?);
    let (name, least) = if maria { ("MariaDB", (10, 11)) } else { ("MySQL", (8, 0)) };
    (now < least).then(|| format!("{name} {}.{} is older than what 2.x is tried with ({name} {}). The rehearsal shows whether it works.", now.0, now.1, if maria { "10.11 and 11" } else { "8 and 9" }))
}

/// Wings from this version on works with both panels.
pub const WINGS: &str = "1.13.2";

/// What to say about the nodes.
pub fn wings(nodes: &[Node]) -> Vec<Word> {
    let clean = |v: &str| plain(v.trim_start_matches('v'));
    nodes.iter().filter_map(|node| match &node.version {
        Some(v) if newer(WINGS, &clean(v)) => Some(Word::Care("Node", format!("{} has Wings {}. 2.x wants {WINGS} or newer. On that machine: curl -L -o /usr/local/bin/wings.new https://github.com/pterodactyl/wings/releases/latest/download/wings_linux_$([ \"$(uname -m)\" = x86_64 ] && echo amd64 || echo arm64) && chmod +x /usr/local/bin/wings.new && mv /usr/local/bin/wings.new /usr/local/bin/wings && systemctl restart wings", plain(&node.name), clean(v)))),
        Some(_) => None,
        None => Some(Word::Care("Node", format!("{} did not answer ({}), so its version is not known. It needs Wings {WINGS} or newer.", plain(&node.name), plain(&node.why)))),
    }).collect()
}

const API: &str = "https://api.github.com/repos/pterodactyl/panel/releases";
const MOST: u64 = 100 << 20;

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    #[serde(default)]
    digest: Option<String>,
}

/// The newest finished 2.x in what GitHub says.
fn newest(releases: &[Release]) -> Option<String> {
    let numbers = releases.iter().filter(|r| !r.prerelease && !r.draft).map(|r| r.tag_name.trim_start_matches('v').to_string());
    numbers.filter(|v| v.starts_with("2.") && !v.contains('-')).reduce(|a, b| if newer(&b, &a) { b } else { a })
}

/// The version to move to: the one asked for, or the newest 2.x. Without an answer from GitHub it is the newest byp knows.
pub fn target(wanted: Option<&str>) -> Result<(String, bool), String> {
    let known = |v: &str| KNOWN.iter().any(|(n, _)| *n == v);
    if let Some(wanted) = wanted {
        let wanted = plain(wanted.trim_start_matches('v'));
        if !wanted.starts_with("2.") || !wanted.chars().all(|c| c.is_ascii_alphanumeric() || ".-".contains(c)) {
            return Err(format!("{wanted} is no version of panel 2. For example: byp move --to 2.0.0"));
        }
        let tried = known(&wanted);
        return Ok((wanted, tried));
    }
    let found = read(API, 5 << 20).ok().and_then(|b| serde_json::from_slice::<Vec<Release>>(&b).ok()).and_then(|r| newest(&r));
    let version = found.unwrap_or_else(|| KNOWN[0].0.to_string());
    let tried = known(&version);
    Ok((version, tried))
}

/// The release of the panel as its makers put it on GitHub. The checksum byp knows counts; for a version it does not know, the one GitHub names.
pub fn archive(version: &str) -> Result<Vec<u8>, String> {
    let want = match KNOWN.iter().find(|(v, _)| *v == version) {
        Some((_, sum)) => (*sum).to_string(),
        None => {
            let said = read(&format!("{API}/tags/v{version}"), 5 << 20).map_err(|why| if why.contains("404") { format!("There is no panel {version}.") } else { why })?;
            let release: Release = serde_json::from_slice(&said).map_err(|_| "GitHub gave an answer byp does not understand. Try again later.".to_string())?;
            let sum = release.assets.into_iter().find(|a| a.name == "panel.tar.gz").and_then(|a| a.digest).and_then(|d| d.strip_prefix("sha256:").map(str::to_lowercase));
            sum.ok_or(format!("GitHub names no checksum for panel {version}, so byp does not take it."))?
        }
    };
    let bytes = read(&format!("https://github.com/pterodactyl/panel/releases/download/v{version}/panel.tar.gz"), MOST)?;
    if hex(&Sha256::digest(&bytes)) == want { Ok(bytes) } else { Err(format!("The download of panel {version} is not the published file. Try again.")) }
}

/// Folders of the panel in which only its makers write.
const THEIRS: &[&str] = &["app", "bootstrap", "config", "database", "public", "resources", "routes"];

/// What was changed or added in the folder of the old panel.
#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Changed {
    pub changed: Vec<String>,
    pub added: Vec<String>,
}

fn ours(path: &str) -> bool {
    THEIRS.iter().any(|f| path.strip_prefix(f).is_some_and(|r| r.starts_with('/')))
        && !["bootstrap/cache/", "public/.well-known/", "public/storage"].iter().any(|f| path.starts_with(f))
}

/// `there` is what sha256sum said about the folder.
fn compare(original: &BTreeMap<String, String>, there: &str) -> Changed {
    let mut found = Changed::default();
    for (sum, path) in there.lines().filter_map(|l| l.split_once(' ')) {
        let path = path.trim_start_matches([' ', '*']).trim_start_matches("./");
        if !ours(path) {
            continue;
        }
        match original.get(path) {
            Some(was) if was == sum => {}
            Some(_) => found.changed.push(plain(path)),
            None => found.added.push(plain(path)),
        }
    }
    found.changed.sort();
    found.added.sort();
    found
}

fn sums(archive: &[u8]) -> Result<BTreeMap<String, String>, String> {
    let mut all = BTreeMap::new();
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(archive));
    for entry in tar.entries().map_err(|e| e.to_string())? {
        let mut entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path().map_err(|e| e.to_string())?.to_string_lossy().trim_start_matches("./").to_string();
        if entry.header().entry_type().is_file() && ours(&path) {
            let mut bytes = Vec::new();
            entry.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
            all.insert(path, hex(&Sha256::digest(&bytes)));
        }
    }
    Ok(all)
}

/// Compares the panel's folder with the release it came from. In Docker the container itself knows what is not of its image.
pub fn changed(panel: &Panel, version: &str) -> Result<Changed, String> {
    if let Place::Docker(name) = &panel.place {
        let got = crate::panel::docker().args(["diff", name]).output().map_err(|e| e.to_string())?;
        return Ok(from_diff(&String::from_utf8_lossy(&got.stdout)));
    }
    let original = sums(&archive(version)?)?;
    let there = panel.run("for d; do [ -d \"$d\" ] && find \"$d\" -type f -exec sha256sum {} +; done; true", THEIRS, &[], true, None)?;
    Ok(compare(&original, &there.text()))
}

/// `C /app/config` is a folder with a change in it. The change itself has a line of its own.
fn from_diff(text: &str) -> Changed {
    let mut found = Changed::default();
    let lines: Vec<(&str, &str)> = text.lines().filter_map(|l| l.split_once(' ')).filter_map(|(k, p)| Some((k, p.strip_prefix("/app/")?))).collect();
    for (kind, path) in lines.iter().filter(|(_, p)| ours(p)) {
        if lines.iter().any(|(_, other)| other.strip_prefix(path).is_some_and(|r| r.starts_with('/'))) {
            continue;
        }
        if *kind == "A" { found.added.push(plain(path)) } else { found.changed.push(plain(path)) }
    }
    found
}

/// The add-ons Blueprint has put in, by the names of their folders.
pub fn blueprints(panel: &Panel) -> Vec<String> {
    let got = panel.sh("for d in .blueprint/extensions/*/; do [ -d \"$d\" ] && basename \"$d\"; done; true", &[], &[], true);
    got.map(|o| o.text().lines().map(plain).filter(|n| n != "blueprint").collect()).unwrap_or_default()
}

/// The lines that bring PHP to what 2.x needs, for this system.
pub fn php_lines(release: &str, version: &str, missing: &[String], apache: bool) -> Vec<String> {
    let field = |name: &str| release.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix('=')).map(|v| v.trim_matches('"').to_string()).unwrap_or_default();
    let (id, number) = (field("ID"), field("VERSION_ID"));
    let now: String = version.split('.').take(2).collect::<Vec<_>>().join(".");
    // The names of the packages are not always those of the parts.
    let package = |part: &str| match part {
        "pdo_mysql" => "mysql".to_string(),
        "openssl" | "sodium" | "tokenizer" | "posix" => "common".to_string(),
        same => same.to_string(),
    };
    if php_fits(version) {
        let mut names: Vec<String> = missing.iter().map(|m| package(m)).map(|m| if matches!(id.as_str(), "ubuntu" | "debian") { format!("php{now}-{m}") } else { format!("php-{m}") }).collect();
        names.sort();
        names.dedup();
        let names = names.join(" ");
        return match id.as_str() {
            "ubuntu" | "debian" => vec![format!("apt update && apt -y install {names}"), if apache { "systemctl restart apache2".into() } else { format!("systemctl restart php{now}-fpm") }],
            _ => vec![format!("dnf -y install {}", names.replace("php-mysql", "php-mysqlnd"))],
        };
    }
    let mut lines = Vec::new();
    let new = match (id.as_str(), number.as_str()) {
        ("ubuntu", "24.04") => "8.3",
        ("ubuntu", "26.04") | ("debian", "12") => {
            lines.push("apt -y install curl ca-certificates gnupg2 lsb-release".to_string());
            lines.push("echo \"deb https://packages.sury.org/php/ $(lsb_release -sc) main\" > /etc/apt/sources.list.d/sury-php.list".to_string());
            lines.push("curl -fsSL https://packages.sury.org/php/apt.gpg | gpg --dearmor -o /etc/apt/trusted.gpg.d/sury-keyring.gpg".to_string());
            "8.4"
        }
        ("ubuntu", _) => {
            lines.push("apt -y install software-properties-common && LC_ALL=C.UTF-8 add-apt-repository -y ppa:ondrej/php".to_string());
            "8.4"
        }
        ("debian", _) => "8.4",
        _ => return vec!["Install PHP 8.3 or 8.4 with these parts: ".to_string() + &PARTS.join(", ")],
    };
    lines.push(format!("apt update && apt -y install php{new} php{new}-common php{new}-cli php{new}-gd php{new}-mysql php{new}-mbstring php{new}-bcmath php{new}-xml php{new}-fpm php{new}-curl php{new}-zip php{new}-intl"));
    if apache {
        lines.push(format!("apt -y install libapache2-mod-php{new} && a2dismod php{now} && a2enmod php{new} && systemctl restart apache2"));
    } else {
        lines.push(format!("sed -i 's/php[0-9.]*-fpm\\.sock/php{new}-fpm.sock/' /etc/nginx/sites-available/pterodactyl.conf && nginx -t && systemctl reload nginx"));
    }
    lines.push("systemctl restart pteroq".into());
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(change: impl FnOnce(&mut Value)) -> Seen {
        let mut all = serde_json::json!({
            "database": {"name": "panel", "version": "10.11.6-MariaDB", "user": "p@127.0.0.1", "folder": "/var/lib/mysql/", "local": true, "prefix": "", "bytes": 1, "extras": null},
            "migrations": OLD.lines().collect::<Vec<_>>(), "tables": ["users"], "columns": ["users.id"], "doubles": [], "users": 1, "servers": 1, "nodes": 1, "unreadable": 0, "readable": 1,
            "busy": null, "php": "8.3.6", "parts": PARTS, "url": "http://x", "cache": "redis", "queue": "redis", "keyed": true, "inside": [],
        });
        change(&mut all);
        serde_json::from_value(all).unwrap()
    }

    fn stops(seen: &Seen) -> Vec<&'static str> {
        seen.words().iter().filter_map(|w| if let Word::Stop(label, _) = w { Some(*label) } else { None }).collect()
    }

    #[test]
    fn a_whole_panel_has_nothing_in_its_way() {
        assert_eq!(seen(|_| ()).words(), Vec::new());
        assert_eq!((OLD.lines().count(), NEW.lines().count()), (195, 13));
    }

    #[test]
    fn names_what_stands_in_the_way() {
        let missing = seen(|s| { s["migrations"].as_array_mut().unwrap().pop(); });
        assert_eq!(stops(&missing), ["Migrations"]);
        let tables = seen(|s| s["tables"] = serde_json::json!(["users", "tags", "extensions"]));
        assert_eq!(stops(&tables), ["Table", "Table"]);
        assert_eq!(stops(&seen(|s| s["columns"] = serde_json::json!(["users.avatar"]))), ["Table"]);
        let begun = seen(|s| { s["migrations"].as_array_mut().unwrap().push(NEW.lines().next().unwrap().into()); s["tables"] = serde_json::json!(["tags"]); });
        assert_eq!(stops(&begun), ["Database"], "a table of 2.x is no add-on then");
        let double = seen(|s| s["doubles"] = serde_json::json!([{"server_id": "4", "user_id": 7, "n": 2, "server": "Sky\u{1b}[2J", "user": null}]));
        assert!(matches!(&double.words()[0], Word::Stop("Helper", t) if t.starts_with("number 7 is on the server Sky twice")));
        let foreign = seen(|s| s["migrations"].as_array_mut().unwrap().push("2024_01_01_000000_shop".into()));
        assert!(stops(&foreign).is_empty() && foreign.words().len() == 1);
        assert_eq!(stops(&seen(|s| s["keyed"] = false.into())), ["Keys"]);
        assert_eq!(seen(|s| s["parts"] = serde_json::json!(["bcmath"])).missing_parts().len(), PARTS.len() - 1);
    }

    #[test]
    fn knows_an_old_database_and_an_old_php() {
        assert!(old_database("10.11.6-MariaDB").is_none() && old_database("11.4.2-MariaDB").is_none() && old_database("8.0.36").is_none() && old_database("9.1.0").is_none());
        assert!(old_database("5.5.5-10.6.12-MariaDB").unwrap().contains("MariaDB 10.6") && old_database("5.7.44-log").is_some());
        assert!(php_fits("8.3.6") && php_fits("8.4.1") && !php_fits("8.2.30") && !php_fits("7.4.3"));
    }

    #[test]
    fn a_change_of_any_value_is_seen() {
        let table = |rows, sum: &str| Table { rows, sum: Some(sum.into()), columns: vec!["id".into()] };
        let facts = |list: &[(&str, Table)]| Facts { tables: list.iter().map(|(n, t)| ((*n).to_string(), t.clone())).collect(), names: Vec::new() };
        let before = facts(&[("users", table(3, "9")), ("nodes", table(1, "5"))]);
        assert!(before.unlike(&before).is_empty());
        assert_eq!(before.unlike(&facts(&[("users", table(2, "9"))])), ["nodes is gone", "users had 3 rows and has 2"]);
        assert_eq!(before.unlike(&facts(&[("users", table(3, "8")), ("nodes", table(1, "5"))])), ["a value in users is not the same"]);
    }

    #[test]
    fn takes_the_newest_finished_version_2() {
        let releases: Vec<Release> = serde_json::from_str(r#"[{"tag_name":"v2.1.0-beta.1","prerelease":true},{"tag_name":"v1.16.0"},{"tag_name":"v2.0.9"},{"tag_name":"v2.0.10"},{"tag_name":"v3.0.0"}]"#).unwrap();
        assert_eq!(newest(&releases), Some("2.0.10".into()));
        assert_eq!(target(Some("v2.0.0")), Ok(("2.0.0".into(), true)));
        assert_eq!(target(Some("2.9.0")), Ok(("2.9.0".into(), false)));
        assert!(target(Some("1.15.3")).is_err() && target(Some("2.0/../x")).is_err());
    }

    #[test]
    fn finds_changed_and_added_files() {
        let original = BTreeMap::from([("app/A.php".to_string(), "1".to_string()), ("config/app.php".to_string(), "2".to_string())]);
        let found = compare(&original, "1  app/A.php\n3  config/app.php\n4  app/Shop.php\n5  bootstrap/cache/x.php\n6  .env\n");
        assert_eq!(found, Changed { changed: vec!["config/app.php".into()], added: vec!["app/Shop.php".into()] });
        let diff = from_diff("C /app\nC /app/app\nC /app/app/Http\nA /app/app/Http/Shop.php\nC /app/config/app.php\nA /app/bootstrap/cache/x.php\nC /etc/x\n");
        assert_eq!(diff, Changed { changed: vec!["config/app.php".into()], added: vec!["app/Http/Shop.php".into()] });
    }

    #[test]
    fn an_old_wings_is_named() {
        let node = |v: Option<&str>| Node { name: "n".into(), version: v.map(str::to_string), why: "no answer".into() };
        assert!(wings(&[node(Some("1.13.2")), node(Some("v1.13.6"))]).is_empty());
        assert_eq!(wings(&[node(Some("1.11.13")), node(None)]).len(), 2);
    }

    #[test]
    fn says_the_lines_for_each_system() {
        let of = |id: &str, number: &str, php: &str| php_lines(&format!("ID={id}\nVERSION_ID=\"{number}\"\n"), php, &["intl".into(), "pdo_mysql".into()], false);
        assert_eq!(of("ubuntu", "24.04", "8.3.6")[0], "apt update && apt -y install php8.3-intl php8.3-mysql");
        assert!(of("ubuntu", "22.04", "8.1.2")[0].contains("ppa:ondrej/php") && of("ubuntu", "22.04", "8.1.2")[1].contains("php8.4-intl"));
        assert!(of("debian", "12", "8.2.30")[1].contains("sury") && of("debian", "13", "8.2.30")[0].starts_with("apt update"));
        assert_eq!(of("rocky", "9", "8.3.1"), ["dnf -y install php-intl php-mysqlnd"]);
    }
}
