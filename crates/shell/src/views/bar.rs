//! The bar: the islands and the pill at rest.
use crate::state::*;
use crate::ui::*;
use zuno_compose::painter::Shared;
use zuno_compose::Align;
use zuno_compose::TextStyle;
use zuno_core::color::{rgb, Color, Palette};
use zuno_core::config::{Ai, Count, Detail, DiskShows, Island};
use zuno_core::date::{countdown, minutes, span, Date};
use zuno_core::feeds::Sky;
use zuno_core::i18n::{month_short, plural, tr, weekday_short};
use zuno_core::{rect, Rect};

pub const H: f32 = 40.0;
pub const PILL_H: f32 = 46.0;
pub const SLOT: f32 = 42.0;
/// The sprite of the mark, among those of the apps.
const START: &str = "start:";
/// The picture of a screenshot in the pill.
const SHOT_H: f32 = 34.0;
const SHOT_GAP: f32 = 6.0;
pub const SHOT_ROUND: f32 = 10.0;
pub const CODE_SIZE: (f32, f32) = (400.0, 196.0);

/// Lays things out from left to right. Without a painter it only measures.
struct Flow<'u, 'a, 'p> {
    ui: Option<&'u mut Ui<'a, 'p>>,
    sh: &'u Shared,
    c: Palette,
    x: f32,
    h: f32,
    /// Where the row begins: below what of the notch is off the screen.
    top: f32,
}
impl<'a, 'p> Flow<'_, 'a, 'p> {
    fn add(&mut self, w: f32, f: impl FnOnce(&mut Ui<'a, 'p>, Rect)) {
        let r = rect(self.x, self.top, w, self.h);
        if let Some(ui) = &mut self.ui {
            f(ui, r);
        }
        self.x += w;
    }
    fn gap(&mut self, w: f32) {
        self.x += w;
    }
    fn text(&mut self, s: &str, size: f32, weight: u16, col: Color) {
        self.sized(s, s, size, weight, col);
    }
    /// Text in the space `like` would take, so that the island does not twitch with every digit.
    fn sized(&mut self, s: &str, like: &str, size: f32, weight: u16, col: Color) {
        let w = self.sh.measure(s, size, weight, None).0.max(self.sh.measure(like, size, weight, None).0).ceil() + 1.0;
        self.add(w, |ui, r| ui.text(s, r, size, weight, col));
    }
    fn icon(&mut self, glyph: char, size: f32, col: Color) {
        self.add(size + 2.0, |ui, r| ui.p.icon(glyph, r, size, col));
    }
}

