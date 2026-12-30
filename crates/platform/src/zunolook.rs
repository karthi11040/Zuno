//! ZunoLook: fast, low-memory, zero-admin native Windows file search engine.
//!
//! Uses Win32 `FindFirstFileExW` (`FindExInfoBasic` + `FIND_FIRST_EX_LARGE_FETCH`)
//! across all fixed drives in parallel, packs entries into a compact flat arena
//! (no per-file heap strings), caches the index on disk for instant startup,
//! and ranks exact filename matches ahead of noisy/AppData paths.
use crate::files::Hit;
use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, OnceLock, RwLock};
use windows::core::PCWSTR;
use windows::Win32::Foundation::INVALID_HANDLE_VALUE;
use windows::Win32::Storage::FileSystem::{
    FindClose, FindExInfoBasic, FindExSearchNameMatch, FindFirstFileExW, FindNextFileW, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT, FIND_FIRST_EX_LARGE_FETCH, WIN32_FIND_DATAW,
};

const CACHE_MAGIC: &[u8; 8] = b"ZUNOLOOK";
const CACHE_VERSION: u32 = 1;
const MAX_DEPTH: u8 = 14;
const MAX_ENTRIES: usize = 650_000;
const STALE_SECS: i64 = 1800;
const ROOT_PARENT: u32 = u32::MAX;

const DIR_NOISY: u8 = 1;
const ENTRY_DIR: u8 = 1;
const ENTRY_NOISY: u8 = 2;

/// Directories always skipped (OS internals, VCS objects, dependency dumps, infinite/unsearchable trees).
const SKIP_ALWAYS: &[&str] =
    &["$recycle.bin", "system volume information", "winsxs", "node_modules", ".git", "target", "__pycache__", ".venv", "venv", "windowsapps", "recovery", "msocache", "perflogs", "config.msi"];

/// Directories skipped inside noisy roots (`AppData`, `ProgramData`, etc.) so user tools like
/// `AppData\Local\rustyfiles\current\directlook.exe` stay indexed without indexing 200k browser cache blobs.
const SKIP_NOISY_CHILDREN: &[&str] = &[
    "temp",
    "tmp",
    "cache",
    "caches",
    "code cache",
    "gpucache",
    "dawnwebgpucache",
    "dawngraphitecache",
    "shadercache",
    "d3dscache",
    "service worker",
    "indexeddb",
    "blob_storage",
    "crashdumps",
    "inetcache",
    "webcache",
    "npm-cache",
    "nuget",
    "pip",
    "user data",
    "packages",
    "logs",
    "wer",
    "squirreltemp",
];

/// Top-level dirs inside a drive or user profile that are indexed in Phase 2 at lower rank.
const NOISY_NAMES: &[&str] = &["appdata", "programdata", "$winreagent"];

/// ASCII lowercase lookup table for zero-allocation case-insensitive matching.
const LOW: [u8; 256] = {
    let mut t = [0u8; 256];
    let mut i = 0;
    while i < 256 {
        t[i] = if i >= b'A' as usize && i <= b'Z' as usize { (i + 32) as u8 } else { i as u8 };
        i += 1;
    }
    t
};

#[derive(Clone, Copy)]
struct Dir {
    parent: u32,
    name_off: u32,
    name_len: u16,
    depth: u8,
    flags: u8,
}

#[derive(Clone, Copy)]
struct Entry {
    dir: u32,
    name_off: u32,
    name_len: u16,
    flags: u8,
}

#[derive(Default)]
struct Snapshot {
    dirs: Vec<Dir>,
    entries: Vec<Entry>,
    names: Vec<u8>,
}

impl Snapshot {
    fn push_name(&mut self, s: &str) -> Option<(u32, u16)> {
        if s.len() > u16::MAX as usize || self.names.len() + s.len() > u32::MAX as usize {
            return None;
        }
        let off = self.names.len() as u32;
        self.names.extend_from_slice(s.as_bytes());
        Some((off, s.len() as u16))
    }

