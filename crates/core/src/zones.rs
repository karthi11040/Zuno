//! Named desktop icon zones inspired by RustyGroups, with smooth edge-snapping,
//! crisp high-DPI icon sizing, per-zone accent colours, and instant search.
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::Path;

/// Custom icon chosen for a zone header: either a built-in glyph name or an uploaded image path.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ZoneIcon {
    Glyph(String),
    Image(String),
}

/// Optional extra tab inside a desktop zone (e.g. `My Folders | Other`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ZoneTab {
    pub name: String,
    pub icon: Option<ZoneIcon>,
    pub folder: Option<String>,
    pub items: Vec<String>,
}

impl Default for ZoneTab {
    fn default() -> Self {
        Self { name: "Group".into(), icon: None, folder: None, items: vec![] }
    }
}

/// What a tile on the desktop shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Files, folders and programs.
    #[default]
    Group,
    Photo,
    Clock,
    Calendar,
    Weather,
    Music,
    Battery,
    System,
    Todo,
    RecycleBin,
}

impl Kind {
    pub const WIDGETS: [Kind; 9] = [Kind::Photo, Kind::Clock, Kind::Calendar, Kind::Weather, Kind::Music, Kind::Battery, Kind::System, Kind::Todo, Kind::RecycleBin];
    fn size(self) -> (f32, f32) {
        match self {
            Kind::Clock | Kind::Battery => (200.0, 160.0),
            Kind::RecycleBin => (190.0, 170.0),
            Kind::Calendar => (260.0, 240.0),
            Kind::Todo => (260.0, 220.0),
            Kind::Music => (300.0, 160.0),
            Kind::Photo => (240.0, 240.0),
            _ => (240.0, 160.0),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Zone {
    pub id: u32,
    pub kind: Kind,
    /// A photo widget changes its picture every five minutes, or keeps the one.
    pub rotate: bool,
    pub name: String,
    pub icon: Option<ZoneIcon>,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub opacity: f32,
    pub style: u8,
    pub rolled_up: bool,
    pub auto_hide: bool,
    pub show_count: bool,
    /// Always keep anchored to the desktop layer so zones never cover app windows or tabs.
    pub desktop_only: bool,
    pub folder: Option<String>,
    pub accent: Option<String>,
    pub items: Vec<String>,
    pub tabs: Vec<ZoneTab>,
    pub active_tab: usize,
}

impl Default for Zone {
    fn default() -> Self {
        Self {
            id: 1,
            kind: Kind::Group,
            rotate: true,
            name: "Desktop".into(),
            icon: None,
            x: 40.0,
            y: 40.0,
            w: 320.0,
            h: 260.0,
            opacity: 0.85,
            style: 0,
            rolled_up: false,
            auto_hide: false,
            show_count: true,
            desktop_only: true,
            folder: None,
            accent: None,
            items: vec![],
            tabs: vec![],
            active_tab: 0,
        }
    }
}

/// No group is smaller than this.
pub const LEAST: (f32, f32) = (180.0, 140.0);
/// A widget lays itself out anew, and so may be much smaller.
pub const LEAST_WIDGET: (f32, f32) = (120.0, 90.0);

impl Zone {
    pub fn least(&self) -> (f32, f32) {
        if self.kind == Kind::Group {
            LEAST
        } else {
            LEAST_WIDGET
        }
    }
    /// Which of a photo widget's `n` pictures is up at `now`, in seconds.
    pub fn picture(&self, n: usize, now: i64) -> usize {
        let turns = if self.rotate { now.div_euclid(300).max(0) as usize } else { 0 };
        (self.active_tab + turns) % n.max(1)
    }
    /// What the open tab holds. The first tab is the group itself.
    pub fn shown(&self) -> &[String] {
        self.active_tab.checked_sub(1).and_then(|i| self.tabs.get(i)).map_or(&self.items, |t| &t.items)
    }
    fn shown_mut(&mut self) -> &mut Vec<String> {
        match self.active_tab.checked_sub(1).and_then(|i| self.tabs.get_mut(i)) {
            Some(t) => &mut t.items,
            None => &mut self.items,
        }
    }
    /// Add to the open tab what is not in it yet. The files stay where they are.
    pub fn put(&mut self, paths: &[String]) {
        let v = self.shown_mut();
        for p in paths {
            if !v.iter().any(|o| o.eq_ignore_ascii_case(p)) {
                v.push(p.clone());
            }
        }
    }
    pub fn take(&mut self, path: &str) {
        self.shown_mut().retain(|p| p != path);
    }
    /// Removes a picture from either `icon` or `items` reliably (case-insensitive on Windows paths).
    pub fn remove_picture(&mut self, path: &str) -> bool {
        let before = self.items.len() + self.icon.is_some() as usize;
        if matches!(&self.icon, Some(ZoneIcon::Image(p)) if p.eq_ignore_ascii_case(path)) {
            self.icon = None;
        }
        self.items.retain(|p| !p.eq_ignore_ascii_case(path));
        let count = self.items.len() + matches!(&self.icon, Some(ZoneIcon::Image(_))) as usize;
        if count == 0 {
            self.active_tab = 0;
        } else {
            self.active_tab %= count;
        }
        self.items.len() + self.icon.is_some() as usize != before
    }
    /// Move `path` to where `onto` is; those between make room.
    pub fn arrange(&mut self, path: &str, onto: &str) {
        let items = self.shown_mut();
        let (Some(from), Some(to)) = (items.iter().position(|p| p == path), items.iter().position(|p| p == onto)) else { return };
        let moved = items.remove(from);
        items.insert(to, moved);
    }
    pub fn sort_items(&mut self) {
        self.items.sort_by_key(|a| a.to_ascii_lowercase());
    }

    pub fn matches(&self, query: &str) -> bool {
        let q = query.trim().to_ascii_lowercase();
        q.is_empty() || self.name.to_ascii_lowercase().contains(&q) || self.items.iter().any(|i| i.to_ascii_lowercase().contains(&q))
    }
}

/// Magnetic edge/zone snapping so moving zones feels crisp and predictable.
pub fn snap(pos: f32, size: f32, edges: &[f32], threshold: f32) -> f32 {
    for &e in edges {
        if (pos - e).abs() <= threshold {
            return e;
        }
        if (pos + size - e).abs() <= threshold {
            return e - size;
        }
    }
    pos
}

/// Recommended physical pixel size for crisp, un-pixelated shortcut icons at any DPI scale.
pub fn icon_size(scale: f32) -> u32 {
    ((48.0 * scale.max(1.0)).round() as u32).max(48)
}

/// A new, empty group beside the last one.
pub fn add(zones: &mut Vec<Zone>, name: &str) {
    let d = Zone::default();
    let id = zones.iter().map(|z| z.id).max().unwrap_or(0).saturating_add(1);
    let (x, y) = zones.last().map_or((d.x, d.y), |z| (z.x + z.w + 8.0, z.y));
    zones.push(Zone { id, name: name.into(), x, y, ..d });
    repair(zones);
}

/// A widget beside the last tile.
pub fn add_widget(zones: &mut Vec<Zone>, kind: Kind, name: &str) {
    add(zones, name);
    if let Some(z) = zones.last_mut() {
        (z.kind, (z.w, z.h)) = (kind, kind.size());
    }
}

/// The file may be written by hand: every group gets a number of its own and a size that can be used.
fn repair(zones: &mut [Zone]) {
    for i in 0..zones.len() {
        if zones[..i].iter().any(|z| z.id == zones[i].id) {
            zones[i].id = (1..).find(|n| zones.iter().all(|z| z.id != *n)).unwrap();
        }
        let z = &mut zones[i];
        let least = z.least();
        (z.w, z.h) = (z.w.clamp(least.0, 4000.0), z.h.clamp(least.1, 4000.0));
        if z.active_tab > z.tabs.len() {
            z.active_tab = 0;
        }
    }
}

pub fn load(path: &Path) -> Vec<Zone> {
    let Some(s) = crate::store::read(path) else { return vec![] };
    let mut zones: Vec<Zone> = serde_json::from_str(&s).unwrap_or_else(|_| {
        // A slip made by hand would otherwise be lost for good with the next change.
        let _ = fs::copy(path, path.with_extension("broken.json"));
        vec![]
    });
    repair(&mut zones);
    zones
}

pub fn save(path: &Path, zones: &[Zone]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let json = serde_json::to_string_pretty(zones).map_err(io::Error::other)?;
    crate::notes::atomic_write(path, json.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn photos_change_every_five_minutes_unless_kept() {
        let mut z = Zone::default();
        assert_eq!((z.picture(3, 0), z.picture(3, 299), z.picture(3, 300), z.picture(3, 900)), (0, 0, 1, 0));
        (z.rotate, z.active_tab) = (false, 2);
        assert_eq!((z.picture(3, 9000), z.picture(0, 0)), (2, 0));
    }
    #[test]
    fn dragged_items_take_the_place_they_are_dropped_on() {
        let mut z = Zone { items: ["a", "b", "c", "d"].map(String::from).to_vec(), ..Zone::default() };
        z.arrange("a", "c");
        assert_eq!(z.items, ["b", "c", "a", "d"]);
        z.arrange("d", "b");
        assert_eq!(z.items, ["d", "b", "c", "a"]);
        z.arrange("x", "b");
        assert_eq!(z.items, ["d", "b", "c", "a"]);
    }
    #[test]
    fn snaps_to_edges_and_preserves_crisp_icons() {
        assert_eq!(snap(14.0, 200.0, &[0.0, 20.0], 10.0), 20.0);
        assert_eq!(snap(100.0, 200.0, &[0.0, 20.0], 10.0), 100.0);
        assert_eq!(icon_size(1.0), 48);
        assert_eq!(icon_size(1.5), 72);
    }

    #[test]
    fn things_go_into_the_open_tab_once() {
        let mut v = vec![];
        add(&mut v, "Work");
        add(&mut v, "Play");
        assert!(v[0].id != v[1].id && v[1].x >= v[0].x + v[0].w);
        let z = &mut v[0];
        z.put(&["C:\\a.txt".into(), "c:\\A.txt".into(), "C:\\b".into()]);
        assert_eq!(z.shown().len(), 2);
        z.tabs.push(ZoneTab::default());
        z.active_tab = 1;
        z.put(&["C:\\c".into()]);
        assert_eq!((z.shown(), z.items.len()), (&["C:\\c".to_string()][..], 2));
        z.take("C:\\c");
        assert!(z.shown().is_empty());
    }
    #[test]
    fn a_file_written_by_hand_is_mended_and_never_lost() {
        let p = std::env::temp_dir().join(format!("zuno-zones-{}.json", std::process::id()));
        fs::write(&p, r#"[{"name":"A","w":3,"active_tab":7},{"name":"B"}]"#).unwrap();
        let v = load(&p);
        assert!(v.len() == 2 && v[0].id != v[1].id && v[0].w == LEAST.0 && v[0].active_tab == 0);
        fs::write(&p, "[{").unwrap();
        assert!(load(&p).is_empty());
        let copy = p.with_extension("broken.json");
        assert_eq!(fs::read_to_string(&copy).unwrap(), "[{");
        let _ = (fs::remove_file(p), fs::remove_file(copy));
    }
    #[test]
    fn sort_and_search_zones() {
        let mut z = Zone {
            name: "Work".into(),
            icon: Some(ZoneIcon::Image("C:\\icons\\work.png".into())),
            items: vec!["zed.lnk".into(), "Code.lnk".into()],
            tabs: vec![ZoneTab { name: "Other".into(), ..Default::default() }],
            ..Default::default()
        };
        z.sort_items();
        assert_eq!(z.items, ["Code.lnk", "zed.lnk"]);
        assert!(z.desktop_only);
        assert!(z.show_count);
        assert!(z.matches("code"));
        assert!(!z.matches("games"));
        let json = serde_json::to_string(&z).unwrap();
        let back: Zone = serde_json::from_str(&json).unwrap();
        assert_eq!(back.icon, z.icon);
        assert_eq!(back.tabs.len(), 1);
        assert_eq!(back.style, 0);
    }
    #[test]
    fn removing_photo_clears_icon_and_items_and_clamps_index() {
        let mut z =
            Zone { kind: Kind::Photo, icon: Some(ZoneIcon::Image("C:\\Pics\\cover.jpg".into())), items: vec!["C:\\Pics\\a.jpg".into(), "C:\\Pics\\b.jpg".into()], active_tab: 2, ..Zone::default() };
        assert!(z.remove_picture("c:\\pics\\COVER.jpg"));
        assert!(z.icon.is_none() && z.items.len() == 2 && z.active_tab == 0);
        assert!(z.remove_picture("C:\\Pics\\a.jpg"));
        assert_eq!(z.items, vec!["C:\\Pics\\b.jpg"]);
        assert!(!z.remove_picture("C:\\Pics\\missing.jpg"));
    }
}
