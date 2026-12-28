//! Finding files through the index Windows already keeps. Nothing is indexed here.
use windows::core::*;
use windows::Storage::Search::*;
use windows::Storage::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub name: String,
    pub path: String,
    pub folder: bool,
}

/// Files and folders under the user's profile whose name contains every word of `query`.
pub fn search(query: &str, max: usize) -> Result<Vec<Hit>> {
    let Some((home, names)) = home().zip(names(query)) else { return Ok(vec![]) };
    find(&home, &names, max)
}
/// The same everywhere else, for those who let Windows index more than their own folders. A disk it does not index has
/// nothing to say, and says so at once.
pub fn elsewhere(query: &str, max: usize) -> Vec<Hit> {
    let Some((home, names)) = home().zip(names(query)) else { return vec![] };
    let filter = format!("{names} AND NOT System.ItemPathDisplay:~<\"{home}\\\"");
    let mut out = vec![];
    for disk in crate::stats::fixed() {
        if out.len() < max {
            out.extend(find(&format!("{disk}:\\"), &filter, max - out.len()).unwrap_or_default());
        }
    }
    out
}

/// What programs keep for themselves, and shortcuts to apps, which are found as apps.
const OF_NO_USE: [&str; 2] = [r"\AppData\", r"\Start Menu\"];
/// Folders skipped during direct multi-drive fallback scans so results arrive fast.
const SKIP_DIRS: [&str; 9] = ["$recycle.bin", "system volume information", "windows", "winsxs", "appdata", "node_modules", ".git", "target", "windowsapps"];

/// In-memory index of files and folders across all fixed drives for sub-millisecond search.
static INDEX: std::sync::OnceLock<std::sync::Mutex<Vec<(String, String, bool)>>> = std::sync::OnceLock::new();
static INDEXING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn index() -> &'static std::sync::Mutex<Vec<(String, String, bool)>> {
    INDEX.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}

/// Starts building the multi-drive filename index once in the background.
pub fn warm_index() {
    if INDEXING.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    crate::util::thread("file-index", || {
        let disks = crate::stats::fixed();
        let handles: Vec<_> = disks
            .into_iter()
            .map(|disk| {
                std::thread::spawn(move || {
                    let mut local = Vec::with_capacity(4096);
                    let mut queue = std::collections::VecDeque::new();
                    queue.push_back((std::path::PathBuf::from(format!("{disk}:\\")), 0u8));
                    const MAX_DEPTH: u8 = 7;
                    const MAX_DIRS: usize = 8000;
                    let mut visited = 0usize;
                    while let Some((dir, depth)) = queue.pop_front() {
                        if visited >= MAX_DIRS {
                            break;
                        }
                        visited += 1;
                        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
                        for entry in rd.flatten() {
                            let name = entry.file_name().to_string_lossy().into_owned();
                            let low_name = name.to_ascii_lowercase();
                            let path = entry.path();
                            let is_dir = entry.file_type().is_ok_and(|t| t.is_dir());
                            if is_dir && SKIP_DIRS.contains(&low_name.as_str()) {
                                continue;
                            }
                            let p = path.to_string_lossy().into_owned();
                            if !OF_NO_USE.iter().any(|bad| p.contains(bad)) {
                                local.push((low_name, p, is_dir));
                            }
                            if is_dir && depth < MAX_DEPTH {
                                queue.push_back((path, depth + 1));
                            }
                        }
                    }
                    local
                })
            })
            .collect();
        let mut all = Vec::new();
        for h in handles {
            if let Ok(mut part) = h.join() {
                all.append(&mut part);
            }
        }
        if let Ok(mut guard) = index().lock() {
            *guard = all;
        }
    });
}

/// Fast instant search over the in-memory multi-drive index (<2 ms once warmed).
pub fn walk_drives(query: &str, max: usize, seen: &[String], keep_going: &impl Fn() -> bool) -> Vec<Hit> {
    warm_index();
    let words: Vec<String> = query.split_whitespace().map(|w| w.replace(['"', '*', '(', ')', ':'], "").to_ascii_lowercase()).filter(|w| !w.is_empty()).collect();
    if words.is_empty() || max == 0 {
        return vec![];
    }
    let Ok(guard) = index().lock() else { return vec![] };
    let mut out = vec![];
    for (low_name, p, is_dir) in guard.iter() {
        if out.len() >= max || !keep_going() {
            break;
        }
        if words.iter().all(|w| low_name.contains(w.as_str())) && !seen.iter().any(|s| s.eq_ignore_ascii_case(p)) && !out.iter().any(|h: &Hit| h.path.eq_ignore_ascii_case(p)) {
            let name = std::path::Path::new(p).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| low_name.clone());
            out.push(Hit { name, path: p.clone(), folder: *is_dir });
        }
    }
    out
}

fn home() -> Option<String> {
    std::env::var("USERPROFILE").ok().filter(|h| !h.is_empty())
}
/// The question to the index: every word somewhere in the name.
fn names(query: &str) -> Option<String> {
    let words: Vec<String> = query.split_whitespace().map(|w| w.replace(['"', '*', '(', ')', ':'], "")).filter(|w| !w.is_empty()).collect();
    (!words.is_empty()).then(|| words.iter().map(|w| format!("System.FileName:~=\"{w}\"")).collect::<Vec<_>>().join(" AND "))
}
fn find(dir: &str, filter: &str, max: usize) -> Result<Vec<Hit>> {
    let o = QueryOptions::new()?;
    o.SetFolderDepth(FolderDepth::Deep)?;
    o.SetIndexerOption(IndexerOption::OnlyUseIndexer)?;
    o.SetUserSearchFilter(&HSTRING::from(filter))?;
    let sort = o.SortOrder()?;
    sort.Clear()?;
    sort.Append(&SortEntry { PropertyName: h!("System.DateModified").clone(), AscendingOrder: false })?;
    let dir = StorageFolder::GetFolderFromPathAsync(&HSTRING::from(dir))?.join()?;
    let items = dir.CreateItemQueryWithOptions(&o)?.GetItemsAsync(0, max as u32)?.join()?;
    Ok(items
        .into_iter()
        .filter_map(|i| Some(Hit { name: i.Name().ok()?.to_string(), path: i.Path().ok()?.to_string(), folder: i.IsOfType(StorageItemTypes::Folder).unwrap_or(false) }))
        .filter(|h| !h.path.is_empty() && !OF_NO_USE.iter().any(|p| h.path.contains(p)))
        .collect())
}
