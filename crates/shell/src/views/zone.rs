//! A group on the desktop: a header to move it by, and what is in it.
use crate::state::*;
use crate::ui::*;
use zuno_compose::{Align, TextStyle};
use zuno_core::color::{rgb, Color, Palette};
use zuno_core::date::{countdown, minutes, Date};
use zuno_core::i18n::tr;
use zuno_core::i18n::{long_date, month, month_short, weekday_short};
use zuno_core::rect;
use zuno_core::zones::{Kind as Tile, Zone, ZoneIcon};

const HEAD: f32 = 40.0;
const FOOT: f32 = 14.0;
const PAD: f32 = 8.0;
pub const CELL: (f32, f32) = (84.0, 84.0);

fn find(st: &State, id: u32) -> Option<&Zone> {
    st.zones.iter().find(|z| z.id == id)
}
pub fn title(st: &State, id: u32) -> String {
    find(st, id).map_or(String::new(), |z| z.name.clone())
}
/// The changes this tile shows. Everything else leaves it as it is, and costs nothing.
pub fn topics(st: &State, id: u32) -> u32 {
    use crate::views::topic::*;
    ZONES
        | match find(st, id).map_or(Tile::Group, |z| z.kind) {
            Tile::Group => ICONS,
            Tile::Photo => ICONS | CLOCK,
            Tile::Clock => CLOCK,
            Tile::Calendar => CLOCK | AGENDA,
            Tile::Weather => WEATHER,
            Tile::Music => MEDIA | ICONS,
            Tile::Battery => POWER,
            Tile::System => STATS,
            Tile::Todo | Tile::RecycleBin => LISTS,
        }
}
pub fn size(st: &State, id: u32) -> (f32, f32) {
    find(st, id).map_or((1.0, HEAD), |z| (z.w, if z.rolled_up { HEAD } else { z.h }))
}
/// How many fit side by side, and how wide that makes each.
fn columns(w: f32) -> (usize, f32) {
    let n = (w / CELL.0).floor().max(1.0);
    (n as usize, w / n)
}

pub fn draw(ui: &mut Ui, id: u32) {
    let Some(z) = find(ui.st, id) else { return };
    if z.kind != Tile::Group {
        return widget(ui, z);
    }
    let c = ui.c;
    let mut a = ui.p.area();
    let mut head = a.cut_top(HEAD);
    let s = ui.spot(head, &z.name, 12.0, Act::ZoneRoll(id));
    (s.alt, s.glow) = (Act::Open(What::Menu(Menu::Zone(id, None))), None);
    s.detail = if z.rolled_up { tr("Rolled up").into() } else { String::new() };
    head = head.inset(12.0, 0.0);
    ui.icon_button(head.cut_right(24.0).center(24.0, 24.0), if z.rolled_up { g::RIGHT } else { g::DOWN }, tr("Roll up"), Act::ZoneRoll(id));
    ui.icon_button(head.cut_right(28.0).center(24.0, 24.0), g::MORE, tr("Menu"), Act::Open(What::Menu(Menu::Zone(id, None))));
    let colour = z.accent.as_deref().and_then(Color::parse).unwrap_or(c.text);
    // A group's own picture stands where the dot is.
    match &z.icon {
        Some(ZoneIcon::Image(path)) => {
            let at = head.cut_left(28.0);
            ui.picture(&IconRef::File(path.clone()), rect(at.x, at.cy() - 10.0, 20.0, 20.0));
        }
        _ => {
            let dot = head.cut_left(18.0);
            ui.p.circle(dot.x + 6.0, dot.cy(), 5.0, z.accent.as_deref().and_then(Color::parse).unwrap_or(c.accent));
        }
    }
    if z.tabs.is_empty() {
        ui.text(&z.name, head, 13.5, 600, colour);
    } else {
        for (i, name) in std::iter::once(&z.name).chain(z.tabs.iter().map(|t| &t.name)).enumerate() {
            let w = (ui.p.measure(name, 13.0, 600) + 18.0).min(head.w);
            if w < 24.0 {
                break;
            }
            let r = head.cut_left(w).center(w, 28.0);
            let on = i == z.active_tab;
            if on {
                ui.p.fill(r, 9.0, c.track);
            }
            ui.center(name, r, 13.0, if on { 600 } else { 400 }, if on { colour } else { c.dim });
            let s = ui.spot(r, name, 9.0, Act::ZoneTab(id, i));
            (s.role, s.alt) = (Role::Radio(on), Act::Open(What::Menu(Menu::Zone(id, None))));
        }
    }
    if z.rolled_up {
        return;
    }
    let foot = a.cut_bottom(FOOT);
    let a = a.inset(PAD, 0.0);
    if z.shown().is_empty() {
        ui.empty(a, g::ADD, tr("Nothing here yet"), tr("Drop files, folders or programs here"));
    } else {
        let rows = z.shown().len().div_ceil(columns(a.w).0);
        ui.out.body = Some((a, (rows as f32 * CELL.1).max(a.h)));
    }
    let grip = rect(foot.right() - 22.0, foot.y - 4.0, 18.0, FOOT);
    for i in 0..3 {
        let d = i as f32 * 4.0;
        ui.p.circle(grip.right() - 4.0 - d, grip.bottom() - 3.0, 1.2, c.faint);
    }
    ui.spot(rect(foot.right() - 28.0, foot.y, 28.0, FOOT), tr("Resize"), 6.0, Act::ZoneSize).glow = None;
}

pub fn body(ui: &mut Ui, id: u32) {
    let Some(z) = find(ui.st, id) else { return };
    let c = ui.c;
    let a = ui.p.area();
    let (n, w) = columns(a.w);
    for (i, path) in z.shown().iter().enumerate() {
        let r = rect(a.x + (i % n) as f32 * w, a.y + (i / n) as f32 * CELL.1, w, CELL.1).inset(2.0, 2.0);
        ui.picture(&IconRef::File(path.clone()), rect(r.cx() - 20.0, r.y + 8.0, 40.0, 40.0));
        let name = zuno_platform::util::file_stem(path);
        ui.p.text(&name, rect(r.x + 4.0, r.y + 52.0, r.w - 8.0, 22.0), TextStyle { size: 12.0, weight: 400, align: Align::Center, color: c.text, wrap: false });
        ui.spot(r, &name, 12.0, Act::Url(path.clone())).alt = Act::Open(What::Menu(Menu::Zone(id, Some(path.clone()))));
    }
}

pub const RENAME_SIZE: (f32, f32) = (300.0, 150.0);

pub fn style_count(kind: Tile) -> u8 {
    match kind {
        Tile::Clock => 6,
        Tile::Calendar | Tile::System | Tile::Photo => 4,
        _ => 0,
    }
}