    fn slice(&self, off: u32, len: u16) -> &[u8] {
        let start = off as usize;
        &self.names[start..start + len as usize]
    }

    fn dir_path(&self, mut dir_idx: u32, out: &mut String) {
        let mut parts: [&[u8]; 24] = [&[]; 24];
        let mut n = 0usize;
        while dir_idx != ROOT_PARENT && n < parts.len() {
            let d = &self.dirs[dir_idx as usize];
            parts[n] = self.slice(d.name_off, d.name_len);
            n += 1;
            dir_idx = d.parent;
        }
        for i in (0..n).rev() {
            if !out.is_empty() && !out.ends_with('\\') {
                out.push('\\');
            }
            out.push_str(&String::from_utf8_lossy(parts[i]));
        }
    }

    fn entry_path(&self, e: &Entry) -> String {
        let mut out = String::with_capacity(96);
        self.dir_path(e.dir, &mut out);
        if !out.is_empty() && !out.ends_with('\\') {
            out.push('\\');
        }
        out.push_str(&String::from_utf8_lossy(self.slice(e.name_off, e.name_len)));
        out
    }

    fn dir_matches_all(&self, mut dir_idx: u32, words: &[Vec<u8>], name_bytes: &[u8]) -> bool {
        let mut full = String::with_capacity(128);
        let mut parts: [&[u8]; 24] = [&[]; 24];
        let mut n = 0usize;
        while dir_idx != ROOT_PARENT && n < parts.len() {
            let d = &self.dirs[dir_idx as usize];
            parts[n] = self.slice(d.name_off, d.name_len);
            n += 1;
            dir_idx = d.parent;
        }
        for i in (0..n).rev() {
            if !full.is_empty() {
                full.push('\\');
            }
            full.push_str(&String::from_utf8_lossy(parts[i]));
        }
        full.push('\\');
        full.push_str(&String::from_utf8_lossy(name_bytes));
        let bytes = full.as_bytes();
        words.iter().all(|w| contains_ci(bytes, w))
    }

    fn encode(&self, built_at: i64) -> Vec<u8> {
        let size = 8 + 4 + 8 + 4 + 4 + 4 + self.dirs.len() * 12 + self.entries.len() * 11 + self.names.len();
        let mut buf = Vec::with_capacity(size);
        buf.extend_from_slice(CACHE_MAGIC);
        buf.extend_from_slice(&CACHE_VERSION.to_le_bytes());
        buf.extend_from_slice(&built_at.to_le_bytes());
        buf.extend_from_slice(&(self.dirs.len() as u32).to_le_bytes());
        buf.extend_from_slice(&(self.entries.len() as u32).to_le_bytes());
        buf.extend_from_slice(&(self.names.len() as u32).to_le_bytes());
        for d in &self.dirs {
            buf.extend_from_slice(&d.parent.to_le_bytes());
            buf.extend_from_slice(&d.name_off.to_le_bytes());
            buf.extend_from_slice(&d.name_len.to_le_bytes());
            buf.push(d.depth);
            buf.push(d.flags);
        }
        for e in &self.entries {
            buf.extend_from_slice(&e.dir.to_le_bytes());
            buf.extend_from_slice(&e.name_off.to_le_bytes());
            buf.extend_from_slice(&e.name_len.to_le_bytes());
            buf.push(e.flags);
        }
        buf.extend_from_slice(&self.names);
        buf
    }

