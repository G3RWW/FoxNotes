//! Open checklist items in a note: `- [ ] text`, `* [ ]`, `+ [ ]` or `1. [ ]`, any indent, outside
//! code fences. A due date written the Obsidian Tasks plugin way (`📅 2026-12-20`) is read too.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    /// 1-based line number.
    pub line: usize,
    pub text: String,
    /// `YYYY-MM-DD` when the line has `📅 YYYY-MM-DD`.
    pub due: Option<String>,
}

pub fn open_tasks(text: &str) -> Vec<Task> {
    let mut fenced = false;
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        let item = line.trim_start();
        if item.starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        let rest = ["- ", "* ", "+ "]
            .iter()
            .find_map(|m| item.strip_prefix(m))
            .or_else(|| {
                let digits =
                    item.len() - item.trim_start_matches(|c: char| c.is_ascii_digit()).len();
                (digits > 0)
                    .then(|| item[digits..].strip_prefix(". "))
                    .flatten()
            });
        let Some(task) = rest.and_then(|r| r.strip_prefix("[ ] ")) else {
            continue;
        };
        let due = task.split_once('📅').and_then(|(_, after)| {
            let d = after.trim_start().get(..10)?;
            let ok = d.bytes().enumerate().all(|(i, c)| {
                if i == 4 || i == 7 {
                    c == b'-'
                } else {
                    c.is_ascii_digit()
                }
            });
            ok.then(|| d.to_owned())
        });
        out.push(Task {
            line: i + 1,
            text: task.trim().to_owned(),
            due,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_open_tasks_and_due_dates() {
        let note = "- [ ] buy milk\n- [x] done\n  * [ ] nested 📅 2026-12-20\n3. [ ] numbered\n```\n- [ ] in code\n```\n- [] not a task\n- [ ] bad date 📅 soon";
        let tasks = open_tasks(note);
        let got: Vec<_> = tasks
            .iter()
            .map(|t| (t.line, t.text.as_str(), t.due.as_deref()))
            .collect();
        assert_eq!(
            got,
            [
                (1, "buy milk", None),
                (3, "nested 📅 2026-12-20", Some("2026-12-20")),
                (4, "numbered", None),
                (9, "bad date 📅 soon", None),
            ]
        );
    }
}