pub fn style_label(z: &Zone) -> &'static str {
    let n = style_count(z.kind);
    if n == 0 {
        return "";
    }
    match (z.kind, z.style % n) {
        (Tile::Clock, 0) => "Classic",
        (Tile::Clock, 1) => "Analog",
        (Tile::Clock, 2) => "Stacked",
        (Tile::Clock, 3) => "Editorial Date",
        (Tile::Clock, 4) => "Accent Rail",
        (Tile::Clock, _) => "Flip Tiles",
        (Tile::Calendar, 0) => "Minimal",
        (Tile::Calendar, 1) => "Today Card",
        (Tile::Calendar, 2) => "Banner",
        (Tile::Calendar, _) => "Outline",
        (Tile::System, 0) => "Rings",
        (Tile::System, 1) => "Bars",
        (Tile::System, 2) => "Columns",
        (Tile::System, _) => "Telemetry",
        (Tile::Photo, 0) => "Studio Full",
        (Tile::Photo, 1) => "Gallery Matte",
        (Tile::Photo, 2) => "Polaroid",
        (Tile::Photo, _) => "Cinema Frame",
        _ => "",
    }
}

pub fn rename_size(st: &State, id: u32) -> (f32, f32) {
    let Some(z) = find(st, id) else { return RENAME_SIZE };
    match z.kind {
        Tile::Group => RENAME_SIZE,
        Tile::Photo => {
            let rows = pictures(z).len().clamp(1, 4) as f32 * 34.0;
            (320.0, 168.0 + rows)
        }
        Tile::Clock | Tile::Calendar | Tile::System => (310.0, 152.0),
        _ => (300.0, 114.0),
    }
}

/// The name, style, photos, and opacity of a group or widget, changed right beside it.
pub fn rename(ui: &mut Ui, id: u32) {
    let Some(z) = find(ui.st, id) else { return };
    let c = ui.c;
    let mut a = ui.p.area().inset(14.0, 14.0);
    if z.kind == Tile::Group {
        ui.edit(a.cut_top(34.0), Field::Rename(id), tr("Type a new name and press Enter"), 13.0);
        a.cut_top(10.0);
    } else {
        ui.text(crate::acts::kind_name(z.kind), a.cut_top(24.0), 14.0, 700, c.text);
        a.cut_top(8.0);
        let n = style_count(z.kind);
        if n > 0 {
            let mut row = a.cut_top(32.0);
            let prev = (z.style + n - 1) % n;
            let next = (z.style + 1) % n;
            ui.button(row.cut_left(40.0), Some(g::LEFT), "", Kind::Normal, Act::ZoneStyle(id, Some(prev)));
            ui.button(row.cut_right(40.0), Some(g::RIGHT), "", Kind::Normal, Act::ZoneStyle(id, Some(next)));
            ui.center(&format!("{} ({}/{})", style_label(z), (z.style % n) + 1, n), row, 12.5, 600, c.text);
            a.cut_top(8.0);
        }
    }
    let mut glass = a.cut_top(34.0);
    ui.button(glass.cut_left(44.0), None, "−", Kind::Normal, Act::ZoneGlass(id, z.opacity - 0.1));
    ui.button(glass.cut_right(44.0), None, "+", Kind::Normal, Act::ZoneGlass(id, z.opacity + 0.1));
    ui.center(&format!("{} {}%", tr("Opacity"), (z.opacity * 100.0).round()), glass, 12.5, 600, c.text);
    a.cut_top(10.0);
    if z.kind == Tile::Photo {
        let pics: Vec<String> = pictures(z).into_iter().cloned().collect();
        for p in pics.iter().take(4) {
            let mut row = a.cut_top(30.0);
            let del = row.cut_right(30.0).center(26.0, 26.0);
            ui.p.icon(g::DELETE, del, 13.0, c.bad);
            ui.spot(del, tr("Delete photo"), 8.0, Act::PhotoRemove(id, p.clone()));
            let name = zuno_platform::util::file_stem(p);
            ui.text(&name, row.inset(4.0, 0.0), 12.0, 400, c.dim);
            a.cut_top(4.0);
        }
        if pics.is_empty() {
            ui.text(tr("No photos yet"), a.cut_top(26.0), 12.0, 400, c.dim);
            a.cut_top(6.0);
        }
        let row = a.cut_top(34.0).columns(2, 8.0);
        if let [x, y] = row[..] {
            ui.button(x, Some(g::ADD), tr("Add a picture"), Kind::Normal, Act::ChooseIcon(format!("zone:{id}")));
            ui.button(y, None, tr("Close"), Kind::Normal, Act::Close);
        }
        return;
    }
    if z.kind == Tile::Group {
        let row = a.cut_top(34.0).columns(2, 8.0);
        let key = format!("zone:{id}");
        let own = z.icon.is_some();
        if let [x, y] = row[..] {
            let (label, act) = if own { (tr("Original icon"), Act::ResetIcon(key)) } else { (tr("Change icon…"), Act::ChooseIcon(key)) };
            ui.button(x, None, label, Kind::Normal, act);
            ui.button(y, None, tr("Close"), Kind::Normal, Act::Close);
        }
    } else {
        ui.button(a.cut_top(32.0), None, tr("Close"), Kind::Normal, Act::Close);
    }
}