    fn decode(data: &[u8]) -> Option<(Self, i64)> {
        if data.len() < 32 || &data[..8] != CACHE_MAGIC {
            return None;
        }
        let version = u32::from_le_bytes(data[8..12].try_into().ok()?);
        if version != CACHE_VERSION {
            return None;
        }
        let built_at = i64::from_le_bytes(data[12..20].try_into().ok()?);
        let dir_count = u32::from_le_bytes(data[20..24].try_into().ok()?) as usize;
        let entry_count = u32::from_le_bytes(data[24..28].try_into().ok()?) as usize;
        let names_len = u32::from_le_bytes(data[28..32].try_into().ok()?) as usize;
        let expected = 32usize.checked_add(dir_count.checked_mul(12)?)?.checked_add(entry_count.checked_mul(11)?)?.checked_add(names_len)?;
        if data.len() != expected {
            return None;
        }
        let mut pos = 32;
        let mut dirs = Vec::with_capacity(dir_count);
        for _ in 0..dir_count {
            let parent = u32::from_le_bytes(data[pos..pos + 4].try_into().ok()?);
            let name_off = u32::from_le_bytes(data[pos + 4..pos + 8].try_into().ok()?);
            let name_len = u16::from_le_bytes(data[pos + 8..pos + 10].try_into().ok()?);
            let depth = data[pos + 10];
            let flags = data[pos + 11];
            pos += 12;
            if (parent != ROOT_PARENT && parent as usize >= dir_count) || (name_off as usize).checked_add(name_len as usize)? > names_len {
                return None;
            }
            dirs.push(Dir { parent, name_off, name_len, depth, flags });
        }
        let mut entries = Vec::with_capacity(entry_count);
        for _ in 0..entry_count {
            let dir = u32::from_le_bytes(data[pos..pos + 4].try_into().ok()?);
            let name_off = u32::from_le_bytes(data[pos + 4..pos + 8].try_into().ok()?);
            let name_len = u16::from_le_bytes(data[pos + 8..pos + 10].try_into().ok()?);
            let flags = data[pos + 10];
            pos += 11;
            if dir as usize >= dir_count || (name_off as usize).checked_add(name_len as usize)? > names_len {
                return None;
            }
            entries.push(Entry { dir, name_off, name_len, flags });
        }
        let names = data[pos..pos + names_len].to_vec();
        Some((Self { dirs, entries, names }, built_at))
    }

    fn merge(&mut self, other: Snapshot) {
        let dir_base = self.dirs.len() as u32;
        let name_base = self.names.len() as u32;
        if (self.names.len() + other.names.len()) > u32::MAX as usize {
            return;
        }
        self.names.extend_from_slice(&other.names);
        self.dirs.extend(other.dirs.into_iter().map(|mut d| {
            if d.parent != ROOT_PARENT {
                d.parent += dir_base;
            }
            d.name_off += name_base;
            d
        }));
        self.entries.extend(other.entries.into_iter().map(|mut e| {
            e.dir += dir_base;
            e.name_off += name_base;
            e
        }));
    }
}

fn cache_path() -> PathBuf {
    crate::util::data_dir().join("zunolook.bin")
}

fn store() -> &'static RwLock<Option<Arc<Snapshot>>> {
    static STORE: OnceLock<RwLock<Option<Arc<Snapshot>>>> = OnceLock::new();
    STORE.get_or_init(|| RwLock::new(None))
}

static SCANNING: AtomicBool = AtomicBool::new(false);
static LAST_BUILT: AtomicI64 = AtomicI64::new(0);
static LOADED_CACHE: AtomicBool = AtomicBool::new(false);

fn publish(snap: Snapshot, built_at: i64) {
    if let Ok(mut w) = store().write() {
        *w = Some(Arc::new(snap));
    }
    LAST_BUILT.store(built_at, Ordering::Relaxed);
}

fn load_cache_once() {
    if LOADED_CACHE.swap(true, Ordering::SeqCst) {
        return;
    }
    let path = cache_path();
    let Ok(bytes) = std::fs::read(path) else { return };
    if let Some((snap, built_at)) = Snapshot::decode(&bytes) {
        publish(snap, built_at);
    }
}

fn save_cache(snap: &Snapshot, built_at: i64) {
    let encoded = snap.encode(built_at);
    let _ = zuno_core::store::write_atomic(&cache_path(), &encoded);
}

