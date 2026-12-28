//! Tags in a note, the way Obsidian reads them: inline `#tag` or `#area/sub` after a space or at a
//! line start (letters, digits, `_`, `-`, `/`, not only digits), plus frontmatter `tags:` as
//! `[a, b]`, `a, b` or a `- a` list. Code fences and inline code are skipped. Returned without
//! `#`, lower case (Obsidian treats tags case-insensitively), sorted, without repeats.

pub fn tags(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lines = text.lines().peekable();
    if lines.peek() == Some(&"---") {
        lines.next();
        let mut in_tags = false;
        for line in lines.by_ref() {
            if line == "---" {
                break;
            }
            if let Some(list) = line.strip_prefix("tags:") {
                in_tags = true;
                let list = list.trim().trim_start_matches('[').trim_end_matches(']');
                out.extend(list.split(',').map(clean).filter(|t| !t.is_empty()));
            } else if let (true, Some(item)) = (in_tags, line.trim_start().strip_prefix("- ")) {
                out.push(clean(item));
            } else {
                in_tags = false;
            }
        }
    }
    let mut fenced = false;
    for line in lines {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        // Every other backtick-separated piece is inline code.
        for (i, part) in line.split('`').enumerate() {
            if i % 2 == 1 {
                continue;
            }
            let mut prev = ' ';
            for (at, c) in part.char_indices() {
                if c == '#' && prev.is_whitespace() {
                    let tag: String = part[at + 1..]
                        .chars()
                        .take_while(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '/'))
                        .collect();
                    if tag.chars().any(|c| !c.is_ascii_digit()) {
                        out.push(tag.to_lowercase());
                    }
                }
                prev = c;
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

fn clean(t: &str) -> String {
    t.trim()
        .trim_matches(['"', '\''])
        .trim_start_matches('#')
        .to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::tags;

    #[test]
    fn inline_and_frontmatter_tags() {
        let note = "---\ntags: [Work, \"#ideas\"]\ntitle: x\n---\n# Heading\nSee #Work and #area/sub-1 #2024 a#b\n`#code` ok #ünïcode\n```\n#fenced\n```";
        assert_eq!(tags(note), ["area/sub-1", "ideas", "work", "ünïcode"]);
        assert_eq!(tags("---\ntags:\n  - a\n  - b\n---\n#c"), ["a", "b", "c"]);
        assert_eq!(tags("\u{feff}---\ntags: a\n---\n"), ["a"]);
        assert!(tags("no tags # here, url.com/#x").is_empty());
    }
}