/// A tile that shows something by itself. It is moved by any part of it that is not a button.
fn widget(ui: &mut Ui, z: &Zone) {
    let (st, c, id) = (ui.st, ui.c, z.id);
    let all = ui.p.area();
    let s = ui.spot(all, &z.name, 18.0, Act::ZoneHold);
    (s.alt, s.glow) = (Act::Open(What::Menu(Menu::Zone(id, None))), None);
    let a = all.inset((all.w * 0.06).min(14.0), (all.h * 0.07).min(12.0));
    // Words and rows grow and shrink with the tile, from the size it is added at.
    let (bw, bh) = match z.kind {
        Tile::Clock | Tile::Battery => (172.0, 136.0),
        Tile::Calendar => (232.0, 216.0),
        Tile::Todo => (232.0, 196.0),
        Tile::Music => (272.0, 136.0),
        _ => (212.0, 136.0),
    };
    let k = (a.w / bw).min(a.h / bh).clamp(0.55, 2.2);
    match z.kind {
        Tile::Group => {}
        Tile::Photo => photo(ui, z, all, a),
        Tile::Clock => {
            clock(ui, z, all);
            let s = ui.spot(all, tr("Change the style"), 18.0, Act::ZoneStyle(id, None));
            (s.alt, s.glow) = (Act::Open(What::Menu(Menu::Zone(id, None))), None);
        }
        Tile::Calendar => calendar(ui, z, a, k),
        Tile::Weather => match &st.weather {
            Some(w) => {
                let town = st.cfg.weather.town.as_ref().map_or("", |t| t.name.as_str());
                let temp = format!("{}°", w.temp.round());
                let sky = super::widgets::sky_name(w.sky);
                let range = w.days.first().map(|d| format!("↓ {}°   ↑ {}°", d.1.round(), d.2.round())).unwrap_or_default();
                if a.w > a.h * 2.0 {
                    // Wide and low: the number beside the words.
                    let mut r = a;
                    let size = (a.h * 0.6).min(a.w * 0.2);
                    ui.text(&temp, r.cut_left(size * 2.0), size, 600, c.text);
                    let line = (a.h / 3.0).min(24.0);
                    let mut r = r.center(r.w, line * 3.0);
                    ui.text(town, r.cut_top(line), line * 0.62, 600, c.dim);
                    ui.text(sky, r.cut_top(line), line * 0.62, 600, c.text);
                    ui.text(&range, r.cut_top(line), line * 0.56, 400, c.dim);
                } else {
                    let mut r = a;
                    ui.text(town, r.cut_top(20.0 * k), 13.0 * k, 600, c.dim);
                    ui.text(&temp, r.cut_top(54.0 * k), 42.0 * k, 600, c.text);
                    ui.text(sky, r.cut_top(20.0 * k), 13.0 * k, 600, c.text);
                    ui.text(&range, r.cut_top(18.0 * k), 12.0 * k, 400, c.dim);
                }
            }
            None => ui.empty(a, g::GLOBE, tr("Weather"), ""),
        },
        Tile::Music => match &st.track {
            Some(t) => {
                let mut r = a;
                let keys = r.cut_bottom(32.0);
                // What there is no room for goes: first the time, then the cover, then the wave.
                let time = (a.h >= 96.0).then(|| r.cut_bottom(22.0));
                if a.w >= 210.0 && r.h >= 30.0 {
                    let art = r.cut_left(r.h.min(64.0 * k));
                    let art = art.center(art.w, art.w);
                    match &st.cover {
                        Some(k) => ui.p.image(&k.1, art, 10.0, 1.0),
                        None => ui.picture(&IconRef::App(t.app.clone()), art),
                    }
                    r.cut_left(10.0);
                }
                if a.w >= 170.0 {
                    let wave = r.cut_right(28.0);
                    ui.out.wave = Some((wave.center(26.0, 20.0), super::bar::music_color(st)));
                }
                let two = r.h >= 34.0;
                let size = (14.0 * k).clamp(10.0, 20.0);
                ui.text(&t.title, rect(r.x, if two { r.cy() - size * 1.35 } else { r.y }, r.w, size * 1.5), size, 600, c.text);
                if two {
                    ui.text(&t.artist, rect(r.x, r.cy() + size * 0.15, r.w, size * 1.3), size * 0.85, 400, c.dim);
                }
                if let Some(mut line) = time.filter(|_| t.duration > 0.0) {
                    if line.w >= 140.0 {
                        ui.text(&countdown(t.now() as i64), line.cut_left(40.0), 11.0, 400, c.dim);
                        ui.right(&countdown(t.duration as i64), line.cut_right(40.0), 11.0, 400, c.dim);
                    }
                    let bar = rect(line.x + 4.0, line.cy() - 2.0, line.w - 8.0, 4.0);
                    ui.p.fill(bar, 2.0, c.track);
                    ui.p.fill(rect(bar.x, bar.y, (bar.w * (t.now() / t.duration) as f32).max(4.0), 4.0), 2.0, super::bar::music_color(st));
                }
                use zuno_platform::media::Cmd;
                super::home::transport_keys(ui, keys, t.playing, t.can_prev.then_some(Cmd::Prev), Some(Cmd::Toggle), t.can_next.then_some(Cmd::Next));
            }
            None => ui.empty(a, g::PLAY, tr("Nothing playing"), ""),
        },
        Tile::Battery => match st.battery {
            Some(b) => {
                let low = !b.charging && (b.percent <= 20 || b.saver);
                let full = b.percent >= 100 || (b.plugged && !b.charging && b.percent >= 99);
                let yellow = if c.dark { rgb(0xfacc15) } else { rgb(0xca8a04) };
                let ring_col = if low { yellow } else { c.good };
                let words = a.h >= 84.0 && a.w >= 105.0;
                let foot = if words { 20.0 } else { 0.0 };
                let q = ((a.h - foot).min(a.w) / 2.0 - 2.0).max(12.0);
                let y = a.y + (a.h - foot) / 2.0;
                let v = b.percent as f32 / 100.0;
                ui.p.ring(a.cx(), y, q - 3.0, (q * 0.13).max(2.6), v, ring_col, c.track);
                ui.center(&format!("{}%", b.percent), rect(a.x, y - q / 2.0, a.w, q), (q * 0.40).clamp(9.0, 26.0), 700, if low { ring_col } else { c.text });
                if b.charging {
                    ui.p.icon(g::BOLT, rect(a.cx() - 8.0, y + q * 0.25, 16.0, 14.0), 11.0, ring_col);
                } else if b.plugged {
                    ui.p.icon(g::PLUG, rect(a.cx() - 8.0, y + q * 0.25, 16.0, 14.0), 10.0, ring_col);
                }
                if words {
                    let how = if b.charging {
                        tr("Charging")
                    } else if full && b.plugged {
                        tr("Full charge")
                    } else if low {
                        tr("Low battery")
                    } else if b.plugged {
                        tr("Power connected")
                    } else {
                        tr("Power disconnected")
                    };
                    let sz = fit_size(ui.p, how, a.w, 18.0, 400, (12.0 * k).min(15.0));
                    ui.center(how, rect(a.x, a.bottom() - 18.0, a.w, 18.0), sz, 400, if low { ring_col } else { c.dim });
                }
            }
            None => ui.empty(a, g::BATTERY[10], tr("Battery"), ""),
        },
        Tile::System => {
            system_widget(ui, z, a);
            let s = ui.spot(all, tr("Change the style"), 18.0, Act::ZoneStyle(id, None));
            (s.alt, s.glow) = (Act::Open(What::Menu(Menu::Zone(id, None))), None);
        }
        Tile::Todo => {
            let paper = c.accent.mix(Color::WHITE, 0.62);
            let ink = zuno_core::color::rgb(0x1b1b20);
            ui.p.fill(all, 18.0, paper);
            let mut r = a;
            let font = (13.0 * k).clamp(10.0, 20.0);
            let line = font * 2.0;
            let mut head = r.cut_top(line + 2.0);
            let add = head.cut_right(line).center(line - 2.0, line - 2.0);
            ui.p.icon(g::ADD, add, font, ink);
            ui.spot(add, tr("Add"), 13.0, Act::TodoNew);
            ui.text(tr("To do list:"), head, font * 1.15, 700, ink);
            if st.todos.is_empty() {
                ui.text(tr("Nothing to do"), r.cut_top(line), font * 0.95, 400, ink.alpha(0.55));
            }
            let rows = (r.h / line) as usize;
            for (i, t) in st.todos.iter().enumerate().take(rows) {
                let mut row = r.cut_top(line);
                let tick = row.cut_left(20.0).center(14.0, 14.0);
                // Just done: the dot swells, the mark appears and the line is drawn through.
                let run = st.ticked.filter(|x| x.0 == i && t.done).map_or(1.0, |x| (x.1.elapsed().as_secs_f32() / 0.4).min(1.0));
                let swell = 14.0 + 8.0 * (run * std::f32::consts::PI).sin();
                ui.p.fill(tick.center(swell, swell), swell / 2.0, if t.done { ink } else { ink.alpha(0.18) });
                if t.done {
                    ui.p.icon(g::CHECK, tick, 10.0 * run, paper);
                }
                row.cut_left(8.0);
                let gone = row.cut_right(22.0).center(20.0, 20.0);
                ui.p.icon(g::CLOSE, gone, 9.0, ink.alpha(0.5));
                ui.text(&t.text, row, font, 400, if t.done { ink.alpha(0.45) } else { ink });
                if t.done {
                    let w = ui.p.measure(&t.text, font, 400).min(row.w) * run;
                    ui.p.fill(rect(row.x, row.cy(), w, 1.5), 0.75, ink.alpha(0.55));
                }
                ui.spot(rect(tick.x - 4.0, row.y, row.right() - tick.x + 4.0, row.h), &t.text, 8.0, Act::TodoDone(i));
                ui.spot(gone, tr("Delete"), 10.0, Act::TodoDelete(i));
            }
        }
        Tile::RecycleBin => {
            let title_s = (13.5 * k).clamp(11.5, 16.5);
            let sub_s = (10.5 * k).clamp(9.0, 12.5);
            // 0.85s animated sequence: lid opens + paper drops (0..0.32), paper crushes (0.32..0.62), lid closes + ripple (0.62..0.85).
            let phase = st.recycled.and_then(|at| {
                let t = at.elapsed().as_secs_f32() / 0.85;
                (t < 1.0).then_some(t)
            });
            let lid_open = match phase {
                Some(t) if t < 0.25 => t / 0.25,
                Some(t) if t < 0.65 => 1.0,
                Some(t) => (1.0 - (t - 0.65) / 0.35).max(0.0),
                None => 0.0,
            };
            let swell = phase.map_or(0.0, |t| (t * std::f32::consts::PI).sin());
            let badge_d = ((34.0 * k).clamp(26.0, 46.0) * 1.9 + 6.0 * swell).min(a.w.min(a.h) * 0.58);
            let badge = rect(all.cx() - badge_d / 2.0, all.cy() - badge_d * 0.62, badge_d, badge_d);
            ui.p.fill(badge, badge_d / 2.0, c.accent.alpha(0.14 + 0.18 * swell));
            ui.p.stroke(badge, badge_d / 2.0, 1.2 + swell * 0.8, c.accent.alpha(0.32 + 0.45 * swell));
            // Expanding ripple ring when the drop completes.
            if let Some(t) = phase {
                if t > 0.55 {
                    let rt = (t - 0.55) / 0.45;
                    let ring_d = badge_d + 28.0 * rt;
                    let ring = rect(badge.cx() - ring_d / 2.0, badge.cy() - ring_d / 2.0, ring_d, ring_d);
                    ui.p.stroke(ring, ring_d / 2.0, 1.5, c.accent.alpha((1.0 - rt) * 0.65));
                }
            }
            // Vector dustbin: body + vertical slats + animated lid that lifts & tilts open.
            let bw = (22.0 * k).clamp(16.0, 30.0);
            let bh = (24.0 * k).clamp(18.0, 32.0);
            let bx = badge.cx() - bw / 2.0;
            let by = badge.cy() - bh * 0.35;
            let body = rect(bx, by, bw, bh);
            ui.p.stroke(body, 4.0, 2.0, c.accent);
            ui.p.fill(rect(bx + bw * 0.30, by + 5.0, 1.6, bh - 10.0), 0.8, c.accent.alpha(0.75));
            ui.p.fill(rect(bx + bw * 0.62, by + 5.0, 1.6, bh - 10.0), 0.8, c.accent.alpha(0.75));
            // Lid lifts up as lid_open increases.
            let lid_lift = lid_open * 9.0 * k;
            let lid_w = bw + 8.0;
            let lid = rect(badge.cx() - lid_w / 2.0, by - 5.0 - lid_lift, lid_w, 3.0);
            ui.p.fill(lid, 1.5, c.accent);
            ui.p.fill(rect(badge.cx() - 4.0, lid.y - 3.5, 8.0, 3.0), 1.5, c.accent);
            // Paper dropping & crushing animation inside the open bin.
            if let Some(t) = phase {
                if t < 0.38 {
                    let pt = t / 0.38;
                    let py = by - 18.0 * k + pt * (20.0 * k);
                    let ps = (10.0 * k) * (1.0 - 0.15 * pt);
                    let paper = rect(badge.cx() - ps / 2.0, py, ps, ps * 1.15);
                    ui.p.fill(paper, 2.0, c.text.alpha(0.95));
                } else if t < 0.68 {
                    let ct = (t - 0.38) / 0.30;
                    // Paper squishes flat inside the bin.
                    let pw = (12.0 * k) * (1.0 - 0.5 * ct);
                    let ph = (8.0 * k) * (1.0 - 0.72 * ct).max(1.5);
                    ui.p.fill(rect(badge.cx() - pw / 2.0, by + bh * 0.45, pw, ph), 2.0, c.text.alpha(1.0 - ct * 0.7));
                    // Tiny crumple specks bursting out around the rim.
                    let sp = 1.0 - ct;
                    for (dx, dy) in [(-1.0, -0.7), (1.0, -0.6), (-0.6, -1.2), (0.7, -1.1), (0.0, -1.4)] {
                        let px = badge.cx() + dx * (10.0 + 10.0 * ct) * k;
                        let py = by + dy * (6.0 + 8.0 * ct) * k;
                        ui.p.fill(rect(px - 1.8, py - 1.8, 3.6, 3.6), 1.8, c.accent.alpha(sp * 0.9));
                    }
                }
            }
            let t_r = rect(a.x, badge.bottom() + 8.0, a.w, title_s + 5.0);
            ui.p.text(tr("Recycle Bin"), t_r, TextStyle { size: title_s, weight: 700, align: Align::Center, color: c.text, wrap: false });
            let s_r = rect(a.x, t_r.bottom() + 1.0, a.w, sub_s + 5.0);
            let sub_text = if phase.is_some() { tr("Recycled!") } else { tr("Drop to recycle") };
            ui.p.text(
                sub_text,
                s_r,
                TextStyle { size: sub_s, weight: if phase.is_some() { 600 } else { 400 }, align: Align::Center, color: if phase.is_some() { c.accent } else { c.dim }, wrap: false },
            );
            let s = ui.spot(all, tr("Recycle Bin"), 18.0, Act::Url("shell:RecycleBinFolder".into()));
            (s.alt, s.glow) = (Act::Open(What::Menu(Menu::Zone(id, None))), None);
        }
    }
    // Last, so that it lies over the picture and whatever else: the corner to resize by.
    let corner = rect(all.right() - 22.0, all.bottom() - 22.0, 22.0, 22.0);
    let ink = if z.kind == Tile::Todo { Color::BLACK.alpha(0.3) } else { c.faint };
    for (x, y) in [(5.0, 5.0), (9.0, 5.0), (13.0, 5.0), (5.0, 9.0), (9.0, 9.0), (5.0, 13.0)] {
        ui.p.circle(all.right() - x - 2.0, all.bottom() - y - 2.0, 1.1, ink);
    }
    ui.spot(corner, tr("Resize"), 6.0, Act::ZoneSize).glow = None;
}

