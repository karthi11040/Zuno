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

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Zone {
    pub id: u32,
    pub name: String,
    pub icon: Option<ZoneIcon>,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub opacity: f32,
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
            name: "Desktop".into(),
            icon: None,
            x: 40.0,
            y: 40.0,
            w: 320.0,
            h: 260.0,
            opacity: 0.85,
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

impl Zone {
    pub fn sort_items(&mut self) {
        self.items.sort_by_key(|a| a.to_ascii_lowercase());
    }

    pub fn matches(&self, query: &str) -> bool {
        let q = query.trim().to_ascii_lowercase();
        q.is_empty()
            || self.name.to_ascii_lowercase().contains(&q)
            || self.items.iter().any(|i| i.to_ascii_lowercase().contains(&q))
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

pub fn load(path: &Path) -> Vec<Zone> {
    fs::read_to_string(path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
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
    fn snaps_to_edges_and_preserves_crisp_icons() {
        assert_eq!(snap(14.0, 200.0, &[0.0, 20.0], 10.0), 20.0);
        assert_eq!(snap(100.0, 200.0, &[0.0, 20.0], 10.0), 100.0);
        assert_eq!(icon_size(1.0), 48);
        assert_eq!(icon_size(1.5), 72);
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
    }
}
