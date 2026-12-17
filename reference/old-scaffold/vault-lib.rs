use serde::Serialize;
use std::fs;
use std::path::{Component, Path, PathBuf};
use walkdir::WalkDir;

#[derive(Serialize)]
pub struct NoteEntry {
    path: String,
    name: String,
}

fn is_hidden(name: &std::ffi::OsStr) -> bool {
    name.to_string_lossy().starts_with('.')
}

#[tauri::command]
fn list_notes(vault: String) -> Result<Vec<NoteEntry>, String> {
    let root = Path::new(&vault);
    if !root.is_dir() {
        return Err(format!("not a directory: {vault}"));
    }
    let mut out = Vec::new();
    let walker = WalkDir::new(root).into_iter().filter_entry(|e| {
        e.depth() == 0 || !(e.file_type().is_dir() && is_hidden(e.file_name()))
    });
    for entry in walker.filter_map(Result::ok) {
        if !entry.file_type().is_file() {
            continue;
        }
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("md")) != Some(true) {
            continue;
        }
        let Ok(rel) = p.strip_prefix(root) else { continue };
        let path = rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/");
        let name = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        out.push(NoteEntry { path, name });
    }
    out.sort_by(|a, b| a.path.to_lowercase().cmp(&b.path.to_lowercase()));
    Ok(out)
}

/// Resolve a vault-relative path to a Markdown note.
/// Rejects absolute paths, `..`, hidden files/folders (so `.obsidian/`, `.git/`
/// and `.trash/` are never touched), non-`.md` files, and symlink escapes.
fn resolve(vault: &str, path: &str) -> Result<PathBuf, String> {
    let rel = Path::new(path);
    if path.is_empty() || rel.is_absolute() {
        return Err("invalid path".into());
    }
    let all_visible_normal = rel.components().all(|c| match c {
        Component::Normal(s) => !is_hidden(s),
        _ => false,
    });
    if !all_visible_normal {
        return Err("invalid path".into());
    }
    let is_md = rel.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("md")) == Some(true);
    if !is_md {
        return Err("only .md notes can be opened".into());
    }
    let root = fs::canonicalize(vault).map_err(|e| e.to_string())?;
    let full = root.join(rel);
    // Canonicalize the deepest existing ancestor (the file may not exist yet) and verify containment.
    let anchor = if full.exists() { full.clone() } else { full.parent().map(Path::to_path_buf).ok_or("invalid path")? };
    let canon = fs::canonicalize(&anchor).map_err(|e| e.to_string())?;
    if !canon.starts_with(&root) {
        return Err("path escapes vault".into());
    }
    Ok(full)
}

#[tauri::command]
fn read_note(vault: String, path: String) -> Result<String, String> {
    let full = resolve(&vault, &path)?;
    fs::read_to_string(full).map_err(|e| e.to_string())
}

#[tauri::command]
fn write_note(vault: String, path: String, content: String) -> Result<(), String> {
    let full = resolve(&vault, &path)?;
    let dir = full.parent().ok_or("invalid path")?;
    let file_name = full.file_name().ok_or("invalid path")?.to_string_lossy();
    let tmp = dir.join(format!(".{file_name}.foxnotes.tmp"));
    fs::write(&tmp, content).map_err(|e| e.to_string())?;
    fs::rename(&tmp, &full).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        e.to_string()
    })
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![list_notes, read_note, write_note])
        .run(tauri::generate_context!())
        .expect("error while running FoxNotes");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_vault(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("foxnotes-test-{}-{tag}", std::process::id()));
        fs::create_dir_all(dir.join(".obsidian")).unwrap();
        fs::create_dir_all(dir.join("Projects")).unwrap();
        dir
    }

    #[test]
    fn path_rules() {
        let v = temp_vault("rules");
        let vs = v.to_str().unwrap();
        assert!(resolve(vs, "Note.md").is_ok());
        assert!(resolve(vs, "Projects/Roadmap.md").is_ok());
        assert!(resolve(vs, "notes..v2.md").is_ok());
        assert!(resolve(vs, "../outside.md").is_err());
        assert!(resolve(vs, ".obsidian/workspace.json").is_err());
        assert!(resolve(vs, ".obsidian/x.md").is_err());
        assert!(resolve(vs, "Projects/image.png").is_err());
        assert!(resolve(vs, "").is_err());
        assert!(resolve(vs, "C:/Windows/x.md").is_err());
        let _ = fs::remove_dir_all(&v);
    }

    #[test]
    fn write_then_read_and_list() {
        let v = temp_vault("io");
        let vs = v.to_str().unwrap().to_string();
        write_note(vs.clone(), "Projects/Roadmap.md".into(), "# Hi".into()).unwrap();
        write_note(vs.clone(), "Projects/Roadmap.md".into(), "# Hi again".into()).unwrap();
        assert_eq!(read_note(vs.clone(), "Projects/Roadmap.md".into()).unwrap(), "# Hi again");
        fs::write(v.join(".obsidian/hidden.md"), "x").unwrap();
        let notes = list_notes(vs).unwrap();
        let paths: Vec<_> = notes.iter().map(|n| n.path.as_str()).collect();
        assert_eq!(paths, vec!["Projects/Roadmap.md"]);
        let _ = fs::remove_dir_all(&v);
    }
}