pub const TODO_SIZE: (f32, f32) = (300.0, 62.0);
/// Where a new line for the to-do note is typed: the desktop itself never has the keyboard.
pub fn todo_new(ui: &mut Ui) {
    let a = ui.p.area().inset(14.0, 14.0);
    ui.edit(a, Field::Todo, tr("Type and press Enter"), 13.0);
}

/// The pictures of a photo widget: what was chosen or dropped on it.
pub fn pictures(z: &Zone) -> Vec<&String> {
    let image = |p: &&String| [".png", ".jpg", ".jpeg", ".webp", ".bmp", ".gif"].iter().any(|e| p.to_lowercase().ends_with(e));
    let chosen = match &z.icon {
        Some(ZoneIcon::Image(p)) => Some(p),
        _ => None,
    };
    chosen.into_iter().chain(&z.items).filter(image).collect()
}

fn fit_size(p: &zuno_compose::Painter, text: &str, max_w: f32, max_h: f32, weight: u16, want: f32) -> f32 {
    let mut size = want.min((max_h * 0.78).max(7.5)).max(7.5);
    let w = p.measure(text, size, weight);
    if w > max_w && w > 0.0 {
        size = (size * (max_w / w)).max(7.0);
    }
    size
}

fn compact_date(p: &zuno_compose::Painter, day: Date, max_w: f32, size: f32) -> String {
    let full = long_date(day);
    if p.measure(&full, size, 400) <= max_w {
        return full;
    }
    let mid = format!("{}, {} {}", weekday_short(day.weekday()), month_short(day.m), day.d);
    if p.measure(&mid, size, 400) <= max_w {
        mid
    } else {
        format!("{} {}", month_short(day.m), day.d)
    }
}

