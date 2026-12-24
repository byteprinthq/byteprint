//! Colours of a theme: read from its stylesheet, compared for readability, shown in the terminal.

use std::collections::BTreeMap;

/// Red, green and blue, each from 0 to 1.
pub type Rgb = [f64; 3];
pub type Tokens = BTreeMap<String, String>;

/// The panel's own dark colours, for everything a theme leaves as it is.
const CLASSIC: &[(&str, &str)] = &[
    ("--background", "oklch(0.366 0.027 246.8)"), ("--foreground", "oklch(0.858 0.013 248)"),
    ("--card", "oklch(0.413 0.029 246.8)"), ("--card-foreground", "oklch(0.858 0.013 248)"),
    ("--popover", "oklch(0.478 0.027 246.6)"), ("--popover-foreground", "oklch(0.858 0.013 248)"),
    ("--primary", "oklch(0.55 0.188 259.8)"), ("--primary-foreground", "oklch(0.975 0.005 258.3)"),
    ("--muted-foreground", "oklch(0.617 0.023 250)"), ("--accent", "oklch(0.715 0.126 215.2)"),
];

/// Text on surface, what it is called, and the least contrast that is comfortable to read.
const PAIRS: &[(&str, &str, &str, f64)] = &[
    ("--foreground", "--background", "text", 4.5),
    ("--card-foreground", "--card", "text on cards", 4.5),
    ("--popover-foreground", "--popover", "text in menus", 4.5),
    ("--primary-foreground", "--primary", "text on buttons", 4.5),
    ("--muted-foreground", "--background", "quiet text", 3.0),
    ("--muted-foreground", "--card", "quiet text on cards", 3.0),
];

pub fn parse(text: &str) -> Option<Rgb> {
    let text = text.trim().to_lowercase();
    if let Some(hex) = text.strip_prefix('#') {
        let hex: String = if matches!(hex.len(), 3 | 4) { hex.chars().flat_map(|c| [c, c]).collect() } else { hex.into() };
        if !matches!(hex.len(), 6 | 8) || !hex.is_ascii() {
            return None;
        }
        let part = |n: usize| u8::from_str_radix(&hex[n..n + 2], 16).ok().map(|v| f64::from(v) / 255.0);
        return Some([part(0)?, part(2)?, part(4)?]);
    }
    let (name, rest) = text.split_once('(')?;
    let inner = rest.strip_suffix(')')?.split('/').next()?;
    let words: Vec<&str> = inner.split([' ', ',']).filter(|w| !w.is_empty()).collect();
    let number = |n: usize, whole: f64| -> Option<f64> {
        let word = words.get(n)?;
        match word.strip_suffix('%') {
            Some(percent) => percent.parse::<f64>().ok().map(|v| v / 100.0 * whole),
            None => word.trim_end_matches("deg").parse().ok(),
        }
    };
    match name.trim() {
        "rgb" | "rgba" => Some([number(0, 255.0)? / 255.0, number(1, 255.0)? / 255.0, number(2, 255.0)? / 255.0]),
        "oklch" => {
            let (l, c, h) = (number(0, 1.0)?, number(1, 0.4)?, number(2, 360.0)?.to_radians());
            let (a, b) = (c * h.cos(), c * h.sin());
            let cube = |x: f64| x * x * x;
            let long = cube(l + 0.396_337_777_4 * a + 0.215_803_757_3 * b);
            let middle = cube(l - 0.105_561_345_8 * a - 0.063_854_172_8 * b);
            let short = cube(l - 0.089_484_177_5 * a - 1.291_485_548 * b);
            let linear = [
                4.076_741_662_1 * long - 3.307_711_591_3 * middle + 0.230_969_929_2 * short,
                -1.268_438_004_6 * long + 2.609_757_401_1 * middle - 0.341_319_396_5 * short,
                -0.004_196_086_3 * long - 0.703_418_614_7 * middle + 1.707_614_701 * short,
            ];
            Some(linear.map(|x| {
                let x = x.clamp(0.0, 1.0);
                if x <= 0.003_130_8 { 12.92 * x } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 }
            }))
        }
        _ => None,
    }
}