/// Start loading cached index immediately and trigger a background rescan if missing or stale.
pub fn warm() {
    crate::util::thread("zunolook-warm", || {
        load_cache_once();
        let age = crate::util::now().saturating_sub(LAST_BUILT.load(Ordering::Relaxed));
        if LAST_BUILT.load(Ordering::Relaxed) == 0 || age >= STALE_SECS {
            rescan_now();
        }
    });
}

/// Refresh in the background if the index has not been built or is older than `STALE_SECS`.
pub fn ensure_fresh() {
    let built = LAST_BUILT.load(Ordering::Relaxed);
    if built != 0 && crate::util::now().saturating_sub(built) < STALE_SECS {
        return;
    }
    if SCANNING.load(Ordering::Relaxed) {
        return;
    }
    crate::util::thread("zunolook-refresh", || {
        load_cache_once();
        rescan_now();
    });
}

fn rescan_now() {
    if SCANNING.swap(true, Ordering::SeqCst) {
        return;
    }
    let _guard = ResetFlag(&SCANNING);
    let disks = crate::stats::fixed();
    let per_disk_limit = (MAX_ENTRIES / disks.len().max(1)).max(80_000);

    // Phase 1: normal user/app/data folders on every drive for instant high-priority results.
    let phase1_handles: Vec<_> = disks.iter().copied().map(|disk| std::thread::spawn(move || scan_drive(disk, per_disk_limit))).collect();

    let mut combined = Snapshot::default();
    let mut noisy_roots: Vec<(String, u8)> = Vec::new();
    for h in phase1_handles {
        if let Ok((part, noisy)) = h.join() {
            combined.merge(part);
            noisy_roots.extend(noisy);
        }
    }

    let now = crate::util::now();
    if store().read().ok().is_some_and(|g| g.is_none()) {
        // Publish Phase 1 immediately so the user doesn't wait for AppData/ProgramData on first launch.
        let mut quick = Snapshot { dirs: combined.dirs.clone(), entries: combined.entries.clone(), names: combined.names.clone() };
        if quick.entries.len() > MAX_ENTRIES {
            quick.entries.truncate(MAX_ENTRIES);
        }
        publish(quick, now);
    }

    // Phase 2: noisy roots (AppData, ProgramData) while skipping temp/browser caches.
    if combined.entries.len() < MAX_ENTRIES && !noisy_roots.is_empty() {
        let rem = MAX_ENTRIES - combined.entries.len();
        let per_noisy = (rem / noisy_roots.len().max(1)).max(40_000);
        let handles: Vec<_> = noisy_roots.into_iter().map(|(root, depth)| std::thread::spawn(move || scan_noisy_root(root, depth, per_noisy))).collect();
        for h in handles {
            if let Ok(part) = h.join() {
                if combined.entries.len() < MAX_ENTRIES {
                    combined.merge(part);
                }
            }
        }
    }

    let built_at = crate::util::now();
    if !combined.entries.is_empty() {
        save_cache(&combined, built_at);
        publish(combined, built_at);
    }
}

struct ResetFlag<'a>(&'a AtomicBool);
impl Drop for ResetFlag<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// Fast Win32 directory enumerator using `FindExInfoBasic` + `FIND_FIRST_EX_LARGE_FETCH`.
fn list_dir(path: &str, out: &mut Vec<(String, bool)>) {
    out.clear();
    let mut wide: Vec<u16> = path.encode_utf16().collect();
    if !path.ends_with('\\') {
        wide.push(b'\\' as u16);
    }
    wide.push(b'*' as u16);
    wide.push(0);

    let mut data = WIN32_FIND_DATAW::default();
    unsafe {
        let Ok(handle) = FindFirstFileExW(PCWSTR(wide.as_ptr()), FindExInfoBasic, (&mut data as *mut WIN32_FIND_DATAW).cast(), FindExSearchNameMatch, None, FIND_FIRST_EX_LARGE_FETCH) else {
            return;
        };
        if handle == INVALID_HANDLE_VALUE {
            return;
        }
        loop {
            let len = data.cFileName.iter().position(|&c| c == 0).unwrap_or(data.cFileName.len());
            if len > 0 {
                let first = data.cFileName[0];
                let dot = first == b'.' as u16 && (len == 1 || (len == 2 && data.cFileName[1] == b'.' as u16));
                if !dot {
                    let attrs = data.dwFileAttributes;
                    let is_reparse = attrs & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0;
                    let is_dir = attrs & FILE_ATTRIBUTE_DIRECTORY.0 != 0;
                    // Never follow directory junctions/symlinks (prevents infinite loops & duplicate paths).
                    if !(is_dir && is_reparse) {
                        out.push((String::from_utf16_lossy(&data.cFileName[..len]), is_dir));
                    }
                }
            }
            if FindNextFileW(handle, &mut data).is_err() {
                break;
            }
        }
        let _ = FindClose(handle);
    }
}