fn metric_color(c: &Palette, v: f32) -> Color {
    let yellow = if c.dark { rgb(0xfacc15) } else { rgb(0xca8a04) };
    if v > 0.92 {
        c.bad
    } else if v > 0.80 {
        yellow
    } else {
        c.accent
    }
}

/// Studio-framed photo widget with 4 studio styles and quick hover add/style/delete controls.
fn photo(ui: &mut Ui, z: &Zone, all: zuno_core::Rect, a: zuno_core::Rect) {
    let (st, c, id) = (ui.st, ui.c, z.id);
    let pics = pictures(z);
    let Some(cur_path) = pics.get(z.picture(pics.len(), st.now)).copied().cloned() else {
        ui.button(a.center(a.w.min(180.0), 32.0), Some(g::PICTURE), tr("Choose a picture"), Kind::Normal, Act::ChooseIcon(format!("zone:{id}")));
        return;
    };
    let mode = z.style % 4;
    let pad = (all.w.min(all.h) * 0.065).clamp(6.0, 12.0);
    let cap_h = match mode {
        1 | 3 => (all.h * 0.14).clamp(18.0, 26.0),
        2 => (all.h * 0.21).clamp(24.0, 40.0),
        _ => 0.0,
    };
    let (bg, ink) = match mode {
        1 => (if c.dark { rgb(0x16171e) } else { rgb(0xf3f3f7) }, c.dim),
        2 => (rgb(0xf6f3ec), rgb(0x23232a)),
        3 => (rgb(0x0f1015), rgb(0xd4d4dc)),
        _ => (Color::BLACK.alpha(0.0), Color::WHITE),
    };
    if mode != 0 {
        ui.p.fill(all, 18.0, bg);
        ui.p.stroke(all.inset(0.5, 0.5), 17.5, 1.0, if mode == 2 { Color::BLACK.alpha(0.12) } else { c.rim });
    }
    let pic_r = if mode == 0 { all } else { rect(all.x + pad, all.y + pad, (all.w - pad * 2.0).max(20.0), (all.h - pad - cap_h - 4.0).max(20.0)) };
    let pic_rad = if mode == 0 { 18.0 } else { 10.0 };
    if let Some(b) = st.icon(&format!("{}{}", crate::icons::BIG, cur_path)) {
        ui.p.image(&b, pic_r, pic_rad, 1.0);
    } else {
        ui.p.fill(pic_r, pic_rad, c.well);
        ui.p.icon(g::PICTURE, pic_r, 24.0, c.dim);
    }
    if mode == 0 {
        ui.p.stroke(all.inset(0.5, 0.5), 17.5, 1.0, Color::WHITE.alpha(0.16));
    } else if mode == 1 {
        ui.p.stroke(pic_r, pic_rad, 1.0, c.line);
    } else if mode == 3 {
        // Viewfinder corner accents in Cinema Studio style.
        let l = 10.0;
        let mark = c.accent.alpha(0.85);
        for (px, py, sx, sy) in [(pic_r.x, pic_r.y, 1.0, 1.0), (pic_r.right(), pic_r.y, -1.0, 1.0), (pic_r.x, pic_r.bottom(), 1.0, -1.0), (pic_r.right(), pic_r.bottom(), -1.0, -1.0)] {
            ui.p.fill(rect(px.min(px + l * sx), py - 0.8, l, 1.6), 0.8, mark);
            ui.p.fill(rect(px - 0.8, py.min(py + l * sy), 1.6, l), 0.8, mark);
        }
    }
    let caption = taken(&cur_path).unwrap_or_else(|| zuno_platform::util::file_stem(&cur_path));
    if mode != 0 {
        let cap_r = rect(all.x + pad, all.bottom() - cap_h - 3.0, all.w - pad * 2.0, cap_h);
        let csz = fit_size(ui.p, &caption, cap_r.w - 4.0, cap_r.h, 600, (cap_h * 0.5).clamp(9.0, 13.0));
        ui.center(&caption, cap_r, csz, 600, ink);
    } else if st.peek == Some(id) {
        let band = rect(all.x + 8.0, all.bottom() - 32.0, all.w - 16.0, 24.0);
        ui.p.fill(band, 12.0, Color::BLACK.alpha(0.60));
        let csz = fit_size(ui.p, &caption, band.w - 12.0, band.h, 600, 12.0);
        ui.center(&caption, band, csz, 600, Color::WHITE);
    }
    let main_act = if pics.len() > 1 { Act::PhotoNext(id) } else { Act::ZoneStyle(id, None) };
    let main_lbl = if pics.len() > 1 { tr("Next picture") } else { tr("Change the style") };
    let s = ui.spot(all, main_lbl, 18.0, main_act);
    (s.alt, s.glow) = (Act::Open(What::Menu(Menu::Zone(id, None))), None);
    if st.peek == Some(id) {
        let bw = 82.0f32.min(all.w - 16.0);
        let bar = rect(all.right() - bw - 8.0, all.y + 8.0, bw, 26.0);
        ui.p.fill(bar, 13.0, Color::BLACK.alpha(0.68));
        let cols = bar.inset(4.0, 2.0).columns(3, 2.0);
        if let [b_style, b_add, b_del] = cols[..] {
            ui.p.icon(g::BRUSH, b_style, 12.0, Color::WHITE);
            ui.spot(b_style, tr("Change the style"), 9.0, Act::ZoneStyle(id, None));
            ui.p.icon(g::ADD, b_add, 12.0, Color::WHITE);
            ui.spot(b_add, tr("Add a picture"), 9.0, Act::ChooseIcon(format!("zone:{id}")));
            ui.p.icon(g::DELETE, b_del, 12.0, rgb(0xf87171));
            ui.spot(b_del, tr("Delete photo"), 9.0, Act::PhotoRemove(id, cur_path));
        }
    }
}