/// How far two colours are apart in brightness, from 1 (same) to 21 (black on white).
pub fn contrast(a: Rgb, b: Rgb) -> f64 {
    let light = |c: Rgb| {
        let [r, g, b] = c.map(|x| if x <= 0.040_45 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    };
    let (a, b) = (light(a) + 0.05, light(b) + 0.05);
    a.max(b) / a.min(b)
}

/// The variables a stylesheet sets for one scheme: `:root` first, then `.dark` or `.light`.
pub fn tokens(css: &str, scheme: &str) -> Tokens {
    let mut css = css.to_string();
    while let Some(start) = css.find("/*") {
        let end = css[start..].find("*/").map_or(css.len(), |n| start + n + 2);
        css.replace_range(start..end, " ");
    }
    let mut found = Tokens::new();
    for wanted in [":root", &format!(".{scheme}")] {
        for block in css.split('}') {
            let Some((head, body)) = block.rsplit_once('{') else { continue };
            let head = head.rsplit(['{', ';']).next().unwrap_or(head);
            if !head.split(',').any(|s| s.trim() == wanted) {
                continue;
            }
            for (name, value) in body.split(';').filter_map(|d| d.split_once(':')) {
                if name.trim().starts_with("--") {
                    found.insert(name.trim().into(), value.trim().into());
                }
            }
        }
    }
    found
}

fn find(tokens: &Tokens, name: &str, depth: u8) -> Option<Rgb> {
    let value = tokens.get(name).map(String::as_str).or_else(|| CLASSIC.iter().find(|(n, _)| *n == name).map(|(_, v)| *v))?;
    if let Some(inner) = value.strip_prefix("var(").and_then(|v| v.strip_suffix(')')) {
        let (other, spare) = inner.split_once(',').unwrap_or((inner, ""));
        return if depth == 0 { None } else { find(tokens, other.trim(), depth - 1).or_else(|| parse(spare)) };
    }
    parse(value)
}

/// The colours that give the best idea of a theme.
pub fn palette(tokens: &Tokens) -> Vec<Rgb> {
    ["--background", "--card", "--popover", "--primary", "--accent", "--foreground"].iter().filter_map(|n| find(tokens, n, 4)).collect()
}

/// Every pair the theme touches: its name, its contrast, and whether that is enough.
pub fn readable(tokens: &Tokens) -> Vec<(&'static str, f64, bool)> {
    PAIRS.iter()
        .filter(|(text, on, ..)| tokens.contains_key(*text) || tokens.contains_key(*on))
        .filter_map(|(text, on, name, least)| {
            let far = contrast(find(tokens, text, 4)?, find(tokens, on, 4)?);
            Some((*name, far, far >= *least))
        })
        .collect()
}

/// Colours written into a stylesheet that will not change with a theme.
pub fn fixed(css: &str) -> Vec<String> {
    let mut found = Vec::new();
    for block in css.split('}') {
        let Some((_, body)) = block.rsplit_once('{') else { continue };
        for (name, value) in body.split(';').filter_map(|d| d.split_once(':')) {
            if name.trim().starts_with("--") || value.contains("var(") || value.contains("url(") {
                continue;
            }
            let value = value.trim().trim_end_matches("!important").to_lowercase();
            for (n, _) in value.match_indices(['#', 'r', 'o']) {
                let rest = &value[n..];
                let end = if let Some(hex) = rest.strip_prefix('#') { hex.find(|c: char| !c.is_ascii_hexdigit()).map_or(rest.len(), |e| e + 1) }
                    else if rest.starts_with("rgb") || rest.starts_with("oklch(") { rest.find(')').map_or(rest.len(), |e| e + 1) }
                    else { continue };
                let color = &rest[..end];
                // Black, white and see-through are fine in every theme: shadows, scrims.
                let plain = parse(color).is_none_or(|c| c == [0.0; 3] || c == [1.0; 3]);
                if !plain && !found.iter().any(|f| f == color) {
                    found.push(color.to_string());
                }
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_colours_and_contrast() {
        let near = |a: Rgb, b: Rgb| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.01);
        assert!(near(parse("#fff").unwrap(), [1.0; 3]) && near(parse("rgb(255 0 0 / 50%)").unwrap(), [1.0, 0.0, 0.0]));
        // Red in oklch.
        assert!(near(parse("oklch(62.796% 0.25768 29.234)").unwrap(), [1.0, 0.0, 0.0]));
        assert!((contrast([0.0; 3], [1.0; 3]) - 21.0).abs() < 0.01);
        assert!(parse("#12").is_none() && parse("red").is_none() && parse("#éa").is_none() && parse("oklch(").is_none());
    }

    #[test]
    fn reads_a_theme() {
        let css = "/* .dark{--card:#fff} */:root{--radius:1rem;--primary:var(--mine, #112233)}@media print{.dark{--card:#000}}.dark{--background:#101010;--foreground:#202020}.light{--background:#ffffff}";
        let dark = tokens(css, "dark");
        assert_eq!(dark["--background"], "#101010");
        assert_eq!(tokens(css, "light")["--background"], "#ffffff");
        assert!(readable(&dark).iter().any(|(name, _, good)| *name == "text" && !good));
        assert_eq!(palette(&dark).len(), 6);
        assert!(readable(&Tokens::new()).is_empty());
    }

    #[test]
    fn finds_fixed_colours() {
        let css = ".a-x{color:#ff0000;border:1px solid rgb(1,2,3);background:var(--card,#123456)}.a-y{box-shadow:0 0 1px #0003;--a-z:#444444;color:currentcolor}";
        assert_eq!(fixed(css), ["#ff0000", "rgb(1,2,3)"]);
    }
}