fn should_skip_dir(low: &str, depth: u8, noisy: bool, is_root: bool) -> bool {
    if SKIP_ALWAYS.contains(&low) {
        return true;
    }
    if is_root && depth == 0 && low == "windows" {
        return true;
    }
    if noisy && SKIP_NOISY_CHILDREN.contains(&low) {
        return true;
    }
    false
}

fn scan_drive(disk: char, limit: usize) -> (Snapshot, Vec<(String, u8)>) {
    let mut snap = Snapshot::default();
    let mut noisy_roots = Vec::new();
    let root = format!("{disk}:");
    let Some((off, len)) = snap.push_name(&root) else { return (snap, noisy_roots) };
    snap.dirs.push(Dir { parent: ROOT_PARENT, name_off: off, name_len: len, depth: 0, flags: 0 });

    let mut queue = VecDeque::new();
    queue.push_back((0u32, format!("{disk}:\\"), 0u8));
    let mut buf = Vec::with_capacity(64);
    let is_sys_drive = disk.eq_ignore_ascii_case(&'C');

    while let Some((dir_idx, path, depth)) = queue.pop_front() {
        if snap.entries.len() >= limit {
            break;
        }
        list_dir(&path, &mut buf);
        for (name, is_dir) in &buf {
            if snap.entries.len() >= limit {
                break;
            }
            let low = name.to_ascii_lowercase();
            if *is_dir {
                if should_skip_dir(&low, depth, false, is_sys_drive) {
                    continue;
                }
                if NOISY_NAMES.contains(&low.as_str()) {
                    let full = if path.ends_with('\\') { format!("{path}{name}") } else { format!("{path}\\{name}") };
                    noisy_roots.push((full, depth + 1));
                    continue;
                }
            }
            let Some((no, nl)) = snap.push_name(name) else { continue };
            let flags = if *is_dir { ENTRY_DIR } else { 0 };
            snap.entries.push(Entry { dir: dir_idx, name_off: no, name_len: nl, flags });
            if *is_dir && depth < MAX_DEPTH {
                let child_idx = snap.dirs.len() as u32;
                snap.dirs.push(Dir { parent: dir_idx, name_off: no, name_len: nl, depth: depth + 1, flags: 0 });
                let child_path = if path.ends_with('\\') { format!("{path}{name}") } else { format!("{path}\\{name}") };
                queue.push_back((child_idx, child_path, depth + 1));
            }
        }
    }
    (snap, noisy_roots)
}