/// Calendar desktop widget with 4 selectable themes and responsive compact layout.
fn calendar(ui: &mut Ui, z: &Zone, a: zuno_core::Rect, k: f32) {
    let (st, c, id) = (ui.st, ui.c, z.id);
    let today = st.today();
    let style = z.style % 4;
    let first = Date::new(today.y, today.m, 1).add_months(st.cal_off);
    let mut r = a;
    let high = (22.0 * k).clamp(18.0, 26.0);
    let mut head = r.cut_top(high);
    if style == 2 {
        ui.p.fill(head.inset(-2.0, -1.0), 8.0, c.accent.alpha(0.18));
    }
    let btn = high.min(22.0);
    ui.icon_button(head.cut_right(btn).center(btn - 1.0, btn - 1.0), g::RIGHT, tr("Later"), Act::CalMonth(1));
    ui.icon_button(head.cut_right(btn).center(btn - 1.0, btn - 1.0), g::LEFT, tr("Earlier"), Act::CalMonth(-1));
    ui.icon_button(head.cut_right(btn).center(btn - 1.0, btn - 1.0), g::BRUSH, tr("Change the style"), Act::ZoneStyle(id, None));
    let full_hdr = format!("{} {}", month(first.m), first.y);
    let short_hdr = format!("{} '{:02}", month_short(first.m), first.y % 100);
    let want_hdr = (13.5 * k).clamp(9.5, 16.0);
    let title = if ui.p.measure(&full_hdr, want_hdr, 700) <= head.w - 4.0 { full_hdr } else { short_hdr };
    let hdr_sz = fit_size(ui.p, &title, head.w - 4.0, head.h, 700, want_hdr);
    ui.text(&title, head.inset(3.0, 0.0), hdr_sz, 700, c.accent);
    ui.spot(head, tr("Today"), 8.0, Act::CalMonth(0)).glow = None;

    r.cut_top(2.0);
    if style == 1 && r.w >= 195.0 {
        let side = r.cut_left((r.w * 0.33).clamp(64.0, 92.0));
        r.cut_left(6.0);
        let card = side.inset(0.0, 2.0);
        ui.p.fill(card, 12.0, c.accent.alpha(0.16));
        ui.p.stroke(card, 12.0, 1.0, c.accent.alpha(0.35));
        let wd = weekday_short(today.weekday()).to_uppercase();
        let dy = today.d.to_string();
        let mo = month_short(today.m).to_uppercase();
        ui.center(&wd, rect(card.x, card.y + card.h * 0.14, card.w, 16.0), (card.w * 0.15).clamp(8.5, 12.0), 700, c.accent);
        ui.center(&dy, rect(card.x, card.y + card.h * 0.30, card.w, card.h * 0.42), (card.h * 0.28).clamp(16.0, 34.0), 700, c.text);
        ui.center(&mo, rect(card.x, card.y + card.h * 0.72, card.w, 16.0), (card.w * 0.14).clamp(8.5, 12.0), 600, c.dim);
    }

    let monday = st.cfg.general.week_starts_monday;
    let start = first.week_start(monday);
    let weeks = ((first.days() - start.days()) as usize + first.month_len() as usize).div_ceil(7);
    let (w, h) = (r.w / 7.0, r.h / (weeks + 1) as f32);
    let font = (w * 0.44).min(h * 0.62).clamp(6.5, 19.0);
    for i in 0..7 {
        let day = weekday_short(start.add(i).weekday()).trim_end_matches('.');
        let day = if w < 24.0 { day.chars().take(1).collect() } else { day.to_string() };
        ui.center(&day, rect(r.x + i as f32 * w, r.y, w, h), (font * 0.88).max(6.5), 600, c.faint);
    }
    if style == 2 {
        for row in 0..weeks {
            if row % 2 == 1 {
                ui.p.fill(rect(r.x, r.y + (row + 1) as f32 * h, r.w, h), 4.0, c.card);
            }
        }
    }
    for i in 0..weeks * 7 {
        let d = start.add(i as i64);
        if d.m != first.m {
            continue;
        }
        let at = rect(r.x + (i % 7) as f32 * w, r.y + (i / 7 + 1) as f32 * h, w, h);
        let q = h.min(w);
        let weekend = matches!(d.weekday(), 5 | 6);
        if d == today {
            match style {
                3 => ui.p.stroke(at.center(q, q), q / 2.0, 1.8, c.accent),
                2 => ui.p.fill(at.inset(1.5, 1.0), 6.0, c.accent),
                _ => ui.p.fill(at.center(q, q), q / 2.0, c.accent),
            }
        }
        let col = if d == today {
            if style == 3 {
                c.accent
            } else {
                c.on_accent
            }
        } else if style == 3 && weekend {
            c.dim
        } else {
            c.text
        };
        ui.center(&d.d.to_string(), at, font, if d == today { 700 } else { 400 }, col);
    }
}

