//! Local notes library inspired by RustyNotes: plain text & Markdown files with atomic writes and `.trash`.
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;

static SERIAL: AtomicU64 = AtomicU64::new(0);

fn serial() -> String {
    let nanos = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_nanos();
    format!("{}-{nanos}-{}", std::process::id(), SERIAL.fetch_add(1, Ordering::Relaxed))
}

/// Write `data` to a sibling temp file, sync it, and rename it into place.
pub fn atomic_write(path: &Path, data: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_file_name(format!(".zuno-note-{}.tmp", serial()));
    let mut f = OpenOptions::new().create_new(true).write(true).open(&tmp)?;
    let res = (|| {
        f.write_all(data)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, path)
    })();
    if res.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    res
}

pub fn is_note_file(path: &Path) -> bool {
    matches!(path.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase().as_str(), "md" | "markdown" | "txt" | "text" | "log" | "json" | "toml" | "yaml" | "yml")
}

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub title: String,
    pub body: String,
    pub preview: String,
    pub path: PathBuf,
    pub modified: u64,
}

impl Note {
    pub fn from_text(path: PathBuf, body: String, modified: u64) -> Self {
        let title = path.file_stem().and_then(|s| s.to_str()).unwrap_or("Untitled").to_string();
        let preview = body.lines().map(str::trim).find(|s| !s.is_empty()).unwrap_or("").chars().take(70).collect();
        Self { title, body, preview, path, modified }
    }

    pub fn matches(&self, query: &str) -> bool {
        let q = query.trim().to_ascii_lowercase();
        q.is_empty() || self.title.to_ascii_lowercase().contains(&q) || self.body.to_ascii_lowercase().contains(&q)
    }
}

/// Loads all note files directly inside `dir` (ignoring `.trash` and subfolders), newest first.
pub fn load(dir: &Path) -> Vec<Note> {
    let Ok(rd) = fs::read_dir(dir) else { return vec![] };
    let mut out = vec![];
    for entry in rd.flatten() {
        let path = entry.path();
        if !path.is_file() || !is_note_file(&path) {
            continue;
        }
        let Ok(body) = fs::read_to_string(&path) else { continue };
        let modified = entry.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
        out.push(Note::from_text(path, body, modified));
    }
    out.sort_by(|a, b| b.modified.cmp(&a.modified).then_with(|| a.title.cmp(&b.title)));
    out
}

/// Creates a unique `.txt` note in `dir`.
pub fn create(dir: &Path, name: &str) -> io::Result<Note> {
    fs::create_dir_all(dir)?;
    let stem = name.trim();
    let base = if stem.is_empty() { "Untitled" } else { stem };
    let mut path = dir.join(format!("{base}.txt"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{base} {n}.txt"));
        n += 1;
    }
    atomic_write(&path, b"")?;
    let modified = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_secs();
    Ok(Note::from_text(path, String::new(), modified))
}

/// Gives a note another name; never over another note. Returns where it is now.
pub fn rename(path: &Path, name: &str) -> io::Result<PathBuf> {
    // What a file name cannot hold is left out, so that nothing lands in another folder.
    let name: String = name.chars().filter(|c| !c.is_control() && !r#"<>:"/\|?*"#.contains(*c)).collect();
    let name = name.trim().trim_end_matches('.');
    if name.is_empty() {
        return Ok(path.to_path_buf());
    }
    let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("txt");
    let to = path.with_file_name(format!("{name}.{ext}"));
    // Only the case of the letters changing is the same file, not another one.
    let same = to.to_string_lossy().to_lowercase() == path.to_string_lossy().to_lowercase();
    if to.exists() && !same {
        return Err(io::Error::new(io::ErrorKind::AlreadyExists, "a note has that name"));
    }
    fs::rename(path, &to)?;
    Ok(to)
}

/// Moves a note into `dir/.trash/` rather than deleting it permanently.
pub fn trash(dir: &Path, path: &Path) -> io::Result<()> {
    let bin = dir.join(".trash");
    fs::create_dir_all(&bin)?;
    let name = path.file_name().unwrap_or_default();
    let mut dest = bin.join(name);
    if dest.exists() {
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("note");
        let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("txt");
        dest = bin.join(format!("{stem}-{}.{ext}", serial()));
    }
    fs::rename(path, dest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_and_search() {
        let n = Note::from_text(PathBuf::from("todo.md"), "\n  Buy milk\nSecond line".into(), 10);
        assert_eq!(n.title, "todo");
        assert_eq!(n.preview, "Buy milk");
        assert!(n.matches("milk"));
        assert!(n.matches("TODO"));
        assert!(!n.matches("coffee"));
    }

    #[test]
    fn create_load_and_trash() {
        let dir = std::env::temp_dir().join(format!("zuno-notes-test-{}", serial()));
        let n = create(&dir, "Meeting").unwrap();
        atomic_write(&n.path, b"Agenda\n1. Ship").unwrap();
        let all = load(&dir);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].preview, "Agenda");
        let taken = create(&dir, "Taken").unwrap();
        assert!(rename(&n.path, "Taken").is_err());
        let renamed = rename(&n.path, "../Plan?").unwrap();
        assert_eq!((renamed.parent(), renamed.file_name().unwrap().to_str()), (Some(dir.as_path()), Some("..Plan.txt")));
        trash(&dir, &renamed).unwrap();
        trash(&dir, &taken.path).unwrap();
        assert!(load(&dir).is_empty());
        let _ = fs::remove_dir_all(&dir);
    }
}