/// How much larger the dock is: only the Mac layout has one of its own size.
pub fn dock(st: &State) -> f32 {
    if st.cfg.general.mac_layout {
        st.cfg.bar.dock_size.clamp(1.0, 2.0)
    } else {
        1.0
    }
}
/// The room an app takes.
pub fn slot(st: &State) -> f32 {
    SLOT * dock(st)
}
/// How high an island rests; the pill asks for itself.
pub fn height(st: &State, i: Island) -> f32 {
    if i == Island::Apps {
        H * dock(st)
    } else if st.cfg.general.mac_layout {
        crate::layout::MENU_BAR
    } else {
        H
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, i: Island) -> (f32, f32) {
    let h = if i == Island::Pill { pill_height(st, sh) } else { height(st, i) };
    let mut f = Flow { ui: None, sh, c: st.pal, x: 0.0, top: 0.0, h };
    island(&mut f, st, ctx, i);
    let min_w = if i == Island::Pill && st.cfg.split() { crate::layout::NOTCH_W } else { 0.0 };
    (f.x.max(min_w).ceil(), h)
}
pub fn pill_height(st: &State, sh: &Shared) -> f32 {
    if st.pill() == Pill::Media && st.cfg.home.lyrics && !st.lyrics.1.is_empty() {
        if st.cfg.home.lyrics_view == zuno_core::config::LyricsView::Expanded && st.cfg.split() {
            return 154.0;
        }
        if let Some(line) = st.track.as_ref().and_then(|t| zuno_core::lyrics::at(&st.lyrics.1, t.now())) {
            let lh = sh.measure(line, 12.0, 600, Some(300.0)).1.ceil();
            if lh > 18.0 {
                return (PILL_H + (lh - 16.0).min(28.0)).ceil();
            }
        }
    }
    match st.toast.as_ref().filter(|_| st.pill() == Pill::Toast) {
        Some(t) => {
            let base = toast_text(sh, &t.note.title, &t.note.body).1 + 44.0;
            if toast_can_reply(st, &t.note) {
                base + if t.reply_open { 92.0 } else { 34.0 }
            } else {
                base
            }
        }
        None if st.cfg.split() && st.pill() == Pill::Idle => crate::layout::NOTCH_H,
        None => PILL_H,
    }
}
fn toast_can_reply(st: &State, n: &zuno_platform::notify::Note) -> bool {
    st.cfg.alerts.quick_reply && n.id != 0 && zuno_core::toast::is_messaging_app(&n.aumid, &n.app)
}
/// How wide a notification's words are, and how high its whole body gets.
fn toast_text(sh: &Shared, title: &str, body: &str) -> (f32, f32) {
    let one = sh.measure(title, 13.5, 600, None).0.max(sh.measure(body, 12.5, 400, None).0);
    let w = one.clamp(150.0, 330.0).ceil() + 2.0;
    // shortcut: a very long message stops at about eight lines; the home panel has the rest.
    (w, sh.measure(body, 12.5, 400, Some(w)).1.clamp(18.0, 140.0).ceil())
}
/// Colors used inside the solid black top notch, even when Light theme is active.
fn notch_palette(c: Palette) -> Palette {
    if c.dark {
        c
    } else {
        Palette {
            text: rgb(0xf6f6f8),
            dim: Color::WHITE.alpha(0.72),
            faint: Color::WHITE.alpha(0.45),
            card: Color::WHITE.alpha(0.08),
            track: Color::WHITE.alpha(0.16),
            well: Color::WHITE.alpha(0.08),
            raised: Color::WHITE.alpha(0.20),
            glow: Color::WHITE.alpha(0.08),
            line: Color::WHITE.alpha(0.12),
            good: rgb(0x4ade80),
            warn: rgb(0xfbbf24),
            bad: rgb(0xf87171),
            ..c
        }
    }
}

pub fn draw(ui: &mut Ui, i: Island) {
    let mut a = ui.p.area();
    if i == Island::Pill && ui.st.cfg.split() {
        a.cut_top(crate::layout::LIP);
    }
    let (st, ctx, h) = (ui.st, ui.ctx, a.h);
    let mac = st.cfg.general.mac_layout;
    let c = if i == Island::Pill && st.cfg.split() { notch_palette(ui.c) } else { ui.c };
    let sh = ui.p.shared();
    if let Some(whole) = whole(st, i) {
        let a = ui.p.area();
        let hit = if mac && i != Island::Pill && i != Island::Apps { a.center(a.w, (a.h - 10.0).max(26.0)) } else { a };
        let round = if st.cfg.split() && i == Island::Pill {
            11.0
        } else if mac {
            7.0
        } else {
            a.h / 2.0
        };
        let s = ui.spot(hit, &whole.0, round, whole.1);
        if st.cfg.split() && i == Island::Pill && st.pill() == Pill::Idle {
            s.glow = None;
        }
        s.alt = Act::Open(What::Menu(Menu::Bar));
        s.detail = detail(st, i);
        s.take = st.shot.map(|s| s.id).filter(|_| i == Island::Pill && st.pill() == Pill::Shot);
        // Without words on it, it says them when pointed at.
        s.tip = (i == Island::Ai && st.cfg.ai.detail == Detail::Rings).then(|| s.detail.clone());
    }
    island(&mut Flow { ui: Some(ui), sh, c, x: 0.0, top: a.y, h }, st, ctx, i);
}

/// Classic tilted 4-pane Windows perspective mark.
fn windows_logo(p: &zuno_compose::Painter, r: Rect, col: Color) {
    let (cx, cy) = (r.cx(), r.cy());
    let (x0, x1, x2, x3) = (cx - 7.0, cx - 0.8, cx + 0.8, cx + 7.0);
    p.polygon(&[(x0, cy - 5.2), (x1, cy - 6.0), (x1, cy - 0.8), (x0, cy - 0.8)], col);
    p.polygon(&[(x2, cy - 6.2), (x3, cy - 7.0), (x3, cy - 0.8), (x2, cy - 0.8)], col);
    p.polygon(&[(x0, cy + 0.8), (x1, cy + 0.8), (x1, cy + 6.0), (x0, cy + 5.2)], col);
    p.polygon(&[(x2, cy + 0.8), (x3, cy + 0.8), (x3, cy + 7.0), (x2, cy + 6.2)], col);
}

fn battery_tone(b: &zuno_platform::power::Battery, c: &Palette) -> (Color, bool, bool) {
    let low = !b.charging && (b.percent <= 20 || b.saver);
    let full = b.percent >= 100 || (b.plugged && !b.charging && b.percent >= 99);
    let yellow = if c.dark { rgb(0xfacc15) } else { rgb(0xca8a04) };
    let col = if low {
        yellow
    } else if b.charging || full {
        c.good
    } else {
        c.text
    };
    (col, low, full)
}

/// Horizontal MacBook-style battery icon showing charging bolt, full-charge plug, and yellow low state.
fn battery_vector(p: &zuno_compose::Painter, r: Rect, b: &zuno_platform::power::Battery, c: &Palette) {
    let (bw, bh) = (22.0, 11.6);
    let (bx, by) = (r.cx() - bw / 2.0 - 1.0, r.cy() - bh / 2.0);
    let (fill, low, full) = battery_tone(b, c);
    let rim = if low {
        fill
    } else if b.charging || full {
        c.good.alpha(0.9)
    } else {
        c.text.alpha(0.88)
    };
    p.stroke(rect(bx, by, bw, bh), 2.8, 1.35, rim);
    p.fill(rect(bx + bw + 0.6, r.cy() - 2.1, 1.9, 4.2), 0.9, rim);
    let inner = rect(bx + 2.2, by + 2.2, bw - 4.4, bh - 4.4);
    let pct = if full { 1.0 } else { (b.percent as f32 / 100.0).clamp(0.08, 1.0) };
    p.fill(rect(inner.x, inner.y, (inner.w * pct).max(2.4), inner.h), 1.2, fill);
    let (cx, cy) = (bx + bw / 2.0, r.cy());
    if b.charging {
        let back = rgb(0x0b0e14).alpha(0.85);
        for (dx, dy) in [(-0.7, 0.0), (0.7, 0.0), (0.0, -0.6), (0.0, 0.6)] {
            p.polygon(&[(cx + 1.2 + dx, cy - 5.2 + dy), (cx - 3.3 + dx, cy + 0.5 + dy), (cx + 0.4 + dx, cy + 0.5 + dy)], back);
            p.polygon(&[(cx - 1.2 + dx, cy + 5.2 + dy), (cx + 3.3 + dx, cy - 0.5 + dy), (cx - 0.4 + dx, cy - 0.5 + dy)], back);
        }
        p.polygon(&[(cx + 1.2, cy - 5.2), (cx - 3.3, cy + 0.5), (cx + 0.4, cy + 0.5)], Color::WHITE);
        p.polygon(&[(cx - 1.2, cy + 5.2), (cx + 3.3, cy - 0.5), (cx - 0.4, cy - 0.5)], Color::WHITE);
    } else if b.plugged {
        let back = rgb(0x0b0e14).alpha(0.82);
        // Plug body and dual prongs indicate AC connected / full charge.
        p.fill(rect(cx - 3.4, cy - 3.4, 6.8, 5.2), 1.6, back);
        p.fill(rect(cx - 2.6, cy - 2.6, 5.2, 3.8), 1.2, Color::WHITE);
        p.fill(rect(cx - 1.8, cy - 5.2, 1.2, 2.8), 0.5, Color::WHITE);
        p.fill(rect(cx + 0.6, cy - 5.2, 1.2, 2.8), 0.5, Color::WHITE);
        p.fill(rect(cx - 0.7, cy + 1.1, 1.4, 3.6), 0.6, Color::WHITE);
    }
}

/// Stacked slider-toggle glyph for Control Center.
fn control_center_icon(p: &zuno_compose::Painter, r: Rect, col: Color) {
    let (cx, cy) = (r.cx(), r.cy());
    p.fill(rect(cx - 2.0, cy - 3.9, 9.0, 1.5), 0.75, col);
    p.stroke(rect(cx - 6.8, cy - 5.4, 4.5, 4.5), 2.25, 1.35, col);
    p.fill(rect(cx - 7.0, cy + 2.4, 9.0, 1.5), 0.75, col);
    p.stroke(rect(cx + 2.3, cy + 0.9, 4.5, 4.5), 2.25, 1.35, col);
}

/// Time-of-day glyph on the left of the Mac idle notch (sunrise, sun, sunset, or moon),
/// with privacy dot when camera/mic/location is active.
fn sunrise_icon(p: &zuno_compose::Painter, r: Rect, hour: u8, in_use: &zuno_platform::privacy::InUse) {
    let (cx, cy) = (r.cx(), r.cy());
    match hour {
        5..=11 => {
            // Morning: warm sunrise half-sun above the horizon.
            let cy = cy + 2.0;
            let sun = rgb(0xfbb03b);
            p.circle(cx, cy - 1.2, 4.0, sun);
            p.fill(rect(cx - 7.5, cy - 1.0, 15.0, 8.5), 0.0, Color::BLACK);
            p.fill(rect(cx - 7.2, cy - 0.8, 14.4, 1.5), 0.75, sun);
            p.fill(rect(cx - 3.6, cy + 2.0, 7.2, 1.4), 0.7, sun.alpha(0.85));
            for (dx, dy, w, h) in [(-0.7, -8.5, 1.4, 2.4), (-5.8, -6.2, 2.0, 1.4), (3.8, -6.2, 2.0, 1.4), (-8.4, -2.5, 2.2, 1.3), (6.2, -2.5, 2.2, 1.3)] {
                p.fill(rect(cx + dx, cy + dy, w, h), 0.65, sun);
            }
        }
        12..=16 => {
            // Afternoon: bright full sun.
            let sun = rgb(0xfacc15);
            p.circle(cx, cy, 4.4, sun);
            for (dx, dy, w, h) in [
                (-0.7, -8.0, 1.4, 2.3),
                (-0.7, 5.7, 1.4, 2.3),
                (-8.0, -0.7, 2.3, 1.4),
                (5.7, -0.7, 2.3, 1.4),
                (-6.0, -6.0, 1.8, 1.4),
                (4.2, -6.0, 1.8, 1.4),
                (-6.0, 4.6, 1.8, 1.4),
                (4.2, 4.6, 1.8, 1.4),
            ] {
                p.fill(rect(cx + dx, cy + dy, w, h), 0.65, sun);
            }
        }
        17..=20 => {
            // Evening: warm orange sunset.
            let cy = cy + 2.0;
            let sun = rgb(0xf97316);
            p.circle(cx, cy - 0.5, 4.0, sun);
            p.fill(rect(cx - 7.5, cy - 0.5, 15.0, 8.5), 0.0, Color::BLACK);
            p.fill(rect(cx - 7.2, cy - 0.4, 14.4, 1.5), 0.75, sun);
            p.fill(rect(cx - 3.6, cy + 2.4, 7.2, 1.4), 0.7, sun.alpha(0.75));
        }
        _ => {
            // Night: cool crescent moon.
            p.circle(cx, cy, 5.2, rgb(0xc4b5fd));
            p.circle(cx + 2.4, cy - 1.4, 4.6, Color::BLACK);
        }
    }
    if !in_use.camera.is_empty() {
        p.circle(r.right() - 1.5, r.cy() - 5.0, 2.5, rgb(0x22c55e));
    } else if !in_use.microphone.is_empty() {
        p.circle(r.right() - 1.5, r.cy() - 5.0, 2.5, rgb(0xf59e0b));
    } else if !in_use.location.is_empty() {
        p.circle(r.right() - 1.5, r.cy() - 5.0, 2.5, rgb(0x60a5fa));
    }
}

/// Crisp monochrome cloud + sun vector icon for the Mac top menu bar weather readout.
fn mac_weather_icon(p: &zuno_compose::Painter, r: Rect, s: Sky, day: bool, col: Color) {
    let (cx, cy) = (r.cx(), r.cy());
    match s {
        Sky::Clear if day => {
            p.circle(cx, cy, 4.2, col);
        }
        Sky::Clear => {
            p.circle(cx - 1.0, cy + 0.5, 3.8, col);
            p.circle(cx + 4.6, cy - 3.8, 1.0, col);
        }
        _ => {
            if matches!(s, Sky::Partly) && day {
                p.circle(cx + 2.8, cy - 2.6, 3.0, col);
                p.fill(rect(cx + 2.2, cy - 7.3, 1.2, 1.7), 0.5, col);
                p.fill(rect(cx + 6.4, cy - 3.2, 1.7, 1.2), 0.5, col);
            }
            p.fill(rect(cx - 6.0, cy + 0.5, 11.2, 4.4), 2.2, col);
            p.circle(cx - 1.8, cy - 0.6, 3.1, col);
            p.circle(cx + 1.8, cy + 0.4, 2.4, col);
            if matches!(s, Sky::Rain | Sky::Storm) {
                p.fill(rect(cx - 3.0, cy + 5.4, 1.3, 2.2), 0.6, col.alpha(0.85));
                p.fill(rect(cx + 0.6, cy + 5.4, 1.3, 2.2), 0.6, col.alpha(0.85));
            }
        }
    }
}

fn top_menus() -> [(TopMenu, &'static str); 6] {
    [(TopMenu::File, tr("File")), (TopMenu::Edit, tr("Edit")), (TopMenu::View, tr("View")), (TopMenu::Go, tr("Go")), (TopMenu::Window, tr("Window")), (TopMenu::Help, tr("Help"))]
}

/// Cumulative widths `[core_app, +File, +Edit, ..., +Help]` from the left edge of the Mac menu bar.
pub fn menu_bar_steps(st: &State, sh: &Shared) -> Vec<f32> {
    let (_, front_name) = st.front_app();
    let w = sh.measure(&front_name, 13.5, 700, None).0.min(210.0).ceil();
    let privacy_n = [!st.in_use.microphone.is_empty(), !st.in_use.camera.is_empty(), !st.in_use.location.is_empty()].into_iter().filter(|b| *b).count() as f32;
    let mut x = 12.0 + 28.0 + 10.0 + privacy_n * 28.0 + w + 14.0 + 4.0;
    let mut steps = vec![x];
    if st.cfg.bar.show_menus {
        for (_, label) in top_menus() {
            x += sh.measure(label, 13.0, 500, None).0.ceil() + 16.0 + 2.0;
            steps.push(x);
        }
    }
    steps
}

/// Top menu bar (left side) in MacBook style: Windows mark, active app name, File/Edit/View/Go/Window/Help.
pub fn menu_bar(ui: &mut Ui) {
    let a = ui.p.area();
    let c = ui.c;
    if a.w >= ui.ctx.w - 0.5 {
        ui.p.fill(rect(0.0, a.h - 1.0, a.w, 1.0), 0.0, c.rim.alpha(0.22));
    }
    let bar_x = ((ui.ctx.w - a.w) / 2.0).round();
    let sh = ui.p.shared();
    let stop_x = (crate::layout::mac_menu_stop(ui.st, sh, ui.ctx) - bar_x).max(0.0);
    let mut x = 12.0;
    let logo_r = rect(x, (a.h - 28.0) / 2.0, 28.0, 28.0);
    // Dynamic privacy indicators right after the logo so they are never clipped by left-side widgets.
    let in_use = &ui.st.in_use;
    let mut px = logo_r.right() + 6.0;
    for (active, glyph, col, label, url) in [
        (&in_use.microphone, g::MIC, c.warn, tr("Microphone"), "ms-settings:privacy-microphone"),
        (&in_use.camera, g::CAMERA, c.good, tr("Camera"), "ms-settings:privacy-webcam"),
        (&in_use.location, g::GLOBE, c.accent, tr("Location"), "ms-settings:privacy-location"),
    ] {
        if active.is_empty() {
            continue;
        }
        let r = rect(px, (a.h - 24.0) / 2.0, 24.0, 24.0);
        ui.p.fill(r, 12.0, col.alpha(0.22));
        ui.p.icon(glyph, r, 13.0, col);
        let apps = active.iter().map(|p| std::path::Path::new(p).file_stem().and_then(|s| s.to_str()).unwrap_or(p)).collect::<Vec<_>>().join(", ");
        let s = ui.spot(r, label, 12.0, Act::Url(url.into()));
        s.detail = apps;
        px = r.right() + 4.0;
    }
    if logo_r.right() <= stop_x {
        windows_logo(ui.p, logo_r, c.text);
        let s = ui.spot(logo_r, tr("Start"), 7.0, Act::Open(What::Menu(Menu::System)));
        s.alt = Act::Toggle(What::Start);
        x = px + 4.0;
    }
    let (front_id, front_name) = ui.st.front_app();
    let avail = (stop_x - x - 14.0).max(24.0);
    let w = ui.p.measure(&front_name, 13.5, 700).min(210.0).min(avail).ceil();
    let app_r = rect(x, (a.h - 28.0) / 2.0, w + 14.0, 28.0);
    if app_r.right() <= stop_x {
        ui.text(&front_name, app_r.inset(7.0, 0.0), 13.5, 700, c.text);
        let act = Act::Open(What::Menu(match front_id {
            Some(id) => Menu::App(id),
            None => Menu::System,
        }));
        ui.spot(app_r, &front_name, 7.0, act);
        x = app_r.right() + 4.0;
    }
    if ui.st.cfg.bar.show_menus {
        for (menu, label) in top_menus() {
            let w = ui.p.measure(label, 13.0, 500).ceil();
            let r = rect(x, (a.h - 28.0) / 2.0, w + 16.0, 28.0);
            if r.right() > stop_x {
                break;
            }
            ui.text(label, r.inset(8.0, 0.0), 13.0, 500, c.text);
            ui.spot(r, label, 7.0, Act::Open(What::Menu(Menu::Top(menu))));
            x = r.right() + 2.0;
        }
    }
}

/// What an island says, in words.
fn detail(st: &State, i: Island) -> String {
    let s = &st.stats;
    match i {
        Island::Memory if s.mem_total > 0 => format!("{}, {}", percent(s.mem_used as f32 / s.mem_total as f32), bytes(s.mem_used)),
        Island::Cpu => percent(s.cpu),
        Island::Disk => s.disks.first().map_or(String::new(), |d| match st.cfg.bar.disk {
            DiskShows::Free => format!("{}: {} {}", d.letter, bytes(d.free), tr("free")),
            DiskShows::Activity => format!("{}: {} {}", d.letter, percent(d.busy), tr("active")),
        }),
        Island::Network => format!("{} {}, {} {}", tr("Download"), speed(s.down), tr("Upload"), speed(s.up)),
        Island::Ai => {
            let all: Vec<_> = on_bar(st).map(|(p, w)| format!("{} {}", p.name, percent(st.cfg.ai.shown(w.used / 100.0)))).collect();
            let what = if st.cfg.ai.count == Count::Left && !all.is_empty() { format!("{} ", tr("Left:")) } else { String::new() };
            what + &all.join(", ")
        }
        Island::ScreenTime => span(st.screen.total(Date::of(st.now))),
        _ => String::new(),
    }
}

/// Islands that are one big button: what they are called and what they open.
fn whole(st: &State, i: Island) -> Option<(String, Act)> {
    let w = |s: &'static str| Some((tr(s).to_string(), Act::Toggle(What::Widget(i))));
    match i {
        Island::Pill => Some(match st.pill() {
            Pill::Toast => {
                let t = st.toast.as_ref()?;
                (
                    format!("{}: {}. {}", t.note.app, t.note.title, t.note.body),
                    match &t.to {
                        To::Sender => Act::NoteOpen(t.note.id),
                        To::Update => Act::Open(What::Update),
                    },
                )
            }
            Pill::Shot => (tr("Screenshot").into(), Act::Open(What::Shot)),
            Pill::Code => (format!("{}: {}", tr("Copy"), st.code.as_ref()?.digits), Act::CopyCode),
            Pill::Media => (st.track.as_ref().map(|t| format!("{} – {}", t.title, t.artist))?, Act::Toggle(What::Home)),
            _ => (tr("Home").to_string(), Act::Toggle(What::Home)),
        }),
        Island::Memory => w("Memory"),
        Island::Cpu => w("Processor"),
        Island::Disk => w("Disks"),
        Island::Network => w("Network"),
        Island::Ai => w("AI limits"),
        Island::Github => w("GitHub"),
        Island::Currency => w("Currency"),
        Island::Notes => w("Notes"),
        Island::ScreenTime => w("Screen time"),
        Island::Wallpaper => w("Wallpaper"),
        Island::Status | Island::Apps | Island::Tray => None,
    }
}

/// The account's limit over more time than the shortest, such as the week beside five hours. Accounts
/// differ: some have only one.
fn longer(p: &zuno_core::usage::Plan, now: i64) -> Option<zuno_core::usage::Window> {
    let whole = || p.windows.iter().filter(|w| w.label.is_empty());
    let least = whole().map(|w| w.length).min()?;
    whole().filter(|w| w.length > least).max_by_key(|w| w.length).map(|w| w.current(now))
}

/// The AI accounts on the bar, each with the limit that stands for it.
fn on_bar(st: &State) -> impl Iterator<Item = (&zuno_core::usage::Plan, zuno_core::usage::Window)> {
    let seats = zuno_core::usage::seats(&st.cfg.ai, &st.accounts);
    st.accounts.iter().zip(seats).filter(|x| x.1 == zuno_core::config::Seat::Bar).filter_map(|(p, _)| Some((p, p.main(st.cfg.ai.number, utc(st))?)))
}

pub fn percent(v: f32) -> String {
    format!("{}%", (v.clamp(0.0, 1.0) * 100.0).round() as u32)
}
pub fn load_color(c: &Palette, v: f32) -> Color {
    if v > 0.92 {
        c.bad
    } else if v > 0.8 {
        c.warn
    } else {
        c.accent
    }
}
/// The empty part next to it. That is all there is to see of a limit with nothing left, so it has to say so.
pub fn load_track(c: &Palette, v: f32) -> Color {
    if v > 0.8 {
        load_color(c, v).alpha(0.3)
    } else {
        c.track
    }
}
/// How far a limit is used, in words.
pub fn limit(ai: &Ai, used: f32) -> String {
    let p = percent(ai.shown(used / 100.0));
    match ai.count {
        Count::Left => tr("{} left").replace("{}", &p),
        Count::Used => p,
    }
}
pub fn speed(v: f64) -> String {
    format!("{}/s", bytes(v as u64))
}
/// The same, or in bits a second.
pub fn rate(v: f64, bits: bool) -> String {
    let b = v * 8.0;
    match bits {
        false => speed(v),
        true if b >= 1e9 => format!("{:.2} Gbit/s", b / 1e9),
        true if b >= 1e6 => format!("{:.1} Mbit/s", b / 1e6),
        true => format!("{:.0} kbit/s", b / 1e3),
    }
}

fn gauge(f: &mut Flow, v: f32, glyph: char, mac: bool) {
    let c = f.c;
    let (w, rad, gsz) = if mac { (20.0, 9.0, 9.0) } else { (24.0, 11.0, 10.0) };
    f.add(w, |ui, r| {
        ui.p.ring(r.cx(), r.cy(), rad, 2.2, v, load_color(&c, v), c.track);
        ui.p.icon(glyph, r, gsz, c.dim);
    });
}

/// Whose limit a ring is about.
fn face(ui: &mut Ui, maker: &str, r: Rect) {
    match crate::icons::maker(maker) {
        Some(b) => ui.p.image(&b, r, 0.0, 1.0),
        None => crate::ui::letter(ui.p, &ui.c, maker, r),
    }
}

pub fn sky_glyph(s: Sky, day: bool) -> &'static str {
    match s {
        Sky::Clear if day => "☀️",
        Sky::Clear => "🌙",
        Sky::Partly if day => "⛅",
        Sky::Partly | Sky::Cloudy => "☁️",
        Sky::Fog => "🌫️",
        Sky::Rain => "🌧️",
        Sky::Snow => "🌨️",
        Sky::Storm => "⛈️",
    }
}
pub fn degrees(st: &State, t: f32) -> String {
    let t = if st.cfg.weather.units == zuno_core::config::Units::Fahrenheit { t * 1.8 + 32.0 } else { t };
    format!("{}°", t.round() as i32)
}
pub fn net_glyph(st: &State) -> char {
    let n = &st.net;
    if n.name.is_empty() {
        g::OFFLINE
    } else if n.wireless {
        g::WIFI[n.bars.min(4) as usize]
    } else {
        g::ETHERNET
    }
}
pub fn volume_glyph(st: &State) -> char {
    let s = &st.sound;
    match (s.volume * 100.0) as u32 {
        _ if s.muted => g::MUTE,
        0 => g::VOLUME[0],
        1..=33 => g::VOLUME[1],
        34..=66 => g::VOLUME[2],
        _ => g::VOLUME[3],
    }
}
pub fn battery_glyph(b: &zuno_platform::power::Battery) -> char {
    let i = (b.percent as usize + 5) / 10;
    if b.plugged {
        g::CHARGING[i.min(10)]
    } else {
        g::BATTERY[i.min(10)]
    }
}

fn pinned_tray(st: &State) -> impl Iterator<Item = usize> + '_ {
    st.cfg.bar.tray_pins.iter().filter_map(|key| st.tray.iter().position(|t| t.available() && t.pin_key == *key))
}