/// System monitor widget with 4 themes (Rings, Bars, Columns, Telemetry) preserving compressed labels.
fn system_widget(ui: &mut Ui, z: &Zone, a: zuno_core::Rect) {
    let (st, c) = (ui.st, ui.c);
    let s = &st.stats;
    let disk = s.disks.first().map_or(0.0, |d| 1.0 - d.free as f32 / d.total.max(1) as f32);
    let memory = s.mem_used as f32 / s.mem_total.max(1) as f32;
    let metrics = [("CPU", s.cpu), ("RAM", memory), (tr("Disk"), disk)];
    match z.style % 4 {
        0 => {
            let tall = a.h > a.w * 1.15;
            let cell = if tall { (a.w, a.h / 3.0) } else { (a.w / 3.0, a.h) };
            for (i, (name, v)) in metrics.into_iter().enumerate() {
                let r = if tall { rect(a.x, a.y + i as f32 * cell.1, cell.0, cell.1) } else { rect(a.x + i as f32 * cell.0, a.y, cell.0, cell.1) };
                let foot = (cell.1 * 0.24).clamp(11.0, 18.0);
                let q = (cell.0.min(cell.1 - foot - 2.0) / 2.0 - 3.0).max(9.0);
                let y = r.y + ((r.h - foot) / 2.0);
                let col = metric_color(&c, v);
                ui.p.ring(r.cx(), y, q, (q * 0.16).clamp(2.5, 8.0), v, col, c.track);
                let pct = super::bar::percent(v);
                let psz = fit_size(ui.p, &pct, q * 1.7, q, 700, (q * 0.48).clamp(7.5, 20.0));
                ui.center(&pct, rect(r.x, y - q / 2.0, r.w, q), psz, 700, c.text);
                let lsz = fit_size(ui.p, name, r.w - 2.0, foot, 600, (foot * 0.68).clamp(8.0, 12.5));
                ui.center(name, rect(r.x, y + q + 1.0, r.w, foot), lsz, 600, c.dim);
            }
        }
        1 => {
            let row_h = a.h / 3.0;
            for (i, (name, v)) in metrics.into_iter().enumerate() {
                let mut r = rect(a.x, a.y + i as f32 * row_h, a.w, row_h).inset(2.0, 2.0);
                let mut top = r.cut_top((row_h * 0.46).max(12.0));
                let pct = super::bar::percent(v);
                let sz = fit_size(ui.p, &pct, r.w * 0.4, top.h, 600, (top.h * 0.66).clamp(8.5, 13.0));
                let pw = (ui.p.measure(&pct, sz, 600) + 4.0).min(r.w * 0.45);
                ui.right(&pct, top.cut_right(pw), sz, 700, c.text);
                ui.text(name, top, sz, 600, c.dim);
                let bar = rect(r.x, r.cy() - 3.5, r.w, 7.0f32.min(r.h * 0.65));
                ui.p.fill(bar, bar.h / 2.0, c.track);
                ui.p.fill(rect(bar.x, bar.y, (bar.w * v.clamp(0.04, 1.0)).max(bar.h), bar.h), bar.h / 2.0, metric_color(&c, v));
            }
        }
        2 => {
            let cell_w = a.w / 3.0;
            for (i, (name, v)) in metrics.into_iter().enumerate() {
                let r = rect(a.x + i as f32 * cell_w, a.y, cell_w, a.h).inset(4.0, 2.0);
                let head_h = (r.h * 0.19).clamp(11.0, 18.0);
                let foot_h = (r.h * 0.19).clamp(11.0, 18.0);
                let pct = super::bar::percent(v);
                let psz = fit_size(ui.p, &pct, r.w, head_h, 700, (head_h * 0.72).clamp(8.0, 13.0));
                ui.center(&pct, rect(r.x, r.y, r.w, head_h), psz, 700, c.text);
                let track = rect(r.cx() - (r.w * 0.28).clamp(8.0, 16.0), r.y + head_h + 3.0, (r.w * 0.56).clamp(16.0, 32.0), (r.h - head_h - foot_h - 6.0).max(16.0));
                ui.p.fill(track, track.w / 2.0, c.track);
                let fill_h = (track.h * v.clamp(0.04, 1.0)).max(track.w * 0.5).min(track.h);
                ui.p.fill(rect(track.x, track.bottom() - fill_h, track.w, fill_h), track.w / 2.0, metric_color(&c, v));
                let lsz = fit_size(ui.p, name, r.w, foot_h, 600, (foot_h * 0.72).clamp(8.0, 12.5));
                ui.center(name, rect(r.x, r.bottom() - foot_h, r.w, foot_h), lsz, 600, c.dim);
            }
        }
        _ => {
            let mut r = a;
            let chart_h = (a.h * 0.44).max(24.0);
            let top = r.cut_top(chart_h);
            let mut h: Vec<f32> = st.cpu.iter().copied().collect();
            while h.len() < 30 {
                h.insert(0, 0.0);
            }
            ui.p.fill(top, 10.0, c.card);
            ui.p.chart(top.inset(6.0, 4.0), &h[h.len() - 30..], 1.8, metric_color(&c, s.cpu), true);
            r.cut_top(4.0);
            let cols = r.columns(3, 4.0);
            for (cell, (name, v)) in cols.into_iter().zip(metrics) {
                ui.p.fill(cell, 10.0, c.card);
                let pct = super::bar::percent(v);
                let psz = fit_size(ui.p, &pct, cell.w - 4.0, cell.h * 0.52, 700, (cell.h * 0.34).clamp(8.5, 16.0));
                let lsz = fit_size(ui.p, name, cell.w - 4.0, cell.h * 0.38, 600, (cell.h * 0.24).clamp(7.5, 12.0));
                ui.center(&pct, rect(cell.x, cell.y + 3.0, cell.w, cell.h * 0.52), psz, 700, metric_color(&c, v));
                ui.center(name, rect(cell.x, cell.y + cell.h * 0.52, cell.w, cell.h * 0.44), lsz, 600, c.dim);
            }
        }
    }
}

