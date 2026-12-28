//! Top-level frontmatter properties, for table views: `key: value` (quotes dropped), and lists as
//! `[a, b]` or `- a` lines, joined with ", ". Values are kept as display text.
//! shortcut: nested maps and multi-line strings are skipped; upgrade to a real YAML parser when
//! views need typed values (numbers, dates) for sorting and filters.

use std::collections::BTreeMap;

/// A byte order mark, which some programs write in front of a note.
const BOM: char = '\u{feff}';

pub fn properties(text: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut lines = text.strip_prefix(BOM).unwrap_or(text).lines();
    if lines.next() != Some("---") {
        return out;
    }
    let mut list: Option<(String, Vec<String>)> = None;
    for line in lines {
        if line == "---" {
            break;
        }
        if let (Some((_, items)), Some(item)) =
            (list.as_mut(), line.trim_start().strip_prefix("- "))
        {
            items.push(unquote(item).to_string());
            continue;
        }
        if let Some((key, items)) = list.take() {
            out.insert(key, items.join(", "));
        }
        if line.starts_with([' ', '\t', '#']) {
            continue;
        }
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let (key, value) = (key.trim().to_string(), value.trim());
        if key.is_empty() {
            continue;
        }
        if value.is_empty() {
            list = Some((key, Vec::new()));
        } else if let Some(inner) = value.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
            let items: Vec<&str> = inner
                .split(',')
                .map(|i| unquote(i.trim()))
                .filter(|i| !i.is_empty())
                .collect();
            out.insert(key, items.join(", "));
        } else {
            out.insert(key, unquote(value).to_string());
        }
    }
    if let Some((key, items)) = list {
        out.insert(key, items.join(", "));
    }
    out
}

/// `text` with top-level property `key` set to `value` (one line), everything else untouched,
/// line endings kept. Adds the property, or a frontmatter block, when missing. Refuses list,
/// block and multi-line values rather than guess, so a note is never mangled.
pub fn set(text: &str, key: &str, value: &str) -> Result<String, String> {
    if key.is_empty() || key.contains([':', '\n', '\r']) || key.starts_with([' ', '-', '#']) {
        return Err("invalid property name".into());
    }
    if value.contains(['\n', '\r']) {
        return Err("a property value must be one line".into());
    }
    if let Some(text) = text.strip_prefix(BOM) {
        return Ok(format!("{BOM}{}", set(text, key, value)?));
    }
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let needs_quotes = value.contains(": ")
        || value.contains(" #")
        || value.ends_with(':')
        || value.starts_with(|c: char| "-?:,[]{}#&*!|>'\"%@`".contains(c) || c.is_whitespace())
        || value.ends_with(char::is_whitespace);
    let shown = if needs_quotes {
        serde_json::to_string(value).map_err(|e| e.to_string())?
    } else {
        value.to_string()
    };
    let line = if value.is_empty() {
        format!("{key}:{nl}")
    } else {
        format!("{key}: {shown}{nl}")
    };
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    let bare = |l: &str| l.trim_end_matches(['\n', '\r']).to_string();
    if lines.first().map(|l| bare(l)) != Some("---".into()) {
        return Ok(format!("---{nl}{line}---{nl}{text}"));
    }
    let close = lines
        .iter()
        .skip(1)
        .position(|l| bare(l) == "---")
        .map(|i| i + 1)
        .ok_or("the frontmatter has no closing ---")?;
    let mut out: Vec<String> = lines.iter().map(|l| l.to_string()).collect();
    let found = (1..close).find(|&i| {
        bare(lines[i])
            .split_once(':')
            .is_some_and(|(k, _)| k == key)
    });
    match found {
        Some(i) => {
            let current = bare(lines[i]);
            let old = current.split_once(':').map(|(_, v)| v.trim()).unwrap_or("");
            let next_nested = lines
                .get(i + 1)
                .is_some_and(|n| i + 1 < close && n.starts_with([' ', '\t', '-']));
            if old.starts_with(['[', '{', '|', '>']) || (old.is_empty() && next_nested) {
                return Err(format!("{key} holds a list or block; edit it in the note"));
            }
            out[i] = line;
        }
        None => out.insert(close, line),
    }
    Ok(out.concat())
}

fn unquote(v: &str) -> &str {
    let v = v.trim();
    for q in ['"', '\''] {
        if let Some(inner) = v.strip_prefix(q).and_then(|v| v.strip_suffix(q)) {
            return inner;
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_scalars_and_lists() {
        let text = "---\nstatus: \"draft\"\ntags: [a, 'b']\naliases:\n  - One\n  - Two\nempty:\nnested:\n  x: 1\n---\nbody: not a property\n";
        let p = properties(text);
        assert_eq!(p["status"], "draft");
        assert_eq!(p["tags"], "a, b");
        assert_eq!(p["aliases"], "One, Two");
        assert_eq!(p["empty"], "");
        assert_eq!(p["nested"], "");
        assert!(!p.contains_key("x") && !p.contains_key("body"));
        assert!(properties("no frontmatter").is_empty());
        assert_eq!(properties("\u{feff}---\na: 1\n---\n")["a"], "1");
    }

    #[test]
    fn sets_one_property_and_keeps_the_rest() {
        let text = "---\r\nstatus: draft\r\ntags: [a]\r\n---\r\nbody\r\n";
        assert_eq!(
            set(text, "status", "done").unwrap(),
            text.replace("draft", "done")
        );
        assert_eq!(
            set(text, "rating", "a: b").unwrap(),
            text.replace("tags: [a]\r\n", "tags: [a]\r\nrating: \"a: b\"\r\n")
        );
        assert_eq!(
            set("body", "status", "done").unwrap(),
            "---\nstatus: done\n---\nbody"
        );
        for text in ["body", text] {
            assert_eq!(
                set(&format!("\u{feff}{text}"), "status", "done").unwrap(),
                format!("\u{feff}{}", set(text, "status", "done").unwrap())
            );
        }
        assert_eq!(properties(&set(text, "status", "").unwrap())["status"], "");
        assert!(set(text, "tags", "x").is_err(), "lists are refused");
        assert!(set("---\nlist:\n  - a\n---\n", "list", "x").is_err());
        assert!(set("---\nno end\n", "a", "b").is_err());
        assert!(set(text, "status", "two\nlines").is_err());
    }
}