fn tray(f: &mut Flow, st: &State, ctx: Ctx) {
    let pins: Vec<_> = pinned_tray(st).collect();
    if pins.is_empty() {
        return;
    }
    let mac = st.cfg.general.mac_layout;
    let slot = if mac { 26.0 } else { 32.0 };
    let icon = if mac { 24.0 } else { 32.0 };
    let slots = ((ctx.w * 0.18 / slot) as usize).max(2);
    let visible = if pins.len() > slots { slots - 1 } else { pins.len() };
    f.gap(if mac { 3.0 } else { 5.0 });
    for &i in &pins[..visible] {
        f.add(slot, |ui, r| super::quick::tray_icon(ui, i, r.center(icon, icon)));
    }
    if visible < pins.len() {
        f.add(32.0, |ui, r| {
            let q = r.center(32.0, if mac { 26.0 } else { 32.0 });
            ui.center(&format!("+{}", pins.len() - visible), q, 12.0, 600, ui.c.dim);
            ui.spot(q, tr("In the background"), if mac { 7.0 } else { 11.0 }, Act::Open(What::Quick(Quick::Main)));
        });
    }
    f.gap(if mac { 3.0 } else { 5.0 });
}

fn island(f: &mut Flow, st: &State, ctx: Ctx, i: Island) {
    let c = f.c;
    let day = Date::of(st.now);
    match i {
        Island::Pill => {
            pill(f, st);
            side_shot(f, st);
            // The charge ring sits on the right of the notch/pill unless the alert shows its own ring,
            // a toast notification is displayed, or the split expanded lyrics card is open.
            let expanded_lyrics = st.pill() == Pill::Media && st.cfg.home.lyrics && !st.lyrics.1.is_empty() && st.cfg.home.lyrics_view == zuno_core::config::LyricsView::Expanded && st.cfg.split();
            if let Some(b) = st.battery.filter(|_| st.cfg.alerts.battery_ring && st.pill() != Pill::Device && st.pill() != Pill::Toast && !expanded_lyrics) {
                battery_ring(f, &b);
                f.gap(if st.cfg.split() { 10.0 } else { 12.0 });
            }
            return;
        }
        Island::Apps => return apps(f, st, ctx),
        Island::Tray => return tray(f, st, ctx),
        Island::Status if st.cfg.general.mac_layout => {
            let icon_btn = |f: &mut Flow, w: f32, label: &str, detail: String, act: Act, draw: &mut dyn FnMut(&mut Ui, Rect)| {
                f.add(w, |ui, r| {
                    let hit = r.center(w, (r.h - 10.0).max(26.0));
                    draw(ui, hit);
                    let s = ui.spot(hit, label, 7.0, act);
                    s.alt = Act::Open(What::Menu(Menu::Bar));
                    s.detail = detail;
                });
            };
            f.gap(4.0);
            if !st.in_use.microphone.is_empty() {
                let apps = st.in_use.microphone.iter().map(|p| std::path::Path::new(p).file_stem().and_then(|s| s.to_str()).unwrap_or(p)).collect::<Vec<_>>().join(", ");
                icon_btn(f, 22.0, tr("Microphone"), apps, Act::Url("ms-settings:privacy-microphone".into()), &mut |ui, hit| {
                    ui.p.icon(g::MIC, hit, 13.0, c.warn);
                });
                f.gap(2.0);
            }
            if !st.in_use.camera.is_empty() {
                let apps = st.in_use.camera.iter().map(|p| std::path::Path::new(p).file_stem().and_then(|s| s.to_str()).unwrap_or(p)).collect::<Vec<_>>().join(", ");
                icon_btn(f, 22.0, tr("Camera"), apps, Act::Url("ms-settings:privacy-webcam".into()), &mut |ui, hit| {
                    ui.p.icon(g::CAMERA, hit, 13.0, c.good);
                });
                f.gap(2.0);
            }
            if !st.in_use.location.is_empty() {
                let apps = st.in_use.location.iter().map(|p| std::path::Path::new(p).file_stem().and_then(|s| s.to_str()).unwrap_or(p)).collect::<Vec<_>>().join(", ");
                icon_btn(f, 22.0, tr("Location"), apps, Act::Url("ms-settings:privacy-location".into()), &mut |ui, hit| {
                    ui.p.icon(g::GLOBE, hit, 13.0, c.accent);
                });
                f.gap(2.0);
            }
            if let Some(w) = &st.weather {
                let unit = if st.cfg.weather.units == zuno_core::config::Units::Fahrenheit { "F" } else { "C" };
                let label = format!("{}{unit}", degrees(st, w.temp));
                let text_w = f.sh.measure(&label, 12.5, 500, None).0.ceil();
                let btn_w = 18.0 + 4.0 + text_w + 10.0;
                icon_btn(f, btn_w, tr("Weather"), label.clone(), Act::Toggle(What::Weather), &mut |ui, hit| {
                    let gx = hit.x + 5.0;
                    mac_weather_icon(ui.p, rect(gx, hit.y, 16.0, hit.h), w.sky, w.day, c.text);
                    ui.text(&label, rect(gx + 20.0, hit.y, text_w + 2.0, hit.h), 12.5, 500, c.text);
                });
                f.gap(2.0);
            }
            if let Some(b) = st.battery {
                let (tone, low, full) = battery_tone(&b, &c);
                let pct_col = if low { tone } else { c.text };
                let pct_txt = format!("{}%", b.percent);
                let pct_w = f.sh.measure(&pct_txt, 12.5, 500, None).0.max(f.sh.measure("88%", 12.5, 500, None).0).ceil();
                let btn_w = pct_w + 4.0 + 26.0 + 8.0;
                let state_txt = if b.charging {
                    format!("{pct_txt} · {}", tr("Charging"))
                } else if full && b.plugged {
                    format!("{pct_txt} · {}", tr("Full charge"))
                } else if low {
                    format!("{pct_txt} · {}", tr("Low battery"))
                } else {
                    pct_txt.clone()
                };
                icon_btn(f, btn_w, tr("Battery"), state_txt, Act::Toggle(What::Quick(Quick::Power)), &mut |ui, hit| {
                    let tx = hit.x + 4.0;
                    ui.right(&pct_txt, rect(tx, hit.y, pct_w, hit.h), 12.5, 500, pct_col);
                    battery_vector(ui.p, rect(tx + pct_w + 4.0, hit.y, 26.0, hit.h), &b, &c);
                });
                f.gap(2.0);
            }
            if let Some(bt_on) = st.net.bluetooth {
                let connected = st.net.devices.iter().find(|d| d.connected);
                let (glyph, col, detail) = match connected {
                    Some(d) => {
                        let bat = d.battery.map(|b| format!(" ({b}%)")).unwrap_or_default();
                        (g::gear(d.gear), c.accent, format!("{} · {}{bat}", d.name, tr("Connected")))
                    }
                    None if bt_on => (g::BLUETOOTH, c.text, format!("Bluetooth · {}", tr("On"))),
                    None => (g::BLUETOOTH, c.dim.alpha(0.5), format!("Bluetooth · {}", tr("Off"))),
                };
                icon_btn(f, 24.0, "Bluetooth", detail, Act::Toggle(What::Quick(Quick::Bluetooth)), &mut |ui, r| {
                    ui.p.icon(glyph, r, 14.0, col);
                });
                f.gap(2.0);
            }
            let net_name = if st.net.name.is_empty() { tr("Not connected").to_string() } else { st.net.name.clone() };
            icon_btn(f, 26.0, "Wi-Fi", net_name, Act::Toggle(What::Quick(Quick::Wifi)), &mut |ui, r| {
                ui.p.icon(net_glyph(st), r, 14.5, if st.net.online { c.text } else { c.dim });
            });
            f.gap(2.0);
            icon_btn(f, 26.0, tr("Sound"), percent(st.sound.volume), Act::Toggle(What::Quick(Quick::Sound)), &mut |ui, r| {
                ui.p.icon(volume_glyph(st), r, 14.5, if st.sound.muted { c.dim } else { c.text });
            });
            f.gap(2.0);
            icon_btn(f, 26.0, tr("Control Center"), String::new(), Act::Toggle(What::Quick(Quick::Main)), &mut |ui, r| {
                control_center_icon(ui.p, r, c.text);
            });
            f.gap(2.0);
            icon_btn(f, 26.0, tr("Search"), String::new(), Act::Toggle(What::Start), &mut |ui, r| {
                ui.p.icon(g::SEARCH, r, 13.5, c.text);
            });
            f.gap(4.0);
            let date_text = format!("{} {} {}  {}", weekday_short(day.weekday()), month_short(day.m), day.d, st.clock(minutes(st.now)));
            let like = format!("{} {} 28  {}", weekday_short(2), month_short(12), st.clock(if st.h24() { 20 * 60 } else { 12 * 60 + 59 }));
            let w = f.sh.measure(&date_text, 13.0, 500, None).0.max(f.sh.measure(&like, 13.0, 500, None).0).ceil() + 12.0;
            let detail = zuno_core::i18n::long_date(day) + ", " + &st.clock(minutes(st.now));
            f.add(w, |ui, r| {
                let hit = r.center(w, (r.h - 10.0).max(26.0));
                ui.center(&date_text, hit, 13.0, 500, c.text);
                let s = ui.spot(hit, tr("Home"), 7.0, Act::Toggle(What::Home));
                s.alt = Act::Open(What::Menu(Menu::Bar));
                s.detail = detail;
            });
            f.gap(8.0);
            return;
        }
        Island::Status => {
            f.gap(6.0);
            let chunk = |f: &mut Flow, label: &str, detail: String, act: Act, draw: &mut dyn FnMut(&mut Flow)| {
                let from = f.x;
                // The clickable area goes under what is drawn, so reserve it first.
                f.gap(9.0);
                draw(f);
                f.gap(9.0);
                let r = rect(from, f.top + 4.0, f.x - from, f.h - 8.0);
                if let Some(ui) = &mut f.ui {
                    let s = ui.spot(r, label, 16.0, act);
                    s.alt = Act::Open(What::Menu(Menu::Bar));
                    s.detail = detail;
                }
            };
            if let Some(w) = &st.weather {
                chunk(f, tr("Weather"), degrees(st, w.temp), Act::Toggle(What::Weather), &mut |f| {
                    f.text(sky_glyph(w.sky, w.day), 14.0, 400, c.text);
                    f.gap(5.0);
                    f.text(&degrees(st, w.temp), 13.0, 600, c.text);
                });
            }
            let now = format!("{}, {}", if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name }, percent(st.sound.volume));
            chunk(f, tr("Quick settings"), now, Act::Toggle(What::Quick(Quick::Main)), &mut |f| {
                if !st.in_use.microphone.is_empty() {
                    f.icon(g::MIC, 13.0, c.warn);
                    f.gap(7.0);
                }
                if !st.in_use.camera.is_empty() {
                    f.icon(g::CAMERA, 13.0, c.good);
                    f.gap(7.0);
                }
                if let Some(bt_on) = st.net.bluetooth {
                    if let Some(d) = st.net.devices.iter().find(|d| d.connected) {
                        f.icon(g::gear(d.gear), 14.5, c.accent);
                        f.gap(7.0);
                    } else if bt_on {
                        f.icon(g::BLUETOOTH, 14.0, c.text);
                        f.gap(7.0);
                    }
                }
                f.icon(net_glyph(st), 15.0, if st.net.online { c.text } else { c.dim });
                f.gap(8.0);
                f.icon(volume_glyph(st), 15.0, if st.sound.muted { c.dim } else { c.text });
                if let Some(b) = &st.battery {
                    let (tone, low, _) = battery_tone(b, &c);
                    f.gap(8.0);
                    f.icon(battery_glyph(b), 17.0, if low { tone } else { c.text });
                    f.gap(3.0);
                    f.sized(&format!("{}%", b.percent), "88%", 12.5, 400, if low { tone } else { c.dim });
                }
            });
            let now = zuno_core::i18n::long_date(day) + ", " + &st.clock(minutes(st.now));
            chunk(f, tr("Home"), now, Act::Toggle(What::Home), &mut |f| {
                f.text(&format!("{} {}", weekday_short(day.weekday()), day.d), 13.0, 400, c.dim);
                f.gap(7.0);
                f.sized(&st.clock(minutes(st.now)), &st.clock(20 * 60), 13.5, 600, c.text);
            });
            f.gap(6.0);
            return;
        }
        _ => {}
    }
    let mac = st.cfg.general.mac_layout;
    f.gap(if mac { 6.0 } else { 10.0 });
    match i {
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            gauge(f, v, g::MEMORY, mac);
            f.gap(if mac { 4.0 } else { 8.0 });
            f.sized(&percent(v), "88%", if mac { 12.5 } else { 13.0 }, 600, c.text);
            if !mac {
                f.gap(6.0);
                f.sized(&bytes(s.mem_used), &bytes(s.mem_total), 12.5, 400, c.dim);
            }
        }
        Island::Cpu => {
            let v = st.stats.cpu;
            f.icon(g::CPU, if mac { 13.5 } else { 15.0 }, c.dim);
            f.gap(if mac { 4.0 } else { 7.0 });
            f.sized(&percent(v), "88%", if mac { 12.5 } else { 13.0 }, 600, c.text);
            f.gap(if mac { 4.0 } else { 8.0 });
            f.add(if mac { 28.0 } else { 52.0 }, |ui, r| {
                let mut h: Vec<f32> = st.cpu.iter().copied().collect();
                while h.len() < 30 {
                    h.insert(0, 0.0);
                }
                let ch = if mac { r.center(r.w, 16.0) } else { rect(r.x, 11.0, r.w, r.h - 22.0) };
                ui.p.chart(ch, &h[h.len() - 30..], 1.6, load_color(&c, v), true);
            });
        }
        Island::Disk => {
            let d = st.stats.disks.first().cloned().unwrap_or_default();
            match st.cfg.bar.disk {
                DiskShows::Free => {
                    let v = if d.total > 0 { 1.0 - d.free as f32 / d.total as f32 } else { 0.0 };
                    gauge(f, v, g::DISK, mac);
                    f.gap(if mac { 4.0 } else { 8.0 });
                    f.text(&bytes(d.free), if mac { 12.5 } else { 13.0 }, 600, c.text);
                    if !mac {
                        f.gap(5.0);
                        f.text(tr("free"), 12.5, 400, c.dim);
                    }
                }
                DiskShows::Activity => {
                    gauge(f, d.busy, g::DISK, mac);
                    f.gap(if mac { 4.0 } else { 8.0 });
                    f.sized(&percent(d.busy), "88%", if mac { 12.5 } else { 13.0 }, 600, c.text);
                }
            }
        }
        Island::Network => {
            for (glyph, v) in [('↓', st.stats.down), ('↑', st.stats.up)] {
                f.text(&glyph.to_string(), if mac { 11.5 } else { 13.0 }, 600, c.accent);
                f.gap(if mac { 2.5 } else { 4.0 });
                let like = match (st.cfg.bar.net_bits, mac) {
                    (true, true) => "88 Mbit/s",
                    (true, false) => "888.8 Mbit/s",
                    (false, true) => "88 MB/s",
                    (false, false) => "88.8 MB/s",
                };
                f.sized(&rate(v, st.cfg.bar.net_bits), like, if mac { 11.5 } else { 12.5 }, 400, c.text);
                f.gap(if glyph == '↓' {
                    if mac {
                        5.0
                    } else {
                        8.0
                    }
                } else {
                    0.0
                });
            }
        }
        Island::Ai => {
            let mut any = false;
            let cfg = &st.cfg.ai;
            if cfg.detail == Detail::Rings && on_bar(st).next().is_some() {
                let (pad, slot, r1, r2, s_one, s_two) = if mac { (6.0, 22.0, 10.0, 7.4, 12.0, 9.0) } else { ((f.h - 24.0) / 2.0, 28.0, 13.0, 9.6, 15.0, 11.0) };
                f.x = pad;
                for (i, (p, w)) in on_bar(st).take(3).enumerate() {
                    f.gap(if i > 0 {
                        if mac {
                            4.0
                        } else {
                            6.0
                        }
                    } else {
                        0.0
                    });
                    f.add(slot, |ui, r| {
                        // With two limits the outer ring is the short one.
                        let second = longer(p, utc(st));
                        let short = second.as_ref().and_then(|_| p.windows.iter().filter(|w| w.label.is_empty()).min_by_key(|w| w.length).map(|w| w.current(utc(st))));
                        let v = short.as_ref().map_or(w.used, |s| s.used) / 100.0;
                        ui.p.ring(r.cx(), r.cy(), r1, 2.2, cfg.shown(v), if v > 0.8 { load_color(&c, v) } else { c.accent }, load_track(&c, v));
                        // An account with a longer limit too has it as a second ring inside.
                        if let Some(l) = &second {
                            let v = l.used / 100.0;
                            ui.p.ring(r.cx(), r.cy(), r2, 1.9, cfg.shown(v), if v > 0.8 { load_color(&c, v) } else { c.good }, load_track(&c, v));
                        }
                        let s = if second.is_some() { s_two } else { s_one };
                        face(ui, &p.maker, rect(r.cx() - s / 2.0, r.cy() - s / 2.0, s, s));
                    });
                }
                f.x += pad;
                return;
            }
            for (p, w) in on_bar(st) {
                let v = w.used / 100.0;
                let shown = cfg.shown(v);
                f.gap(if any {
                    if mac {
                        8.0
                    } else {
                        12.0
                    }
                } else {
                    0.0
                });
                any = true;
                f.add(if mac { 22.0 } else { 26.0 }, |ui, r| {
                    let (rad, s) = if mac { (9.5, 11.0) } else { (12.0, 14.0) };
                    ui.p.ring(r.cx(), r.cy(), rad, 2.2, shown, load_color(&c, v), load_track(&c, v));
                    face(ui, &p.maker, rect(r.cx() - s / 2.0, r.cy() - s / 2.0, s, s));
                });
                f.gap(if mac { 5.0 } else { 7.0 });
                if cfg.detail == Detail::Names {
                    f.text(&p.name, if mac { 12.0 } else { 12.5 }, 400, c.dim);
                    f.gap(4.0);
                }
                f.sized(&percent(shown), "88%", if mac { 12.5 } else { 13.0 }, 600, c.text);
            }
            if !any {
                f.icon(g::BOLT, if mac { 13.0 } else { 14.0 }, c.dim);
                f.gap(if mac { 5.0 } else { 7.0 });
                f.text(tr("AI limits"), 12.5, 400, c.dim);
            }
        }
        Island::Github => {
            let today = st.github.iter().find(|d| d.0 == day).map_or(0, |d| d.2);
            f.icon(g::CODE, if mac { 13.0 } else { 14.0 }, c.dim);
            f.gap(if mac { 4.0 } else { 8.0 });
            f.text(&today.to_string(), if mac { 12.5 } else { 13.0 }, 600, c.text);
            if !mac {
                f.gap(5.0);
                f.text(tr("today"), 12.5, 400, c.dim);
            }
            f.gap(if mac { 5.0 } else { 9.0 });
            let (sq, sg, rad) = if mac { (7.0, 1.5, 2.0) } else { (10.0, 3.0, 3.0) };
            for i in (0..7).rev() {
                let level = st.github.iter().find(|d| d.0 == day.add(-i)).map_or(0, |d| d.1);
                f.add(sq, |ui, r| ui.p.fill(r.center(sq, sq), rad, level_color(&c, level)));
                f.gap(if i > 0 { sg } else { 0.0 });
            }
        }
        Island::Currency => {
            let from = st.cfg.feeds.currency_from.to_ascii_uppercase();
            let to = st.cfg.feeds.currency_to.to_ascii_uppercase();
            let rate = st.currency.as_ref().and_then(|r| r.rates.get(&st.cfg.feeds.currency_to.to_ascii_lowercase()).copied());
            let val = match rate {
                Some(n) if n >= 100.0 => format!("{n:.1}"),
                Some(n) if n >= 1.0 => format!("{n:.2}"),
                Some(n) => format!("{n:.4}"),
                None => "—".into(),
            };
            if mac && from == "USD" {
                f.text(&format!("{to} {val}"), 12.5, 500, c.text);
            } else {
                f.text(&format!("{from}→{to}"), if mac { 11.5 } else { 12.0 }, 500, c.dim);
                f.gap(if mac { 4.0 } else { 6.0 });
                f.text(&val, if mac { 12.5 } else { 13.0 }, 600, c.text);
            }
        }
        Island::Notes => {
            let count = zuno_core::notes::load(&zuno_platform::util::notes_dir()).len();
            f.icon(g::EDIT, if mac { 13.0 } else { 14.0 }, c.dim);
            f.gap(if mac { 4.0 } else { 6.0 });
            f.text(&count.to_string(), if mac { 12.5 } else { 13.0 }, 600, c.text);
        }
        Island::ScreenTime => {
            let (max_apps, sz, gap) = if mac { (2, 17.0, 2.0) } else { (3, 20.0, 3.0) };
            for (id, _) in st.screen.top(day, max_apps) {
                f.add(sz, |ui, r| ui.picture(&IconRef::App(id), r.center(sz, sz)));
                f.gap(gap);
            }
            f.gap(if mac { 2.0 } else { 5.0 });
            f.text(&span(st.screen.total(day)), if mac { 12.5 } else { 13.0 }, 600, c.text);
        }
        Island::Wallpaper => {
            f.x = 4.0;
            let (w, h, rad) = if mac { (42.0, 24.0, 6.0) } else { (74.0, f.h - 10.0, (f.h - 10.0) / 2.0) };
            f.add(w, |ui, r| {
                let r = r.center(w, h);
                match &st.wallpaper {
                    Some(b) => ui.p.image(b, r, rad, 1.0),
                    None => ui.p.fill(r, rad, c.track),
                }
            });
            f.gap(4.0);
            return;
        }
        _ => {}
    }
    f.gap(if mac { 6.0 } else { 14.0 });
}