fn scan_noisy_root(root_path: String, start_depth: u8, limit: usize) -> Snapshot {
    let mut snap = Snapshot::default();
    let trimmed = root_path.trim_end_matches('\\');
    let Some((off, len)) = snap.push_name(trimmed) else { return snap };
    snap.dirs.push(Dir { parent: ROOT_PARENT, name_off: off, name_len: len, depth: start_depth, flags: DIR_NOISY });

    let mut queue = VecDeque::new();
    queue.push_back((0u32, trimmed.to_string(), start_depth));
    let mut buf = Vec::with_capacity(64);

    while let Some((dir_idx, path, depth)) = queue.pop_front() {
        if snap.entries.len() >= limit {
            break;
        }
        list_dir(&path, &mut buf);
        for (name, is_dir) in &buf {
            if snap.entries.len() >= limit {
                break;
            }
            if *is_dir {
                let low = name.to_ascii_lowercase();
                if should_skip_dir(&low, depth, true, false) {
                    continue;
                }
            }
            let Some((no, nl)) = snap.push_name(name) else { continue };
            let flags = ENTRY_NOISY | if *is_dir { ENTRY_DIR } else { 0 };
            snap.entries.push(Entry { dir: dir_idx, name_off: no, name_len: nl, flags });
            if *is_dir && depth < MAX_DEPTH {
                let child_idx = snap.dirs.len() as u32;
                snap.dirs.push(Dir { parent: dir_idx, name_off: no, name_len: nl, depth: depth + 1, flags: DIR_NOISY });
                queue.push_back((child_idx, format!("{path}\\{name}"), depth + 1));
            }
        }
    }
    snap
}

/// Fast ASCII case-insensitive substring check using the `LOW` lookup table.
#[inline]
fn contains_ci(hay: &[u8], needle_low: &[u8]) -> bool {
    let n = needle_low.len();
    if n == 0 {
        return true;
    }
    if n > hay.len() {
        return false;
    }
    let first = needle_low[0];
    let end = hay.len() - n;
    let mut i = 0;
    while i <= end {
        if LOW[hay[i] as usize] == first {
            let mut matched = true;
            let mut j = 1;
            while j < n {
                if LOW[hay[i + j] as usize] != needle_low[j] {
                    matched = false;
                    break;
                }
                j += 1;
            }
            if matched {
                return true;
            }
        }
        i += 1;
    }
    false
}

#[inline]
fn eq_ci(a: &[u8], b_low: &[u8]) -> bool {
    a.len() == b_low.len() && a.iter().zip(b_low).all(|(&x, &y)| LOW[x as usize] == y)
}

#[inline]
fn starts_with_ci(a: &[u8], b_low: &[u8]) -> bool {
    a.len() >= b_low.len() && a[..b_low.len()].iter().zip(b_low).all(|(&x, &y)| LOW[x as usize] == y)
}

/// Score a filename match for ZunoLook ranking (higher = better).
fn score_entry(name: &[u8], full_q_low: &[u8], words: &[Vec<u8>], depth: u8, flags: u8) -> i32 {
    let is_dir = flags & ENTRY_DIR != 0;
    let noisy = flags & ENTRY_NOISY != 0;
    let stem = name.iter().rposition(|&b| b == b'.').filter(|&i| i > 0).map_or(name, |i| &name[..i]);
    let mut s = if eq_ci(name, full_q_low) {
        1000
    } else if !is_dir && eq_ci(stem, full_q_low) {
        800
    } else if starts_with_ci(name, full_q_low) {
        600
    } else if words.iter().all(|w| contains_ci(name, w)) {
        400
    } else {
        180
    };
    if !is_dir {
        s += 10;
    }
    if noisy {
        s -= 120;
    }
    s -= (depth.min(12) as i32) * 3;
    s -= (name.len().min(80) as i32) / 4;
    s
}

