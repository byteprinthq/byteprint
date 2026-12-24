//! Finds {name} and the other short words in scripts that v1 filled in and v2 leaves alone.
//! It reads the text only, so when in doubt it says nothing.

const WORDS: &[&str] = &["name", "name!", "author", "version", "engine", "target", "mode", "timestamp", "random", "root", "webroot", "fs"];
const DECLARES: &[&str] = &["const", "let", "var", "function", "class", "import", "enum", "type", "interface", "as"];

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Code,
    Text,
    Comment,
}

pub fn script(path: &str) -> bool {
    [".ts", ".tsx", ".js", ".jsx"].iter().any(|e| path.ends_with(e)) && !path.ends_with(".min.js")
}

/// What every character belongs to, and the bracket around it.
fn kinds(chars: &[char]) -> Vec<(Kind, char)> {
    let mut all = Vec::with_capacity(chars.len());
    let mut open: Vec<char> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let (c, next) = (chars[i], chars.get(i + 1).copied().unwrap_or(' '));
        let around = open.last().copied().unwrap_or(' ');
        if around == '`' {
            if c == '$' && next == '{' {
                all.extend([(Kind::Text, '`'); 2]);
                open.push('{');
                i += 2;
                continue;
            }
            all.push((Kind::Text, '`'));
            if c == '\\' && i + 1 < chars.len() {
                all.push((Kind::Text, '`'));
                i += 1;
            } else if c == '`' {
                open.pop();
            }
            i += 1;
            continue;
        }
        // An apostrophe in a sentence opens nothing, and a quote ends on its own line.
        let quote = matches!(c, '"' | '\'') && !(c == '\'' && i > 0 && chars[i - 1].is_alphanumeric());
        let end = if c == '/' && next == '/' {
            (i..chars.len()).find(|n| chars[*n] == '\n').map_or(Some((chars.len(), Kind::Comment)), |n| Some((n, Kind::Comment)))
        } else if c == '/' && next == '*' {
            Some(((i + 3..chars.len()).find(|n| chars[*n] == '/' && chars[*n - 1] == '*').map_or(chars.len(), |n| n + 1), Kind::Comment))
        } else if quote {
            let mut n = i + 1;
            while n < chars.len() && chars[n] != c && chars[n] != '\n' {
                n += if chars[n] == '\\' { 2 } else { 1 };
            }
            (chars.get(n) == Some(&c)).then_some((n + 1, Kind::Text))
        } else {
            None
        };
        if let Some((end, kind)) = end {
            all.resize(end.min(chars.len()), (kind, around));
            i = all.len();
            continue;
        }
        match c {
            '(' | '[' | '{' | '`' => open.push(c),
            ')' | ']' | '}' => { open.pop(); }
            _ => {}
        }
        all.push((Kind::Code, around));
        i += 1;
    }
    all
}

/// The line and the word of everything that will stay as it is, though it looks as if it should be filled in.
pub fn find(text: &str) -> Vec<(usize, &'static str)> {
    if !WORDS.iter().any(|w| text.contains(&format!("{{{w}}}"))) {
        return Vec::new();
    }
    let chars: Vec<char> = text.chars().collect();
    let kinds = kinds(&chars);
    let before = |at: usize| chars[..at].iter().rposition(|c| !c.is_whitespace());
    let after = |at: usize| (at..chars.len()).find(|n| !chars[*n].is_whitespace());
    let is = |at: Option<usize>, list: &str| at.is_some_and(|n| list.contains(chars[n]));
    let word_at = |end: Option<usize>| -> String {
        let end = end.map_or(0, |n| n + 1);
        let start = chars[..end].iter().rposition(|c| !c.is_alphanumeric()).map_or(0, |n| n + 1);
        chars[start..end].iter().collect()
    };
    let mut found = Vec::new();
    for word in WORDS {
        let name: Vec<char> = word.trim_end_matches('!').chars().collect();
        let (mut known, mut uses) = (false, Vec::new());
        for at in 0..chars.len().saturating_sub(name.len()) {
            let end = at + name.len();
            if chars[at..end] != name[..] || kinds[at].0 == Kind::Comment
                || (at > 0 && (chars[at - 1].is_alphanumeric() || "_$-".contains(chars[at - 1]))) || (chars[end].is_alphanumeric() || "_$-".contains(chars[end])) {
                continue;
            }
            let close = if chars[end] == '!' { end + 1 } else { end };
            if at > 0 && chars[at - 1] == '{' && chars.get(close) == Some(&'}') {
                let outer = before(at - 1);
                let next = after(close + 1);
                let then = next.and_then(|n| after(n + 1));
                // ({name}) => and const {name} = make a variable, <b>{name}</b> does not.
                let parameter = is(outer, "(,") && (is(next, ",:=") || (is(next, ")") && is(then, "={:")));
                if kinds[at].0 == Kind::Code && (parameter || ["const", "let", "var", "import", "export"].contains(&word_at(outer).as_str())) {
                    known = true;
                } else if (close > end) == word.ends_with('!') && !(at > 1 && "$!'\"".contains(chars[at - 2])) {
                    uses.push(1 + chars[..at].iter().filter(|c| **c == '\n').count());
                }
                continue;
            }
            if kinds[at].0 != Kind::Code {
                continue;
            }
            let (outer, next) = (before(at), after(end));
            let spread = at > 2 && chars[at - 3..at] == ['.', '.', '.'];
            let listed = (is(outer, "{([,") || spread) && (is(next, ",})]=") || (kinds[at].1 == '(' && is(next, ":?")));
            let renamed = is(outer, ":") && kinds[at].1 == '{' && is(next, ",}=");
            let arrow = next.is_some_and(|n| chars[n] == '=' && chars.get(n + 1) == Some(&'>'));
            known |= listed || renamed || arrow || DECLARES.contains(&word_at(outer).as_str());
        }
        if !known {
            found.extend(uses.into_iter().map(|line| (line, *word)));
        }
    }
    found.sort_unstable();
    found.dedup();
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_of_v1_are_found() {
        assert_eq!(find("import React from 'react';\nexport default () => (\n  <p title={name}>This is {name}, don't {version}</p>\n);"), [(3, "name"), (3, "version")]);
        assert_eq!(find("const a = `Made by {author} in ${mode}`;"), [(1, "author")]);
        assert_eq!(find("const a = { name: 'x', version: 1 };\n<Field name='a' /> /* {mode} */\n<b>{props.name} {name!} {version}</b>"), [(3, "name!"), (3, "version")]);
        assert_eq!(find("interface A {\n  name: string;\n}\n<b>{name}</b>"), [(4, "name")]);
    }

    #[test]
    fn variables_are_left_alone() {
        for code in [
            "const name = 'x'; <b>{name}</b>", "function A({ name }: Props) { return <b>{name}</b>; }", "const A = ({name}) => <b>{name}</b>;", "const {name} = x; <b>{name}</b>",
            "import { name } from './x'; <b>{name}</b>", "list.map((name) => <b>{name}</b>)", "list.map(name => <b>{name}</b>)", "const { data: name } = x; <b>{name}</b>",
            "function A(id: number, name: string) { return <b>{name}</b>; }", "const [name, setName] = useState(''); <b>{name}</b>", "import {name} from './x'; <b>{name}</b>",
            "import {\n  version,\n} from './x';\n<b>{version}</b>", "'{name}' !{name} ${name} // {name}", "function A({ id, name = 'x' }) { return <b>{name}</b>; }",
        ] {
            assert_eq!(find(code), [], "{code}");
        }
    }
}