/// Seconds since 1970 in UTC; the state keeps local time.
pub fn utc(_: &State) -> i64 {
    zuno_platform::util::now()
}
pub fn level_color(c: &Palette, level: u8) -> Color {
    match level {
        0 => c.track,
        n => c.accent.alpha([0.35, 0.55, 0.78, 1.0][(n as usize - 1).min(3)]),
    }
}

fn apps(f: &mut Flow, st: &State, ctx: Ctx) {
    let c = f.c;
    let k = dock(st);
    let (icon, slot) = (st.cfg.bar.icon_size * k, slot(st));
    f.gap(5.0);
    f.add(slot, |ui, r| {
        let a = r.center(36.0 * k, 32.0 * k);
        ui.out.sprites.push(Sprite { key: START.into(), r: a.center(icon, icon), draw: Drawn::Mark, magnify: true });
        let s = ui.spot(a, tr("Start"), 11.0, Act::Toggle(What::Start));
        s.alt = Act::Open(What::Menu(Menu::Power));
        s.pic = Some(START.into());
    });
    let tasks = st.tasks_on(ctx.monitor);
    let n = tasks.len().min(ctx.apps);
    for t in &tasks[..n] {
        f.add(slot, |ui, r| {
            let name = st.app_name(&t.id);
            let on = t.windows.contains(&st.active);
            let alert = st.alert(t);
            let open = if t.windows.is_empty() { String::new() } else { format!(", {}", plural(t.windows.len() as u64, "window", "windows", ["okno", "okna", "okien"])) };
            let s = ui.spot(r.center(38.0 * k, 34.0 * k), &format!("{name}{open}"), 11.0, Act::App(t.id.clone()));
            s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
            s.tip = Some(name.clone());
            s.drag = Some(t.id.clone());
            s.pic = s.drag.clone();
            let icon = rect(r.cx() - icon / 2.0, r.cy() - icon / 2.0 - 1.0, icon, icon);
            let key = st.cfg.bar.icons.get(&t.id).unwrap_or(&t.id);
            let draw = match ui.st.icon(key) {
                Some(b) => Drawn::Icon(b, 1.0),
                None => Drawn::Letter(name),
            };
            ui.out.sprites.push(Sprite { key: t.id.clone(), r: icon, draw, magnify: true });
            if !t.windows.is_empty() {
                let w = if on {
                    16.0
                } else if t.windows.len() > 1 {
                    9.0
                } else {
                    4.0
                };
                let col = if alert {
                    c.warn
                } else if on {
                    c.accent
                } else {
                    c.faint
                };
                ui.out.sprites.push(Sprite { key: format!("dot:{}", t.id), r: rect(r.cx() - w / 2.0, r.bottom() - 6.0, w, 3.4), draw: Drawn::Dot(col), magnify: false });
            }
        });
    }
    if n < tasks.len() {
        f.add(slot, |ui, r| {
            let alert = tasks[n..].iter().any(|t| st.alert(t));
            ui.p.icon(g::MORE, r, 16.0, if alert { c.warn } else { c.dim });
            ui.spot(r.center(36.0 * k, 32.0 * k), tr("More apps"), 11.0, Act::Toggle(What::Widget(Island::Apps)));
        });
    }
    f.gap(5.0);
}