/// Instant search across the in-memory ZunoLook index (returns top `max` ranked hits).
pub fn query(q: &str, max: usize, seen: &[String], keep_going: &impl Fn() -> bool) -> Vec<Hit> {
    if max == 0 {
        return vec![];
    }
    let trimmed = q.trim();
    if trimmed.is_empty() {
        return vec![];
    }
    let is_ascii = trimmed.is_ascii();
    let full_q_low: Vec<u8> = trimmed.bytes().map(|b| LOW[b as usize]).collect();
    let check_path = trimmed.contains('\\') || trimmed.contains('/');
    let words: Vec<Vec<u8>> = trimmed
        .split_whitespace()
        .map(|w| {
            let clean = w.replace(['"', '*', '(', ')'], "");
            let clean = if check_path { clean.replace('/', "\\") } else { clean };
            clean.bytes().map(|b| LOW[b as usize]).collect::<Vec<u8>>()
        })
        .filter(|w| !w.is_empty())
        .collect();
    if words.is_empty() {
        return vec![];
    }
    let words_utf8: Vec<String> = if !is_ascii { trimmed.split_whitespace().map(|w| w.replace(['"', '*', '(', ')'], "").to_lowercase()).filter(|w| !w.is_empty()).collect() } else { vec![] };

    ensure_fresh();
    let Some(snap) = store().read().ok().and_then(|g| g.clone()) else {
        return vec![];
    };

    let mut top: Vec<(i32, u32)> = Vec::with_capacity(max + 1);
    let mut min_score = i32::MIN;

    for (idx, e) in snap.entries.iter().enumerate() {
        if idx & 4095 == 0 && !keep_going() {
            break;
        }
        let name = snap.slice(e.name_off, e.name_len);
        let matched = if is_ascii {
            if check_path {
                snap.dir_matches_all(e.dir, &words, name)
            } else {
                words.iter().all(|w| contains_ci(name, w))
            }
        } else {
            let nl = String::from_utf8_lossy(name).to_lowercase();
            words_utf8.iter().all(|w| nl.contains(w.as_str()))
        };
        if !matched {
            continue;
        }
        let depth = snap.dirs[e.dir as usize].depth;
        let sc = score_entry(name, &full_q_low, &words, depth, e.flags);
        if top.len() == max && sc <= min_score {
            continue;
        }
        // Keep only top `max` ranked hits without allocating paths for rejected items.
        let pos = top.iter().position(|&(s, _)| sc > s).unwrap_or(top.len());
        if pos < max {
            top.insert(pos, (sc, idx as u32));
            if top.len() > max {
                top.pop();
            }
            if top.len() == max {
                min_score = top[max - 1].0;
            }
        }
    }

    let mut dedup: HashSet<String> = seen.iter().map(|s| s.to_ascii_lowercase()).collect();
    let mut out = Vec::with_capacity(top.len());
    for (_, idx) in top {
        let e = &snap.entries[idx as usize];
        let path = snap.entry_path(e);
        if !dedup.insert(path.to_ascii_lowercase()) {
            continue;
        }
        let name = String::from_utf8_lossy(snap.slice(e.name_off, e.name_len)).into_owned();
        out.push(Hit { name, path, folder: e.flags & ENTRY_DIR != 0 });
    }
    out
}

