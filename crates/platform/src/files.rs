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

/// Starts loading/building the ZunoLook multi-drive index in the background.
pub fn warm_index() {
    crate::zunolook::warm();
}

/// Instant search over the native ZunoLook multi-drive index.
pub fn walk_drives(query: &str, max: usize, seen: &[String], keep_going: &impl Fn() -> bool) -> Vec<Hit> {
    crate::zunolook::query(query, max, seen, keep_going)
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

/// Move a file or folder directly into the Windows Recycle Bin.
pub fn recycle(path: &str) -> bool {
    use windows::Win32::UI::Shell::{SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FO_DELETE, SHFILEOPSTRUCTW};
    use windows_core::PCWSTR;
    let clean = path.trim().trim_end_matches(['\\', '/']);
    if clean.is_empty() || clean.ends_with(':') {
        return false;
    }
    let mut wide: Vec<u16> = clean.encode_utf16().collect();
    wide.push(0);
    wide.push(0); // double-null terminated
    let mut op = SHFILEOPSTRUCTW {
        hwnd: Default::default(),
        wFunc: FO_DELETE,
        pFrom: PCWSTR(wide.as_ptr()),
        pTo: PCWSTR::null(),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT).0 as u16,
        fAnyOperationsAborted: false.into(),
        hNameMappings: std::ptr::null_mut(),
        lpszProgressTitle: PCWSTR::null(),
    };
    unsafe { SHFileOperationW(&mut op) == 0 && !op.fAnyOperationsAborted.as_bool() }
}

/// Play the embedded recycle sound when items are dropped into the Recycle Bin.
/// Alternates between the two custom sounds (drop & paper crush) using `SND_MEMORY | SND_ASYNC`.
pub fn play_recycle_sound() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use windows::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT};
    use windows_core::PCWSTR;
    static DROP_WAV: &[u8] = include_bytes!("../res/recycle_drop.wav");
    static CRUSH_WAV: &[u8] = include_bytes!("../res/recycle_crush.wav");
    static TOGGLE: AtomicBool = AtomicBool::new(false);
    let wav = if TOGGLE.fetch_xor(true, Ordering::Relaxed) { DROP_WAV } else { CRUSH_WAV };
    unsafe {
        let _ = PlaySoundW(PCWSTR(wav.as_ptr().cast()), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT);
    }
}

/// Apply a Recycle Bin icon theme from `sdushantha/recycle-bin-themes` (or `"default"`).
/// Updates `HKCU\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\CLSID\{645FF040-5081-101B-9F08-00AA002F954E}\DefaultIcon`
/// and notifies Explorer via `SHChangeNotify` without restarting `explorer.exe`.
pub fn set_recycle_theme(theme: &str) {
    let theme = theme.to_owned();
    std::thread::spawn(move || {
        use windows::Win32::System::Registry::{RegCreateKeyW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, REG_SZ};
        use windows::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
        use windows_core::{w, PCWSTR};

        let (def_ico, empty_ico, full_ico) = if theme == "default" {
            (r"%SystemRoot%\System32\imageres.dll,-55".to_string(), r"%SystemRoot%\System32\imageres.dll,-55".to_string(), r"%SystemRoot%\System32\imageres.dll,-54".to_string())
        } else {
            let Ok(home) = std::env::var("USERPROFILE") else { return };
            let dir = std::path::PathBuf::from(home).join("Pictures").join("RecycleBinThemes");
            let _ = std::fs::create_dir_all(&dir);
            let empty_path = dir.join(format!("{theme}-empty.ico"));
            let full_path = dir.join(format!("{theme}-full.ico"));
            for (suffix, path) in [("empty", &empty_path), ("full", &full_path)] {
                if !path.exists() {
                    let url = format!("https://raw.githubusercontent.com/sdushantha/recycle-bin-themes/main/themes/{theme}/{theme}-{suffix}.ico");
                    if let Ok(bytes) = crate::web::get(&url) {
                        let _ = std::fs::write(path, bytes);
                    }
                }
            }
            if !empty_path.exists() || !full_path.exists() {
                return;
            }
            let e = format!("{},0", empty_path.display());
            let f = format!("{},0", full_path.display());
            (e.clone(), e, f)
        };

        let mut key = HKEY::default();
        let sub = w!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\CLSID\{645FF040-5081-101B-9F08-00AA002F954E}\DefaultIcon");
        unsafe {
            if RegCreateKeyW(HKEY_CURRENT_USER, sub, &mut key).is_ok() {
                for (name, val) in [(None, def_ico.as_str()), (Some(w!("empty")), empty_ico.as_str()), (Some(w!("full")), full_ico.as_str())] {
                    let mut wide: Vec<u16> = val.encode_utf16().collect();
                    wide.push(0);
                    let bytes = std::slice::from_raw_parts(wide.as_ptr().cast::<u8>(), wide.len() * 2);
                    let _ = RegSetValueExW(key, name.unwrap_or(PCWSTR::null()), Some(0), REG_SZ, Some(bytes));
                }
                let _ = windows::Win32::System::Registry::RegCloseKey(key);
            }
            SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
        }
        let _ = std::process::Command::new("ie4uinit.exe").arg("-show").spawn();
    });
}