pub fn greeting(st: &State) -> String {
    let hello = match minutes(st.now) / 60 {
        5..=11 => tr("Good morning"),
        12..=17 => tr("Good afternoon"),
        18..=22 => tr("Good evening"),
        _ => tr("Good night"),
    };
    let name = if st.cfg.general.name.is_empty() { st.user.split(' ').next().unwrap_or("") } else { &st.cfg.general.name };
    if name.is_empty() {
        hello.into()
    } else {
        format!("{hello}, {name}")
    }
}
/// The colour of the album cover, if that is wanted and there is one.
pub fn music_color(st: &State) -> Color {
    st.cover.as_ref().and_then(|c| c.2).filter(|_| st.cfg.look.album_colour).unwrap_or(st.pal.accent)
}

/// Where the picture of a screenshot sits in the pill.
pub fn shot_place(st: &State) -> Option<Rect> {
    let p = st.stash.get(st.shot?.id)?.picture?;
    let w = (SHOT_H * p.w as f32 / p.h.max(1) as f32).clamp(SHOT_H, 64.0).round();
    let lip = if st.cfg.split() { crate::layout::LIP } else { 0.0 };
    Some(rect(SHOT_GAP, lip + (PILL_H - SHOT_H) / 2.0, w, SHOT_H))
}

