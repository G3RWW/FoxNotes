//! Text from elsewhere (a Notion export, a calendar file) as a file name and as a YAML value, and
//! percent-encoded text.

/// A title as a file name that Windows and links in Obsidian can hold: `nameless` when nothing is
/// left of it, never hidden, and never a path.
pub fn file_name(title: &str, nameless: &str) -> String {
    let mut name: String = title
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' | '#' | '^' | '[' | ']' => '-',
            c if c.is_control() => ' ',
            c => c,
        })
        .collect();
    // Windows allows 255 units; this leaves room for a number and an extension.
    let mut units = 0;
    name.retain(|c| {
        units += c.len_utf16();
        units <= 200
    });
    let edge = |c: char| c == '.' || c.is_whitespace();
    let name = name.trim_matches(edge);
    let first = name.split('.').next().unwrap_or("").trim_end();
    let device = |prefix: &str| {
        first
            .get(..3)
            .is_some_and(|start| start.eq_ignore_ascii_case(prefix))
            && matches!(first[3..].chars().collect::<Vec<_>>()[..],
                [c] if c.is_ascii_digit() || matches!(c, '¹' | '²' | '³'))
    };
    let reserved = ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"]
        .iter()
        .any(|name| first.eq_ignore_ascii_case(name));
    if name.is_empty() {
        nameless.into()
    } else if reserved || device("COM") || device("LPT") {
        format!("_{name}")
    } else {
        name.into()
    }
}

/// Undo percent-encoding; text that isn't encoded properly comes back as it is.
pub fn decode(text: &str) -> String {
    let hex = |byte: &u8| char::from(*byte).to_digit(16);
    let mut out = Vec::with_capacity(text.len());
    let mut bytes = text.as_bytes();
    while let [first, rest @ ..] = bytes {
        bytes = rest;
        if *first == b'%'
            && let [a, b, after @ ..] = rest
            && let (Some(a), Some(b)) = (hex(a), hex(b))
        {
            out.push((a * 16 + b) as u8);
            bytes = after;
        } else {
            out.push(*first);
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| text.to_owned())
}

/// What starts something else than text in YAML.
pub const INDICATORS: [char; 19] = [
    '-', '?', ':', ',', '[', ']', '{', '}', '#', '&', '*', '!', '|', '>', '\'', '"', '%', '@', '`',
];

/// A property value in YAML, which props.rs and Obsidian read back exactly; nothing when there is
/// no such way.
pub fn scalar(value: &str) -> Option<String> {
    let odd = |c: char| {
        (c.is_control() && c != '\t') || matches!(c, '\u{2028}' | '\u{2029}' | '\u{feff}')
    };
    if value.contains(odd) {
        return None;
    }
    let plain = value.trim() == value
        && !value.is_empty()
        && !value.starts_with(INDICATORS)
        && !value.ends_with(':')
        && ![": ", ":\t", " #", "\t#"]
            .iter()
            .any(|mark| value.contains(mark))
        && !looks_typed(value);
    if plain || is_number(value) {
        return Some(value.into());
    }
    // props.rs takes the quotes off and changes nothing between them.
    if !value.contains(['"', '\\']) {
        Some(format!("\"{value}\""))
    } else if !value.contains('\'') {
        Some(format!("'{value}'"))
    } else {
        None
    }
}

/// A number that is the same after it was read and written again.
pub fn is_number(value: &str) -> bool {
    let digits = value.strip_prefix('-').unwrap_or(value);
    let (whole, part) = digits.split_once('.').unwrap_or((digits, "0"));
    let all_digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    all_digits(whole)
        && all_digits(part)
        && (whole == "0" || !whole.starts_with('0'))
        && digits.len() <= 15
}

/// Whether YAML could read this text as a number, a date, yes or no, or nothing.
fn looks_typed(value: &str) -> bool {
    const WORDS: [&str; 13] = [
        "null", "~", "true", "false", "yes", "no", "on", "off", "y", "n", ".inf", "+.inf", ".nan",
    ];
    WORDS.iter().any(|word| value.eq_ignore_ascii_case(word))
        || value.contains(|c: char| c.is_ascii_digit())
            && value
                .chars()
                .all(|c| c.is_ascii_hexdigit() || "+-_.,: xXoOtTzZ".contains(c))
}
