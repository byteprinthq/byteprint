//! The design check: finds styles that would reach outside the extension's own page.
//! The panel checks Tailwind classes only; this also covers hand-written CSS.

#[derive(Debug, Default, PartialEq)]
pub struct Findings {
    /// Selectors that repaint parts of the panel itself.
    pub repaints: Vec<String>,
    /// Classes without the extension's prefix, which could clash with another extension.
    pub unprefixed: Vec<String>,
}

struct Block {
    /// Rules inside this block still count as top level (`@media`, `@layer` and so on).
    grouping: bool,
    /// Selectors waiting for their declarations.
    selectors: Vec<String>,
    foreign: bool,
}

pub fn check(css: &str, prefix: &str, id: &str) -> Findings {
    let mut found = Findings::default();
    let mut blocks: Vec<Block> = Vec::new();
    let mut text = String::new();
    let chars: Vec<char> = css.chars().collect();
    let mut i = 0;
    let mut depth = 0i32;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '/' if chars.get(i + 1) == Some(&'*') => {
                i += 2;
                while i < chars.len() && !(chars[i] == '*' && chars.get(i + 1) == Some(&'/')) {
                    i += 1;
                }
                i += 2;
                continue;
            }
            '\\' => {
                text.push(c);
                if let Some(next) = chars.get(i + 1) {
                    text.push(*next);
                }
                i += 2;
                continue;
            }
            '"' | '\'' => {
                text.push(c);
                i += 1;
                while i < chars.len() && chars[i] != c {
                    if chars[i] == '\\' {
                        i += 1;
                    }
                    i += 1;
                }
                text.push(c);
            }
            '(' | '[' => {
                depth += 1;
                text.push(c);
            }
            ')' | ']' => {
                depth -= 1;
                text.push(c);
            }
            '{' if depth <= 0 => {
                let head = text.trim().to_string();
                text.clear();
                let top = blocks.iter().all(|b| b.grouping);
                let grouping = head.starts_with('@')
                    && ["@media", "@supports", "@container", "@layer", "@starting-style"].iter().any(|p| head.starts_with(p));
                let selectors = if top && !head.starts_with('@') { split(&head) } else { Vec::new() };
                blocks.push(Block { grouping, selectors, foreign: false });
            }
            ';' if depth <= 0 => {
                declare(&mut blocks, &text, prefix);
                text.clear();
            }
            '}' if depth <= 0 => {
                declare(&mut blocks, &text, prefix);
                text.clear();
                if let Some(block) = blocks.pop()
                    && block.foreign
                {
                    for selector in block.selectors {
                        judge(&selector, prefix, id, &mut found);
                    }
                }
            }
            _ => text.push(c),
        }
        i += 1;
    }
    found.repaints.dedup();
    found.unprefixed.dedup();
    found
}

/// A block that only sets the extension's own variables changes nothing outside it.
fn declare(blocks: &mut [Block], text: &str, prefix: &str) {
    let Some(block) = blocks.last_mut() else { return };
    let Some((name, _)) = text.trim().split_once(':') else { return };
    let name = name.trim();
    if !(name.starts_with("--tw-") || name.starts_with(&format!("--{prefix}-"))) {
        block.foreign = true;
    }
}

fn split(head: &str) -> Vec<String> {
    let (mut parts, mut part, mut depth, mut escaped) = (Vec::new(), String::new(), 0, false);
    for c in head.chars() {
        if !escaped {
            match c {
                '(' | '[' => depth += 1,
                ')' | ']' => depth -= 1,
                ',' if depth == 0 => {
                    parts.push(part.trim().to_string());
                    part.clear();
                    continue;
                }
                _ => {}
            }
        }
        escaped = c == '\\' && !escaped;
        part.push(c);
    }
    parts.push(part.trim().to_string());
    parts.retain(|p| !p.is_empty());
    parts
}

fn judge(selector: &str, prefix: &str, id: &str, found: &mut Findings) {
    let own = [
        format!(".{prefix}\\:"),
        format!(".{prefix}-"),
        format!(".{prefix}_"),
        format!(".{id}"),
        format!("#{id}"),
        format!("#{prefix}-"),
    ];
    if own.iter().any(|o| selector.contains(o.as_str())) || (selector.contains("[data-") && selector.contains(id)) {
        return;
    }
    let panel_part = ["[data-ui", "[data-part", "[data-slot"].iter().any(|p| selector.contains(p));
    if panel_part || !(selector.contains('.') || selector.contains('#')) {
        found.repaints.push(selector.to_string());
    } else {
        found.unprefixed.push(selector.to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(css: &str) -> Findings {
        check(css, "rp", "repaints")
    }

    #[test]
    fn own_styles_pass() {
        let css = "@layer utilities{.rp\\:flex{display:flex}:where(.rp\\:space-y-2>*){margin:0}}\
                   .rp-card button:hover{color:red}@media (width>=40rem){.rp-card{padding:1rem}}\
                   :root,:host{--rp-spacing:1px}*,:before{--tw-ring:0}@keyframes spin{to{rotate:360deg}}\
                   @font-face{font-family:x;src:url(a.woff2)}";
        assert_eq!(run(css), Findings::default());
    }

    #[test]
    fn panel_wide_styles_are_found() {
        let css = "button{background:red!important}:root{--primary:#f00}.rp-card{color:red}[data-ui=\"button\"]{color:red}";
        assert_eq!(run(css).repaints, ["button", ":root", "[data-ui=\"\"]"]);
    }

    #[test]
    fn hidden_in_lists_comments_and_media() {
        let css = "/* } */@media print{.rp-x,body{color:red}}a[href=\"{}\"]{color:red}";
        assert_eq!(run(css).repaints, ["body", "a[href=\"\"]"]);
    }

    #[test]
    fn unprefixed_class_is_only_noted() {
        let found = run("body .card{border:0}");
        assert!(found.repaints.is_empty());
        assert_eq!(found.unprefixed, ["body .card"]);
    }

    #[test]
    fn broken_css_does_not_panic() {
        for css in ["", "}", "}}}{", "/*", "\\", "a{", "\"", "a{b:c", ")(}{"] {
            run(css);
        }
    }
}