fn percent_ring(f: &mut Flow, percent: u8) {
    let c = f.c;
    f.add(30.0, |ui, r| {
        let v = percent as f32 / 100.0;
        let yellow = if c.dark { rgb(0xfacc15) } else { rgb(0xca8a04) };
        ui.p.ring(r.cx(), r.cy(), 13.0, 2.4, v, if percent <= 20 { yellow } else { c.good }, c.track);
        ui.center(&percent.to_string(), r.center(26.0, 14.0), 10.0, 600, c.text);
    });
}

fn battery_ring(f: &mut Flow, b: &zuno_platform::power::Battery) {
    let c = f.c;
    let (tone, low, _) = battery_tone(b, &c);
    let col = if low { tone } else { c.good };
    let sym = b.charging || b.plugged;
    f.add(if sym { 42.0 } else { 30.0 }, |ui, r| {
        let v = b.percent as f32 / 100.0;
        let cx = r.x + 15.0;
        ui.p.ring(cx, r.cy(), 13.0, 2.4, v, col, c.track);
        ui.center(&b.percent.to_string(), rect(cx - 13.0, r.cy() - 7.0, 26.0, 14.0), 10.0, 600, if low { col } else { c.text });
        if b.charging {
            ui.p.icon(g::BOLT, rect(cx + 12.0, r.cy() - 7.0, 14.0, 14.0), 11.0, col);
        } else if b.plugged {
            ui.p.icon(g::PLUG, rect(cx + 12.0, r.cy() - 7.0, 14.0, 14.0), 10.5, col);
        }
    });
}

/// A screenshot that found the pill busy waits at its right end, to be dragged from there.
fn side_shot(f: &mut Flow, st: &State) {
    let Some(s) = st.shot.filter(|s| s.until > std::time::Instant::now() && st.pill() != Pill::Shot) else { return };
    let Some(item) = st.stash.get(s.id) else { return };
    let c = f.c;
    f.add(34.0, |ui, r| {
        let r = rect(r.x, r.cy() - 15.0, 30.0, 30.0);
        match item.face().and_then(|p| st.icon(&format!("{}{p}", crate::icons::BIG))) {
            Some(b) => ui.p.image(&b, r, 8.0, 1.0),
            None => ui.p.icon(g::DOWNLOAD, r, 16.0, c.accent),
        }
        ui.spot(r, tr("Screenshot"), 8.0, Act::Open(What::Shot)).take = Some(s.id);
    });
    f.gap(8.0);
}

