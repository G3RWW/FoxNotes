//! Wikilinks in a note's text: `[[Target]]`, `[[Target|shown]]`, `[[Target#Heading]]`, and
//! embeds `![[Target]]`. In a table the `|` is written `\|`. Only the target is kept. Tags and frontmatter come with the tag view.

/// The targets a text links to, sorted, without repeats.
pub fn targets(text: &str) -> Vec<String> {
    let mut out: Vec<String> = text
        .split("[[")
        .skip(1)
        .filter_map(|rest| rest.split_once("]]").map(|(inner, _)| inner))
        .filter_map(|inner| {
            let name = inner[..target_end(inner)].trim();
            (!name.is_empty() && !name.contains('\n')).then(|| name.to_owned())
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

/// Where the target ends in what is between `[[` and `]]`.
fn target_end(inner: &str) -> usize {
    let cut = inner.find(['|', '#']).unwrap_or(inner.len());
    match inner[cut..].starts_with('|') {
        true => inner[..cut].trim_end_matches('\\').len(),
        false => cut,
    }
}

/// Point every link to the note named `old` at `new` instead, keeping any folder part,
/// `|shown text` and `#heading`. Same matching as `targets` and backlinks. Returns the new
/// text and how many links changed.
/// shortcut: Markdown links `[x](Old.md)` are not rewritten yet; add with the link-format setting.
pub fn rewrite(text: &str, old: &str, new: &str) -> (String, usize) {
    let mut out = String::with_capacity(text.len());
    let mut count = 0;
    let mut rest = text;
    while let Some(i) = rest.find("[[") {
        out.push_str(&rest[..i + 2]);
        rest = &rest[i + 2..];
        let Some(end) = rest.find("]]") else { break };
        let mut inner = &rest[..end];
        // `[[a [[b]]`: only the last `[[` opens the link, as in `targets`.
        if let Some(j) = inner.rfind("[[") {
            out.push_str(&rest[..j + 2]);
            rest = &rest[j + 2..];
            inner = &inner[j + 2..];
        }
        let cut = target_end(inner);
        let target = inner[..cut].trim();
        let (folder, last) = target.rsplit_once('/').unwrap_or(("", target));
        if !inner.contains('\n') && same_name(last, old) {
            if !folder.is_empty() {
                out.push_str(folder);
                out.push('/');
            }
            out.push_str(new);
            out.push_str(&inner[cut..]);
            count += 1;
        } else {
            out.push_str(inner);
        }
        out.push_str("]]");
        rest = &rest[inner.len() + 2..];
    }
    out.push_str(rest);
    (out, count)
}

/// Whether two note names or paths differ at most in case, in any alphabet (`šuo` and `Šuo`).
pub fn same_name(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::{rewrite, targets};

    #[test]
    fn rewrite_keeps_alias_heading_folder_and_embeds() {
        let (text, n) = rewrite(
            "[[Old]] [[old|my words]] ![[Old#Part]] [[Notes/Old]] [[Older]] [[x [[Old]] [[Old",
            "Old",
            "New",
        );
        assert_eq!(n, 5);
        assert_eq!(
            text,
            "[[New]] [[New|my words]] ![[New#Part]] [[Notes/New]] [[Older]] [[x [[New]] [[Old"
        );
        assert_eq!(
            rewrite("no links", "Old", "New"),
            ("no links".to_owned(), 0)
        );
    }

    #[test]
    fn a_link_in_a_table_has_an_escaped_bar() {
        let row = "| [[Old\\|my words]] | [[Notes/Old\\|x]] |";
        assert_eq!(targets(row), ["Notes/Old", "Old"]);
        assert_eq!(
            rewrite(row, "Old", "New"),
            ("| [[New\\|my words]] | [[Notes/New\\|x]] |".to_owned(), 2)
        );
    }

    #[test]
    fn finds_targets_aliases_headings_and_embeds() {
        assert_eq!(
            targets("[[Home]] [[Projects/Plan|the plan]] ![[Pic]] [[Home#Top]]"),
            ["Home", "Pic", "Projects/Plan"]
        );
        assert!(targets("[[open only").is_empty());
        assert!(targets("[[]] [[|x]]").is_empty());
    }
}
