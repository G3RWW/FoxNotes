//! Top-level frontmatter properties, for table views: `key: value` (quotes dropped), and lists as
//! `[a, b]` or `- a` lines, joined with ", ". Values are kept as display text.
//! shortcut: nested maps and multi-line strings are skipped; upgrade to a real YAML parser when
//! views need typed values (numbers, dates) for sorting and filters.

use std::collections::BTreeMap;

pub fn properties(text: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut lines = text.lines();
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
    }
}
