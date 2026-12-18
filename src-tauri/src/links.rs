//! Wikilinks in a note's text: `[[Target]]`, `[[Target|shown]]`, `[[Target#Heading]]`, and
//! embeds `![[Target]]`. Only the target is kept. Tags and frontmatter come with the tag view.

/// The targets a text links to, sorted, without repeats.
pub fn targets(text: &str) -> Vec<String> {
    let mut out: Vec<String> = text
        .split("[[")
        .skip(1)
        .filter_map(|rest| rest.split_once("]]").map(|(inner, _)| inner))
        .filter_map(|inner| {
            let name = inner.split(['|', '#']).next()?.trim();
            (!name.is_empty() && !name.contains('\n')).then(|| name.to_owned())
        })
        .collect();
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::targets;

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