/// Rank a file hit for Zuno's Start menu relative to commands, settings, apps, and web fallback.
pub fn rank_hit(query: &str, name: &str, path: &str, folder: bool) -> i32 {
    let q = query.trim().to_ascii_lowercase();
    let n = name.to_ascii_lowercase();
    let p = path.to_ascii_lowercase();
    let stem = Path::new(&n).file_stem().and_then(|s| s.to_str()).unwrap_or(&n);
    let noisy = p.contains(r"\appdata\") || p.contains(r"\programdata\");
    let words: Vec<&str> = q.split_whitespace().collect();
    let mut s = if n == q {
        520
    } else if !folder && stem == q {
        340
    } else if n.starts_with(&q) {
        220
    } else if !words.is_empty() && words.iter().all(|w| n.contains(w)) {
        140
    } else {
        80
    };
    if !folder {
        s += 5;
    }
    if noisy {
        s -= 40;
    }
    s -= (path.len().min(180) / 18) as i32;
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_decode_roundtrip() {
        let mut s = Snapshot::default();
        let (o0, l0) = s.push_name("C:").unwrap();
        s.dirs.push(Dir { parent: ROOT_PARENT, name_off: o0, name_len: l0, depth: 0, flags: 0 });
        let (o1, l1) = s.push_name("directlook.exe").unwrap();
        s.entries.push(Entry { dir: 0, name_off: o1, name_len: l1, flags: 0 });
        let bytes = s.encode(12345);
        let (d, ts) = Snapshot::decode(&bytes).unwrap();
        assert_eq!(ts, 12345);
        assert_eq!(d.entry_path(&d.entries[0]), r"C:\directlook.exe");
    }

    #[test]
    fn exact_match_ranks_above_substring_and_noisy_penalized() {
        assert!(rank_hit("directlook.exe", "directlook.exe", r"C:\Users\Karth\AppData\Local\rustyfiles\current\directlook.exe", false) > 40);
        assert!(rank_hit("notes.txt", "notes.txt", r"C:\Users\Karth\Desktop\notes.txt", false) > rank_hit("notes.txt", "notes.txt", r"C:\Users\Karth\AppData\Local\x\notes.txt", false));
        assert!(rank_hit("notes", "notes.txt", r"C:\notes.txt", false) > rank_hit("notes", "my_notes_backup.txt", r"C:\my_notes_backup.txt", false));
    }

    #[test]
    fn ci_helpers_match_ascii_case_insensitively() {
        assert!(contains_ci(b"DirectLook.EXE", b"directlook"));
        assert!(eq_ci(b"DirectLook.EXE", b"directlook.exe"));
        assert!(starts_with_ci(b"DirectLook.EXE", b"direct"));
        assert!(!contains_ci(b"readme.md", b"directlook"));
    }

    #[test]
    fn scans_temp_tree_and_ranks_exact_and_path_queries() {
        let dir = std::env::temp_dir().join(format!("zunolook_test_{}", std::process::id()));
        let sub = dir.join("rustyfiles").join("current");
        let cache = dir.join("cache");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::create_dir_all(&cache).unwrap();
        std::fs::write(sub.join("directlook.exe"), b"stub").unwrap();
        std::fs::write(sub.join("other_directlook_notes.txt"), b"x").unwrap();
        std::fs::write(cache.join("directlook.exe"), b"skip").unwrap();

        let snap = scan_noisy_root(dir.to_string_lossy().into_owned(), 2, 100);
        assert!(snap.entries.iter().any(|e| snap.slice(e.name_off, e.name_len) == b"directlook.exe"));
        assert!(!snap.entries.iter().any(|e| snap.entry_path(e).to_ascii_lowercase().contains(r"\cache\")));

        let bytes = snap.encode(crate::util::now());
        let (decoded, _) = Snapshot::decode(&bytes).unwrap();
        assert_eq!(decoded.entries.len(), snap.entries.len());
        let path_words = vec![b"rustyfiles".to_vec(), b"current\\directlook".to_vec()];
        assert!(decoded.entries.iter().any(|e| decoded.dir_matches_all(e.dir, &path_words, decoded.slice(e.name_off, e.name_len))));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "scans live C:\\ drive; run manually with --ignored"]
    fn live_scan_finds_directlook_fast() {
        let t0 = std::time::Instant::now();
        let (mut snap, noisy) = scan_drive('C', 300_000);
        for (root, depth) in noisy {
            let part = scan_noisy_root(root, depth, 150_000);
            snap.merge(part);
        }
        let scan_ms = t0.elapsed().as_millis();
        let count = snap.entries.len();
        let bytes = snap.names.len() + snap.dirs.len() * 12 + snap.entries.len() * 11;
        publish(snap, crate::util::now());
        let q0 = std::time::Instant::now();
        let hits = query("directlook.exe", 8, &[], &|| true);
        let q_ms = q0.elapsed().as_secs_f64() * 1000.0;
        eprintln!("ZunoLook C: scan={scan_ms}ms entries={count} ram={:.1}MB query={q_ms:.2}ms hits={hits:?}", bytes as f64 / 1_048_576.0);
        assert!(hits.iter().any(|h| h.name.eq_ignore_ascii_case("directlook.exe")), "directlook.exe missing from live ZunoLook scan");
    }
}