fn pill(f: &mut Flow, st: &State) {
    let c = f.c;
    match st.pill() {
        Pill::Idle if st.cfg.split() => {
            f.gap(14.0);
            f.add(20.0, |ui, r| sunrise_icon(ui.p, r, (minutes(st.now) / 60) as u8, &st.in_use));
            f.gap(10.0);
            f.text(&greeting(st), 13.5, 600, c.text);
            f.gap(if st.battery.is_some() && st.cfg.alerts.battery_ring { 12.0 } else { 14.0 });
        }
        Pill::Idle => {
            f.gap(18.0);
            f.add(8.0, |ui, r| ui.p.circle(r.cx(), r.cy(), 3.5, c.accent));
            f.gap(9.0);
            f.text(&greeting(st), 13.5, 600, c.text);
            f.gap(20.0);
        }
        Pill::Brightness => {
            let pct = st.screens.first().map_or(0, |s| (s.level * 100.0).round() as u32);
            f.gap(16.0);
            f.icon(g::SUN, 16.0, c.text);
            f.gap(12.0);
            f.add(130.0, |ui, r| {
                let b = rect(r.x, r.cy() - 3.0, r.w, 6.0);
                ui.p.fill(b, 3.0, c.track);
                ui.p.fill(rect(b.x, b.y, (b.w * pct as f32 / 100.0).max(6.0), b.h), 3.0, c.accent);
            });
            f.gap(12.0);
            f.sized(&format!("{pct}%"), "100%", 13.0, 600, c.text);
            f.gap(16.0);
        }
        Pill::Device => {
            let Some(a) = &st.alert else { return };
            f.gap(12.0);
            match a.ring {
                Some(p) => percent_ring(f, p),
                None => f.icon(a.glyph, 16.0, c.accent),
            }
            f.gap(9.0);
            f.text(&a.text, 13.0, 600, c.text);
            f.gap(16.0);
        }
        Pill::Caps => {
            let msg = if st.caps_on { tr("Caps Lock on") } else { tr("Caps Lock off") };
            f.gap(14.0);
            f.icon(g::KEYBOARD, 16.0, c.text);
            f.gap(9.0);
            f.text(msg, 13.0, 600, c.text);
            f.gap(16.0);
        }
        Pill::EyeRest => {
            let left = st.eye_until.map_or(0, |t| t.saturating_duration_since(std::time::Instant::now()).as_secs());
            f.gap(14.0);
            f.icon(g::TIMER, 16.0, c.accent);
            f.gap(9.0);
            f.text(&format!("{}  0:{left:02}", tr("Rest your eyes")), 13.0, 600, c.text);
            f.gap(16.0);
        }
        Pill::Media => {
            let Some(t) = &st.track else { return };
            let words = st.cfg.home.lyrics && !st.lyrics.1.is_empty();
            let tint = music_color(st);
            if words && st.cfg.home.lyrics_view == zuno_core::config::LyricsView::Expanded && st.cfg.split() {
                // Split expanded lyrics notch: player controls left, vertical divider, synced lyrics right.
                let (prev_l, cur_l, next_l) = zuno_core::lyrics::window(&st.lyrics.1, t.now());
                let cur_txt = cur_l.unwrap_or("♪");
                let total_w = 500.0;
                f.add(total_w, |ui, area| {
                    let a = area.inset(16.0, 12.0);
                    let mut left = rect(a.x, a.y, 212.0, a.h);
                    // Top row: album art + title/artist
                    let mut top = left.cut_top(54.0);
                    let art = top.cut_left(52.0).center(50.0, 50.0);
                    match &st.cover {
                        Some(k) => ui.p.image(&k.1, art, 10.0, 1.0),
                        None => ui.picture(&IconRef::App(t.app.clone()), art),
                    }
                    top.cut_left(12.0);
                    ui.text(&t.title, rect(top.x, top.y + 8.0, top.w, 20.0), 14.0, 600, c.text);
                    ui.text(&t.artist, rect(top.x, top.y + 28.0, top.w, 16.0), 11.5, 400, c.dim);
                    // Progress bar with elapsed and remaining time
                    let mut prog = left.cut_top(24.0);
                    left.cut_top(6.0);
                    if t.duration > 0.0 {
                        let now = t.now();
                        let rem = (t.duration - now).max(0.0) as i64;
                        ui.text(&countdown(now as i64), prog.cut_left(38.0), 10.5, 400, c.dim);
                        ui.right(&format!("-{}", countdown(rem)), prog.cut_right(42.0), 10.5, 400, c.dim);
                        let bar = rect(prog.x + 4.0, prog.cy() - 2.0, (prog.w - 8.0).max(12.0), 4.0);
                        ui.p.fill(bar, 2.0, c.track);
                        let v = (now / t.duration).clamp(0.0, 1.0) as f32;
                        ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(4.0), 4.0), 2.0, tint);
                    }
                    // Bottom transport controls + Compact/Expanded toggle button
                    use zuno_platform::media::Cmd;
                    let btns = left.cut_top(32.0).columns(4, 6.0);
                    if let [b_ly, b_prev, b_play, b_next] = btns[..] {
                        ui.icon_button(b_ly.center(28.0, 28.0), g::TEXT, "Compact lyrics", Act::Set(std::rc::Rc::new(|cfg| cfg.home.lyrics_view = zuno_core::config::LyricsView::Compact)));
                        if t.can_prev {
                            ui.icon_button(b_prev.center(28.0, 28.0), g::PREV, tr("Previous"), Act::Media(Cmd::Prev));
                        }
                        let (gl, l) = if t.playing { (g::PAUSE, tr("Pause")) } else { (g::PLAY, tr("Play")) };
                        ui.icon_button(b_play.center(32.0, 32.0), gl, l, Act::Media(Cmd::Toggle));
                        if t.can_next {
                            ui.icon_button(b_next.center(28.0, 28.0), g::NEXT, tr("Next"), Act::Media(Cmd::Next));
                        }
                    }
                    // Hairline vertical divider
                    ui.p.fill(rect(a.x + 226.0, a.y + 8.0, 1.0, a.h - 16.0), 0.5, c.line);
                    // Right side: previous (dim), current (bold bright wrapped), next (dim)
                    let mut right = rect(a.x + 242.0, a.y + 4.0, a.w - 242.0, a.h - 8.0);
                    let wave_row = right.cut_top(18.0);
                    ui.out.wave = Some((rect(wave_row.right() - 26.0, wave_row.y, 26.0, 18.0), tint));
                    let prev_r = right.cut_top(22.0);
                    if let Some(p) = prev_l {
                        ui.text(p, prev_r, 12.0, 500, c.faint.alpha(0.75));
                    }
                    right.cut_top(4.0);
                    let cur_r = right.cut_top(46.0);
                    ui.p.text(cur_txt, cur_r, TextStyle { size: 14.5, weight: 700, align: Align::Left, color: c.text, wrap: true });
                    right.cut_top(4.0);
                    if let Some(n) = next_l {
                        ui.text(n, right, 12.0, 500, c.faint.alpha(0.75));
                    }
                });
                return;
            }
            if words && st.cfg.home.lyrics_view == zuno_core::config::LyricsView::Compact && st.cfg.split() {
                // Compact lyrics strip: album art + designed Big/Small synced lyrics + Prev/Play-Pause/Next controls.
                // Clicking the lyric strip expands it to the full split lyrics notch.
                let (prev_l, cur_l, next_l) = zuno_core::lyrics::window(&st.lyrics.1, t.now());
                let cur_txt = cur_l.unwrap_or(&t.title);
                let sub_txt = next_l.or(prev_l);
                f.gap(10.0);
                f.add(28.0, |ui, r| {
                    let r = r.center(28.0, 28.0);
                    match &st.cover {
                        Some(k) => ui.p.image(&k.1, r, 7.0, 1.0),
                        None => ui.picture(&IconRef::App(t.app.clone()), r),
                    }
                    ui.spot(r, "Expanded lyrics", 7.0, Act::Set(std::rc::Rc::new(|cfg| cfg.home.lyrics_view = zuno_core::config::LyricsView::Expanded))).glow = None;
                });
                f.gap(10.0);
                f.add(260.0, |ui, r| {
                    if let Some(sub) = sub_txt {
                        let big_r = rect(r.x, r.y + 3.0, r.w, 19.0);
                        let small_r = rect(r.x, r.y + 22.0, r.w, 14.0);
                        ui.p.text(cur_txt, big_r, TextStyle { size: 13.5, weight: 800, align: Align::Center, color: c.text, wrap: false });
                        ui.p.text(sub, small_r, TextStyle { size: 9.5, weight: 500, align: Align::Center, color: c.faint.alpha(0.75), wrap: false });
                    } else {
                        let tr_r = r.inset(0.0, 4.0);
                        ui.p.text(cur_txt, tr_r, TextStyle { size: 13.5, weight: 800, align: Align::Center, color: c.text, wrap: true });
                    }
                    ui.spot(r, "Expanded lyrics", 10.0, Act::Set(std::rc::Rc::new(|cfg| cfg.home.lyrics_view = zuno_core::config::LyricsView::Expanded))).glow = None;
                });
                f.gap(6.0);
                use zuno_platform::media::Cmd;
                f.add(26.0, |ui, r| {
                    if t.can_prev {
                        ui.icon_button(r.center(26.0, 26.0), g::PREV, tr("Previous"), Act::Media(Cmd::Prev));
                    }
                });
                f.gap(2.0);
                f.add(28.0, |ui, r| {
                    let (gl, l) = if t.playing { (g::PAUSE, tr("Pause")) } else { (g::PLAY, tr("Play")) };
                    ui.icon_button(r.center(28.0, 28.0), gl, l, Act::Media(Cmd::Toggle));
                });
                f.gap(2.0);
                f.add(26.0, |ui, r| {
                    if t.can_next {
                        ui.icon_button(r.center(26.0, 26.0), g::NEXT, tr("Next"), Act::Media(Cmd::Next));
                    }
                });
                f.gap(10.0);
                return;
            }
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                match &st.cover {
                    Some(k) => ui.p.image(&k.1, r, 9.0, 1.0),
                    None => ui.picture(&IconRef::App(t.app.clone()), r),
                }
            });
            f.gap(10.0);
            let w = f.sh.measure(&t.title, 13.0, 600, None).0.max(f.sh.measure(&t.artist, 11.5, 400, None).0).ceil() + 2.0;
            // With lyrics the width stays put, or the pill would twitch at every line.
            let shown = if words { 260.0 } else { w.clamp(60.0, 210.0) };
            f.add(shown, |ui, r| {
                let full = ui.p.measure(&t.title, 13.0, 600);
                let sung = words.then(|| zuno_core::lyrics::at(&st.lyrics.1, t.now())).flatten();
                let waiting = (words && sung.is_none()).then(|| format!("♪ {}", t.artist));
                let under = sung.or(waiting.as_deref()).unwrap_or(&t.artist);
                let (title, artist) = if under.is_empty() { (r, None) } else { (rect(r.x, r.y + 4.0, r.w, 18.0), Some(rect(r.x, r.y + 22.0, r.w, (r.h - 28.0).max(17.0)))) };
                let style = Ui::style(13.0, 600, c.text, Align::Left);
                if full > r.w && st.cfg.look.marquee && st.look.animations {
                    ui.out.marquee = Some((title, t.title.clone(), style));
                } else {
                    ui.p.text(&t.title, title, style);
                }
                if let Some(a) = artist {
                    if let Some(line) = sung {
                        let mut lr = a;
                        ui.p.fill(rect(lr.x, lr.y + 3.0, 2.6, (lr.h - 6.0).clamp(8.0, 24.0)), 1.3, tint);
                        lr.cut_left(6.5);
                        ui.p.text(line, lr, TextStyle { size: 11.5, weight: 600, align: Align::Left, color: c.text, wrap: true });
                    } else {
                        ui.text(under, a, 11.5, 400, c.dim);
                    }
                }
            });
            f.gap(14.0);
            f.add(26.0, |ui, r| ui.out.wave = Some((r.center(26.0, 20.0), music_color(st))));
            if st.cfg.split() {
                if t.duration > 0.0 {
                    f.gap(10.0);
                    f.sized(&countdown(t.now() as i64), &countdown(t.duration as i64), 12.0, 400, c.dim);
                }
                f.gap(8.0);
                use zuno_platform::media::Cmd;
                if t.can_prev {
                    f.add(26.0, |ui, r| {
                        ui.icon_button(r.center(26.0, 28.0), g::PREV, tr("Previous"), Act::Media(Cmd::Prev));
                    });
                }
                f.add(30.0, |ui, r| {
                    let (gl, l) = if t.playing { (g::PAUSE, tr("Pause")) } else { (g::PLAY, tr("Play")) };
                    ui.icon_button(r.center(30.0, 30.0), gl, l, Act::Media(Cmd::Toggle));
                });
                if t.can_next {
                    f.add(26.0, |ui, r| {
                        ui.icon_button(r.center(26.0, 28.0), g::NEXT, tr("Next"), Act::Media(Cmd::Next));
                    });
                }
                f.gap(8.0);
            } else {
                f.gap(16.0);
            }
            // How far the song is, along the bottom of the notch; a click seeks.
            if st.cfg.split() && t.duration > 0.0 {
                let end = f.x;
                if let Some(ui) = &mut f.ui {
                    let bar = rect(14.0, f.top + f.h - 6.0, end - 28.0, 3.0);
                    let v = (t.now() / t.duration) as f32;
                    ui.p.fill(bar, 1.5, c.track);
                    ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(3.0), 3.0), 1.5, music_color(st));
                    if t.can_seek {
                        let s = ui.spot(rect(bar.x, bar.y - 4.0, bar.w, 10.0), tr("Position"), 0.0, Act::Slide(Slide::Seek));
                        (s.role, s.glow, s.value) = (Role::Slider, None, v);
                    }
                }
            }
        }
        Pill::Timer => {
            let Some(t) = &st.timer else { return };
            let left = t.left().as_secs_f32();
            f.gap(10.0);
            f.add(28.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 12.0, 3.0, left / t.total.max(1) as f32, c.accent, c.track);
                ui.p.icon(if t.focus { g::FOCUS } else { g::TIMER }, r, 11.0, c.dim);
            });
            f.gap(10.0);
            f.sized(&countdown(left.ceil() as i64), &countdown(t.total), 15.0, 600, c.text);
            f.gap(8.0);
            f.text(
                if t.paused.is_some() {
                    tr("Paused")
                } else if t.focus {
                    tr("Focus")
                } else {
                    tr("Timer")
                },
                12.5,
                400,
                c.dim,
            );
            f.gap(10.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
                ui.icon_button(r, gl, l, Act::TimerPause);
            });
            f.gap(8.0);
        }
        Pill::Toast => {
            let Some(Toast { note: n, reply_open, .. }) = &st.toast else { return };
            let replyable = toast_can_reply(st, n);
            let reply_open = *reply_open && replyable;
            let body = n.body.trim();
            let (tw, high) = toast_text(f.sh, &n.title, body);
            let w = if replyable { tw.max(336.0) } else { tw };
            let head_h = high + 44.0;
            f.gap(16.0);
            f.add(32.0, |ui, r| {
                let icon_r = rect(r.x, (r.y + (head_h - 34.0) * 0.5).max(r.y + 8.0), 34.0, 34.0);
                match zuno_core::color::Color::parse(&n.body) {
                    _ if !n.aumid.is_empty() || n.face.is_some() => ui.sender(n, icon_r),
                    Some(picked) => ui.p.fill(rect(icon_r.x + 2.0, icon_r.y + 2.0, 30.0, 30.0), 9.0, picked),
                    None if n.app == zuno_core::APP => super::welcome::mark(ui, rect(icon_r.x + 4.0, icon_r.y + 4.0, 26.0, 26.0)),
                    None => ui.p.icon(g::BELL, icon_r, 20.0, c.dim),
                }
            });
            f.gap(13.0);
            f.add(w, |ui, r| {
                let btn_reserve = if replyable { 64.0 } else { 32.0 };
                let text_w = (r.w - btn_reserve).max(120.0);
                ui.text(if n.title.is_empty() { &n.app } else { &n.title }, rect(r.x, r.y + 11.0, text_w, 20.0), 13.5, 600, c.text);
                let style = TextStyle { size: 12.5, weight: 400, align: Align::Left, color: c.dim, wrap: true };
                ui.p.text(if body.is_empty() { &n.app } else { body }, rect(r.x, r.y + 31.0, text_w, high), style);
                let close_r = rect(r.right() - 28.0, r.y + 10.0, 28.0, 28.0);
                ui.icon_button(close_r, g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
                if replyable {
                    let rep_r = rect(close_r.x - 32.0, r.y + 10.0, 28.0, 28.0);
                    ui.icon_button(rep_r, g::REPLY, tr("Reply"), Act::NoteReplyToggle(n.id));
                    let mut y = r.y + head_h - 4.0;
                    if reply_open {
                        let input_r = rect(r.x, y, r.w - 38.0, 28.0);
                        let input = ui.spot(input_r, tr("Type a reply…"), 0.0, Act::Field(Field::NoteReply));
                        input.role = Role::Field;
                        input.glow = None;
                        ui.edit(input_r, Field::NoteReply, tr("Type a reply…"), 12.0);
                        let send_r = rect(r.right() - 32.0, y, 28.0, 28.0);
                        ui.p.fill(send_r, 8.0, c.accent);
                        ui.icon_button(send_r, g::SEND, tr("Send"), Act::NoteReplySend(n.id, None));
                        y += 35.0;
                    }
                    let mut x = r.x;
                    for &s in zuno_core::toast::quick_replies(&n.title, body) {
                        let cw = (ui.p.measure(s, 11.5, 600) + 18.0).ceil();
                        if x + cw > r.right() + 1.0 && x > r.x {
                            break;
                        }
                        let chip = rect(x, y, cw, 24.0);
                        ui.p.fill(chip, 12.0, c.track);
                        ui.spot(chip, s, 12.0, Act::NoteReplySend(n.id, Some(s.to_string())));
                        ui.center(s, chip, 11.5, 600, c.text);
                        x += cw + 6.0;
                    }
                }
            });
            f.gap(12.0);
        }
        Pill::Shot => {
            let Some((shot, item, place)) = st.shot.and_then(|s| Some((s, st.stash.get(s.id)?, shot_place(st)?))) else { return };
            f.gap(SHOT_GAP);
            f.add(place.w, |ui, r| {
                let r = r.center(place.w, place.h);
                match item.face().and_then(|p| st.icon(&format!("{}{p}", crate::icons::BIG))) {
                    Some(b) if !shot.away => {
                        ui.p.image(&b, r, SHOT_ROUND, 1.0);
                        ui.p.stroke(r, SHOT_ROUND, 1.0, c.line);
                    }
                    // Its place, until it is there.
                    _ => ui.p.fill(r, SHOT_ROUND, c.track),
                }
            });
            f.gap(11.0);
            let (title, sub) = (tr("Screenshot"), tr("Drag it anywhere"));
            let w = f.sh.measure(title, 13.0, 600, None).0.max(f.sh.measure(sub, 11.5, 400, None).0).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(title, rect(r.x, r.y + 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(sub, rect(r.x, r.y + 23.0, r.w, 16.0), 11.5, 400, c.dim);
            });
            f.gap(20.0);
        }
        Pill::Code => {
            let Some(k) = &st.code else { return };
            f.gap(18.0);
            f.icon(g::KEY, 14.0, c.dim);
            f.gap(9.0);
            f.text(&spaced(&k.digits), 16.0, 600, c.text);
            f.gap(10.0);
            f.icon(if k.copied { g::CHECK } else { g::COPY }, 14.0, if k.copied { c.good } else { c.dim });
            f.gap(18.0);
        }
        Pill::Volume => {
            let v = if st.sound.muted { 0.0 } else { st.sound.volume };
            f.gap(16.0);
            f.icon(volume_glyph(st), 16.0, c.text);
            f.gap(12.0);
            f.add(130.0, |ui, r| {
                let b = rect(r.x, r.cy() - 3.0, r.w, 6.0);
                ui.p.fill(b, 3.0, c.track);
                ui.p.fill(rect(b.x, b.y, (b.w * v).max(if v > 0.0 { 6.0 } else { 0.0 }), b.h), 3.0, c.accent);
            });
            f.gap(12.0);
            f.sized(&percent(v), "100%", 13.0, 600, c.text);
            f.gap(16.0);
        }
        Pill::Next(i) => {
            let e = &st.events[i];
            let min = (e.start - st.now + 59) / 60;
            f.gap(16.0);
            f.icon(g::CALENDAR, 15.0, c.accent);
            f.gap(10.0);
            let w = f.sh.measure(&e.title, 13.0, 600, None).0.min(210.0).ceil() + 1.0;
            f.add(w, |ui, r| ui.text(&e.title, r, 13.0, 600, c.text));
            f.gap(8.0);
            f.text(&if min > 0 { format!("{} {min} min", tr("in")) } else { tr("now").to_string() }, 12.5, 400, c.dim);
            f.gap(18.0);
        }
    }
}