/// Six Clock & Date themes cycling on click, dynamically fitted so time & date never clip when resized.
fn clock(ui: &mut Ui, z: &Zone, all: zuno_core::Rect) {
    let (st, c) = (ui.st, ui.c);
    let a = all.inset((all.w * 0.07).clamp(8.0, 14.0), (all.h * 0.08).clamp(6.0, 12.0));
    let now = minutes(st.now);
    let today = st.today();
    let text = st.clock(now);
    let (hours, rest) = text.split_once(':').unwrap_or((text.as_str(), ""));
    match z.style % 6 {
        0 => {
            let foot = (a.h * 0.24).clamp(14.0, 26.0);
            let top_h = (a.h - foot - 2.0).max(20.0);
            let tsz = fit_size(ui.p, &text, a.w * 0.96, top_h, 700, (top_h * 0.72).min(a.w * 0.28));
            ui.center(&text, rect(a.x, a.y, a.w, top_h), tsz, 700, c.text);
            let dsz = (foot * 0.66).clamp(8.0, 14.5);
            let date = compact_date(ui.p, today, a.w - 4.0, dsz);
            let dsz = fit_size(ui.p, &date, a.w - 4.0, foot, 400, dsz);
            ui.center(&date, rect(a.x, a.bottom() - foot, a.w, foot), dsz, 400, c.dim);
        }
        1 => {
            let foot = if a.h >= 95.0 { 18.0 } else { 0.0 };
            let dial_h = (a.h - foot).max(36.0);
            let q = a.w.min(dial_h) / 2.0;
            let (x, y) = (a.cx(), a.y + dial_h / 2.0);
            ui.p.ring(x, y, q - 2.0, 2.0, 1.0, c.line, c.line);
            let turn = |t: f32| (t * std::f32::consts::TAU).sin_cos();
            for i in 0..12 {
                let (sin, cos) = turn(i as f32 / 12.0);
                ui.p.circle(x + sin * (q - 8.0), y - cos * (q - 8.0), if i % 3 == 0 { 2.4 } else { 1.3 }, c.dim);
            }
            let hand = |ui: &mut Ui, share: f32, long: f32, thick: f32, colour: Color| {
                let (sin, cos) = turn(share);
                for i in 0..=(long / 1.5) as usize {
                    let d = i as f32 * 1.5;
                    ui.p.circle(x + sin * d, y - cos * d, thick / 2.0, colour);
                }
            };
            let m = (now % 60) as f32 / 60.0;
            hand(ui, ((now / 60 % 12) as f32 + m) / 12.0, q * 0.48, 4.8, c.text);
            hand(ui, m, q * 0.72, 3.2, c.accent);
            ui.p.circle(x, y, 4.0, c.accent);
            if foot > 0.0 {
                let ds = format!("{}, {} {}", weekday_short(today.weekday()), month_short(today.m), today.d);
                let dsz = fit_size(ui.p, &ds, a.w, foot, 500, 11.5);
                ui.center(&ds, rect(a.x, a.bottom() - foot, a.w, foot), dsz, 500, c.dim);
            }
        }
        2 => {
            let foot = (a.h * 0.19).clamp(12.0, 20.0);
            let body_h = (a.h - foot - 2.0).max(32.0);
            let row = body_h / 2.0;
            let hsz = fit_size(ui.p, hours, a.w * 0.94, row, 700, (row * 0.85).min(a.w * 0.36));
            let rsz = fit_size(ui.p, rest, a.w * 0.94, row, 700, (row * 0.85).min(a.w * 0.32));
            let sz = hsz.min(rsz);
            ui.center(hours, rect(a.x, a.y, a.w, row), sz, 700, c.text);
            ui.center(rest, rect(a.x, a.y + row, a.w, row), sz, 700, c.accent);
            let dsz = (foot * 0.68).clamp(8.0, 13.0);
            let date = compact_date(ui.p, today, a.w, dsz);
            let dsz = fit_size(ui.p, &date, a.w, foot, 400, dsz);
            ui.center(&date, rect(a.x, a.bottom() - foot, a.w, foot), dsz, 400, c.dim);
        }
        3 => {
            let badge_w = (a.w * 0.34).clamp(42.0, 74.0);
            let mut r = a;
            let card = r.cut_left(badge_w).inset(0.0, 2.0);
            r.cut_left(8.0);
            ui.p.fill(card, 12.0, c.accent.alpha(0.18));
            ui.p.stroke(card, 12.0, 1.0, c.accent.alpha(0.4));
            let wd = weekday_short(today.weekday()).to_uppercase();
            let dy = today.d.to_string();
            let mo = month_short(today.m).to_uppercase();
            ui.center(&wd, rect(card.x, card.y + card.h * 0.10, card.w, card.h * 0.24), fit_size(ui.p, &wd, card.w - 4.0, card.h * 0.24, 700, 11.0), 700, c.accent);
            ui.center(&dy, rect(card.x, card.y + card.h * 0.28, card.w, card.h * 0.44), fit_size(ui.p, &dy, card.w - 4.0, card.h * 0.44, 700, 24.0), 700, c.text);
            ui.center(&mo, rect(card.x, card.y + card.h * 0.72, card.w, card.h * 0.24), fit_size(ui.p, &mo, card.w - 4.0, card.h * 0.24, 600, 10.5), 600, c.dim);
            let tsz = fit_size(ui.p, &text, r.w, r.h * 0.56, 700, (r.h * 0.38).min(r.w * 0.32));
            ui.center(&text, rect(r.x, r.y + r.h * 0.12, r.w, r.h * 0.52), tsz, 700, c.text);
            let dsz = fit_size(ui.p, &text, r.w, r.h * 0.26, 400, 12.0);
            let sub = compact_date(ui.p, today, r.w, dsz);
            ui.center(&sub, rect(r.x, r.y + r.h * 0.62, r.w, r.h * 0.26), fit_size(ui.p, &sub, r.w, r.h * 0.26, 400, dsz), 400, c.dim);
        }
        4 => {
            let mut r = a;
            let bar = r.cut_left(4.5).inset(0.0, 4.0);
            ui.p.fill(bar, 2.25, c.accent);
            r.cut_left(10.0);
            let top_h = r.h * 0.58;
            let tsz = fit_size(ui.p, &text, r.w, top_h, 700, (top_h * 0.74).min(r.w * 0.28));
            ui.text(&text, rect(r.x, r.y, r.w, top_h), tsz, 700, c.text);
            let date = compact_date(ui.p, today, r.w, 13.0);
            let dsz = fit_size(ui.p, &date, r.w, r.h - top_h, 600, 13.0);
            ui.text(&date, rect(r.x, r.y + top_h, r.w, r.h - top_h), dsz, 600, c.accent);
        }
        _ => {
            let foot = (a.h * 0.22).clamp(13.0, 22.0);
            let tiles = rect(a.x, a.y, a.w, (a.h - foot - 4.0).max(26.0));
            let cols = tiles.columns(2, 6.0);
            if let [c0, c1] = cols[..] {
                for (box_r, val, col) in [(c0, hours, c.text), (c1, rest, c.accent)] {
                    ui.p.fill(box_r, 10.0, c.card);
                    ui.p.fill(rect(box_r.x + 3.0, box_r.cy() - 0.5, box_r.w - 6.0, 1.0), 0.0, c.line);
                    let fsz = fit_size(ui.p, val, box_r.w - 8.0, box_r.h - 6.0, 700, (box_r.h * 0.56).min(box_r.w * 0.42));
                    ui.center(val, box_r.inset(3.0, 2.0), fsz, 700, col);
                }
            }
            let dsz = (foot * 0.66).clamp(8.0, 13.5);
            let date = compact_date(ui.p, today, a.w, dsz);
            let dsz = fit_size(ui.p, &date, a.w, foot, 500, dsz);
            ui.center(&date, rect(a.x, a.bottom() - foot, a.w, foot), dsz, 500, c.dim);
        }
    }
}

/// The day a picture's file is from.
fn taken(path: &str) -> Option<String> {
    let at = std::fs::metadata(path).ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
    let day = Date::of(zuno_platform::util::to_local(at.as_secs() as i64));
    Some(format!("{} {}", long_date(day), day.y))
}
