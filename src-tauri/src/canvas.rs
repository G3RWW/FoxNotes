//! Moodboards (JSON Canvas): pointing the cards of a renamed note at its new path.

use serde_json::value::RawValue;
use std::collections::HashMap;

/// Point every `file` card for the note at vault path `old` at `new` instead, ignoring case.
/// Returns the new text and how many cards changed. Only those path values change: the parser is
/// used just to find where they are, so every other byte stays as it was. Text that is not a
/// board comes back unchanged.
pub fn repoint(text: &str, old: &str, new: &str) -> (String, usize) {
    let old = old.to_lowercase();
    let new = serde_json::Value::from(new).to_string();
    let mut out = String::with_capacity(text.len());
    let (mut count, mut copied) = (0, 0);
    for value in file_values(text) {
        if serde_json::from_str::<String>(value).is_ok_and(|f| f.to_lowercase() == old) {
            // `value` is a slice of `text`, so the distance between them is its position.
            let start = value.as_ptr() as usize - text.as_ptr() as usize;
            out.push_str(&text[copied..start]);
            out.push_str(&new);
            copied = start + value.len();
            count += 1;
        }
    }
    out.push_str(&text[copied..]);
    (out, count)
}

/// The raw JSON of `file` in every card of type "file", as slices of `text`, in order.
fn file_values(text: &str) -> Vec<&str> {
    type Object<'a> = HashMap<String, &'a RawValue>;
    let Ok(board) = serde_json::from_str::<Object>(text) else {
        return Vec::new();
    };
    let nodes: Vec<&RawValue> = board
        .get("nodes")
        .and_then(|n| serde_json::from_str(n.get()).ok())
        .unwrap_or_default();
    nodes
        .into_iter()
        .filter_map(|n| serde_json::from_str::<Object>(n.get()).ok())
        .filter(|n| {
            n.get("type")
                .is_some_and(|t| serde_json::from_str::<String>(t.get()).is_ok_and(|t| t == "file"))
        })
        .filter_map(|n| n.get("file").map(|f| f.get()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::repoint;

    #[test]
    fn only_the_matching_paths_change() {
        // Odd spacing, key order, numbers, unknown keys, and look-alikes that are not note cards.
        let board = r##"{
  "zoom" : 1.0e2, "nodes":[
	{"id":"a","x":-0.50,"file" : "Folder/Note.md" ,"type":"file","subpath":"#Folder/Note.md","mine":[1.0,{"type":"file","file":"Folder/Note.md"}]},
	{"id":"b","type":"text","text":"\"type\":\"file\",\"file\": \"Folder/Note.md\" \ud83e","file":"Folder/Note.md"},
	{"type":"file","file":"fOLDER/note.MD","width":100000000000000000000001},
	{"type":"file","file":"Other/Note.md"},   {"type":"file","file":"Note.md"},
	{"type":"file","file":"Folder/Note.md.md"}, {"type":"file"}, {"type":"file","file":7}, null
  ],
  "edges":[{"id":"e","fromNode":"a","type":"file","file":"Folder/Note.md"}],"file":"Folder/Note.md"
}
"##;
        let expected = board
            .replacen(
                r#""file" : "Folder/Note.md""#,
                r#""file" : "Folder/New.md""#,
                1,
            )
            .replacen("fOLDER/note.MD", "Folder/New.md", 1);
        assert_eq!(
            repoint(board, "Folder/Note.md", "Folder/New.md"),
            (expected, 2)
        );
        assert_eq!(
            repoint(board, "Folder/Gone.md", "Folder/New.md"),
            (board.to_owned(), 0)
        );
    }

    #[test]
    fn escaped_and_non_ascii_paths() {
        let card = |file: &str| format!(r#"{{"nodes":[{{"type":"file","file":"{file}"}}]}}"#);
        for stored in [
            r"Darbai\/\u0160uo.md",
            r"Darbai/\u0161uo.md",
            "darbai/šuo.md",
        ] {
            assert_eq!(
                repoint(&card(stored), "Darbai/Šuo.md", "Darbai/Lapė 🦊.md"),
                (card("Darbai/Lapė 🦊.md"), 1),
                "{stored}"
            );
        }
        // Android allows quotes and backslashes in folder names; they must not break the file.
        assert_eq!(
            repoint(&card("a.md"), "a.md", r#"x"\y/a.md"#).0,
            card(r#"x\"\\y/a.md"#)
        );
    }

    #[test]
    fn a_change_of_case_only() {
        let board = r#"{"nodes":[{"type":"file","file":"note.md"}]}"#;
        assert_eq!(
            repoint(board, "note.md", "Note.md"),
            (board.replace("note.md", "Note.md"), 1)
        );
    }

    #[test]
    fn text_that_is_not_a_board_is_left_alone() {
        for text in [
            "",
            "  \n",
            "not json",
            "[]",
            "null",
            "{}",
            r#"{"nodes":{}}"#,
            r#"{"nodes":[{"type":"file","file":"a.md"}]"#,
            r#"{"nodes":[{"type":"file","file":"a.md"}]} extra"#,
        ] {
            assert_eq!(repoint(text, "a.md", "b.md"), (text.to_owned(), 0));
        }
    }
}