/// `482913` → `482 913`.
pub fn spaced(d: &str) -> String {
    let n = d.chars().count();
    if n < 5 || d.contains(['-', ' ']) {
        return d.into();
    }
    d.chars().take(n / 2).chain([' ']).chain(d.chars().skip(n / 2)).collect()
}

/// A one-time code from a notification.
pub fn code(ui: &mut Ui) {
    let Some(k) = &ui.st.code else { return };
    let c = ui.c;
    let mut a = ui.p.area().inset(22.0, 20.0);
    let mut head = a.cut_top(22.0);
    ui.icon_button(head.cut_right(24.0), g::CLOSE, tr("Close"), Act::Close);
    ui.p.icon(g::KEY, head.cut_left(18.0), 14.0, c.dim);
    head.cut_left(8.0);
    ui.text(&format!("{} {}", tr("Code from"), k.from), head, 13.0, 400, c.dim);
    a.cut_top(16.0);
    let row = a.cut_top(60.0);
    let n = k.digits.chars().count();
    let half = if n >= 5 { n / 2 } else { n };
    let (w, gap, mid) = (((row.w - 16.0) / n as f32 - 6.0).min(48.0), 6.0, 14.0);
    let total = n as f32 * w + (n as f32 - 1.0) * gap + if half < n { mid - gap } else { 0.0 };
    let mut x = row.cx() - total / 2.0;
    for (i, ch) in k.digits.chars().enumerate() {
        let r = rect(x, row.y, w, row.h);
        ui.p.fill(r, 13.0, if k.copied { c.good.alpha(0.22) } else { c.card });
        ui.center(&ch.to_string(), r, 28.0, 600, if k.copied { c.good } else { c.text });
        x += w + if i + 1 == half { mid } else { gap };
    }
    let b = a.cut_bottom(38.0);
    let (gl, l) = if k.copied { (g::CHECK, tr("Copied")) } else { (g::COPY, tr("Copy")) };
    ui.button(b, Some(gl), l, if k.copied { Kind::Normal } else { Kind::Primary }, Act::CopyCode);
}

#[cfg(test)]
mod tests {
    #[test]
    fn codes_are_split_in_half() {
        assert_eq!(super::spaced("482913"), "482 913");
        assert_eq!(super::spaced("1234"), "1234");
        assert_eq!(super::spaced("AB-12-CD"), "AB-12-CD");
    }
}
