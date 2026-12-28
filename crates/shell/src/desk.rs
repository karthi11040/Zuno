//! Desktop groups: each is a small window of its own that stays right above the desktop.
use crate::acts::At;
use crate::app::{file, App, Tick};
use crate::overlay::Slot;
use crate::state::*;
use crate::surface::{Cx, Place, Surface};
use crate::ui::Ctx;
use crate::views::{self, topic};
use crate::win::{self, Button, Ev};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use zuno_compose::parts::Lens;
use zuno_compose::{Backdrop, Gfx, GlassStyle};
use zuno_core::i18n::tr;
use zuno_core::layout::land;
use zuno_core::zones::{self, Zone};
use zuno_core::{rect, Rect};
use zuno_motion::Motion;
use zuno_platform::util::{self, Monitor};

/// Pointer travel that turns a click into a drag, in pixels.
const DRAG: i32 = 6;
/// How close two edges have to be to snap together.
const SNAP: f32 = 10.0;
/// The space they keep then.
const GAP: f32 = 8.0;

pub struct Desk {
    id: u32,
    pub win: isize,
    monitor: Monitor,
    scale: f32,
    /// On the desktop, in pixels.
    at: Rect,
    gfx: Rc<Gfx>,
    _target: DesktopWindowTarget,
    style: GlassStyle,
    lens: Lens,
    surface: Surface,
}

/// What the held button is doing to a group.
pub struct Hold {
    id: u32,
    button: Button,
    place: Option<Place>,
    /// Where the pointer and the group were at the beginning.
    from: (i32, i32),
    was: Rect,
    resize: bool,
    moved: bool,
}

impl Desk {
    fn new(gfx: &Rc<Gfx>, st: &State, motion: Motion, z: &Zone, monitors: &[Monitor], solid: bool) -> Result<Desk> {
        let k = unit(monitors);
        let near = util::monitor_at(((z.x + z.w / 2.0) * k) as i32, (z.y * k) as i32);
        let m = monitors.iter().find(|m| m.id == near).or(monitors.first()).ok_or(Error::empty())?.clone();
        let scale = m.scale * st.cfg.general.size.factor();
        let ctx = Ctx { apps: 0, monitor: m.id, w: m.w as f32 / scale, h: m.h as f32 / scale };
        let what = What::Zone(z.id);
        let size = views::size(st, &gfx.shared, ctx, &what);
        let (w, h) = ((size.0 * scale).round(), (size.1 * scale).round());
        // A screen may have gone since; nothing stays out of reach.
        let at = land((w, h), (z.x * k + w / 2.0, z.y * k + h / 2.0), rect(m.x as f32, m.y as f32, m.w as f32, m.h as f32));
        let win = win::desk(at)?;
        let inside = || {
            let target = unsafe { gfx.compositor.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(util::hwnd(win), false)? };
            let root = gfx.compositor.CreateContainerVisual()?;
            target.SetRoot(&root)?;
            let (style, lens) = (GlassStyle::new(gfx, backdrop(solid), scale, 0.0)?, Lens::new(gfx)?);
            let cx = Cx { gfx, st, motion, ctx, scale, lens: &lens };
            let surface = Surface::new(&cx, &style, (m.w as f32, m.h as f32), &what, rect(0.0, 0.0, size.0, size.1), (0.0, 0.0))?;
            root.Children()?.InsertAtTop(&surface.glass.root)?;
            surface.glass.show()?;
            surface.glass.solidity(z.opacity)?;
            Ok((target, style, lens, surface))
        };
        let (_target, style, lens, surface) = inside().inspect_err(|_: &Error| win::destroy(win))?;
        crate::drop::accept(win);
        win::settle(win, z.desktop_only);
        win::visible(win, true);
        Ok(Desk { id: z.id, win, monitor: m, scale, at, gfx: gfx.clone(), _target, style, lens, surface })
    }
    fn with<R>(&mut self, st: &State, motion: Motion, f: impl FnOnce(&Cx, &mut Surface) -> R) -> R {
        let ctx = Ctx { apps: 0, monitor: self.monitor.id, w: self.monitor.w as f32 / self.scale, h: self.monitor.h as f32 / self.scale };
        f(&Cx { gfx: &self.gfx, st, motion, ctx, scale: self.scale, lens: &self.lens }, &mut self.surface)
    }
    pub fn refresh(&mut self, st: &State, motion: Motion, dirty: u32) -> Result<()> {
        if dirty & views::zone::topics(st, self.id) == 0 {
            return Ok(());
        }
        let what = What::Zone(self.id);
        if let Some(z) = st.zones.iter().find(|z| z.id == self.id) {
            self.surface.glass.solidity(z.opacity)?;
        }
        let size = self.with(st, motion, |cx, s| {
            let size = views::size(cx.st, &cx.gfx.shared, cx.ctx, &what);
            s.update(cx, &what, rect(0.0, 0.0, size.0, size.1), dirty, None).map(|_| size)
        })?;
        let (w, h) = ((size.0 * self.scale).round(), (size.1 * self.scale).round());
        self.go(rect(self.at.x, self.at.y, w, h));
        Ok(())
    }
    fn go(&mut self, to: Rect) {
        if to != self.at {
            self.at = to;
            win::put(self.win, to);
        }
    }
    pub fn restyle(&mut self, st: &State, motion: Motion, solid: bool) -> Result<()> {
        let style = GlassStyle::new(&self.gfx, backdrop(solid), self.scale, 0.0)?;
        self.with(st, motion, |cx, s| s.redo(cx, &style))?;
        if let Some(z) = st.zones.iter().find(|z| z.id == self.id) {
            self.surface.glass.solidity(z.opacity)?;
        }
        self.style = style;
        Ok(())
    }
    pub fn has_wave(&self) -> bool {
        self.surface.page.has_wave()
    }
    pub fn levels(&self, v: &[f32; 5], time: Duration) {
        self.surface.page.levels(v, time);
    }
    pub fn tick(&mut self, now: Instant) -> Option<Instant> {
        self.surface.tick(now)
    }
    fn hit(&self, x: i32, y: i32) -> Option<Place> {
        self.surface.page.hit(x as f32 / self.scale, y as f32 / self.scale)
    }
}
impl Drop for Desk {
    fn drop(&mut self) {
        crate::drop::refuse(self.win);
        win::destroy(self.win);
    }
}

fn backdrop(solid: bool) -> Backdrop {
    if solid {
        Backdrop::Solid
    } else {
        Backdrop::Live
    }
}
/// Pixels in a unit of where groups are. The main screen begins at 0, 0.
fn unit(monitors: &[Monitor]) -> f32 {
    monitors.iter().find(|m| m.primary).map_or(1.0, |m| m.scale)
}

impl App {
    /// Put all groups on the desktop anew.
    pub fn build_desks(&mut self) {
        self.hold = None;
        self.desks.clear();
        if !self.st.cfg.general.desktop_groups {
            return;
        }
        // Switched on with no group there would be nothing to see, or to drop things on.
        if self.st.zones.is_empty() {
            zones::add(&mut self.st.zones, tr("Desktop"));
            self.zones_changed();
        }
        let (monitors, solid) = (util::monitors(), self.desk_solid());
        for z in &self.st.zones {
            match Desk::new(&self.gfx, &self.st, self.motion, z, &monitors, solid) {
                Ok(d) => self.desks.push(d),
                Err(e) => eprintln!("group {}: {e}", z.name),
            }
        }
    }
    /// Windows moved to the front or away: the groups stay right above the desktop, wherever that is now.
    pub fn settle_desks(&self) {
        for d in &self.desks {
            win::settle(d.win, self.st.zones.iter().any(|z| z.id == d.id && z.desktop_only));
        }
    }
    /// Only a photo widget looks different with the pointer on it.
    fn peek(&mut self, id: Option<u32>) {
        let id = id.filter(|id| self.st.zones.iter().any(|z| z.id == *id && z.kind == zones::Kind::Photo));
        if self.st.peek != id {
            self.st.peek = id;
            self.dirty |= topic::ZONES;
        }
    }
    pub fn zones_changed(&mut self) {
        self.unsaved.zones = true;
        self.after(Tick::Save, 400);
        self.dirty |= topic::ZONES | topic::VIEW;
    }
    pub fn zone(&mut self, id: u32, f: impl FnOnce(&mut Zone)) {
        if let Some(z) = self.st.zones.iter_mut().find(|z| z.id == id) {
            f(z);
            self.zones_changed();
        }
    }
    pub fn add_zone(&mut self, name: &str) {
        zones::add(&mut self.st.zones, name);
        self.zones_changed();
        self.build_desks();
    }
    pub fn remove_zone(&mut self, id: u32) {
        self.st.zones.retain(|z| z.id != id);
        self.zones_changed();
        self.hold = None;
        self.desks.retain(|d| d.id != id);
    }

    /// Whether this was about a group; then it is dealt with.
    pub fn desk_event(&mut self, e: &Ev) -> bool {
        let win = match e {
            Ev::Move(h, ..) | Ev::Leave(h) | Ev::Press(h, ..) | Ev::Release(h, ..) | Ev::Wheel(h, ..) | Ev::Drop(h, ..) => *h,
            Ev::Lost if self.hold.is_some() && !win::captured() => {
                self.end_hold();
                return true;
            }
            _ => return false,
        };
        let Some(n) = self.desks.iter().position(|d| d.win == win) else { return false };
        let (st, motion) = (&self.st, self.motion);
        match e {
            Ev::Move(_, x, y) => {
                if self.hold.is_some() {
                    self.drag_desk(n);
                } else {
                    let p = self.desks[n].hit(*x, *y);
                    let _ = self.desks[n].with(st, motion, |cx, s| s.page.hover(cx, p));
                    let id = self.desks[n].id;
                    self.peek(Some(id));
                }
            }
            Ev::Leave(_) => {
                let _ = self.desks[n].with(st, motion, |cx, s| s.page.hover(cx, None));
                self.peek(None);
            }
            Ev::Wheel(_, d, ..) => {
                let _ = self.desks[n].with(st, motion, |cx, s| {
                    let what = s.what.clone();
                    s.page.scroll(cx, &what, -*d as f32 / 120.0 * views::zone::CELL.1)
                });
            }
            Ev::Drop(_, files, _) => {
                let id = self.desks[n].id;
                let is_bin = self.st.zones.iter().any(|z| z.id == id && z.kind == zones::Kind::RecycleBin);
                if is_bin {
                    let mut any = false;
                    for f in files {
                        if zuno_platform::files::recycle(f) {
                            any = true;
                        }
                    }
                    if any {
                        self.st.recycled = Some(std::time::Instant::now());
                        zuno_platform::files::play_recycle_sound();
                        self.dirty |= topic::LISTS;
                        self.after(Tick::Check, 16);
                    }
                } else {
                    self.zone(id, |z| z.put(files));
                }
            }
            Ev::Press(_, button, x, y) => {
                // A click beside a menu or a panel closes it, and the keyboard was never ours to tell.
                if self.shown.menu.is_some() {
                    self.close_menu();
                    return true;
                }
                if self.shown.panel.is_some() {
                    self.close_for_launch();
                }
                let d = &self.desks[n];
                let place = d.hit(*x, *y);
                let resize = place.and_then(|p| d.surface.page.spot(p)).is_some_and(|s| matches!(s.act, Act::ZoneSize));
                self.hold = Some(Hold { id: d.id, button: *button, place, from: util::cursor(), was: d.at, resize, moved: false });
                win::capture(Some(win));
            }
            Ev::Release(_, button, x, y) => {
                let hit = self.desks[n].hit(*x, *y);
                let item = |p: Option<Place>| match &self.desks[n].surface.page.spot(p?)?.act {
                    Act::Url(path) => Some(path.clone()),
                    _ => None,
                };
                let carried = self.hold.as_ref().filter(|h| h.moved && h.button == Button::Left && matches!(h.place, Some(Place::Body(_)))).and_then(|h| item(h.place));
                if let Some(from) = carried {
                    let id = self.desks[n].id;
                    // Let go over another group, the item moves there.
                    let (cx, cy) = util::cursor();
                    match self.desks.iter().position(|d| d.id != id && d.at.contains(cx as f32, cy as f32)) {
                        Some(m) => {
                            let d = &self.desks[m];
                            let under = d.hit(cx - d.at.x as i32, cy - d.at.y as i32);
                            let onto = under.and_then(|p| match &d.surface.page.spot(p)?.act {
                                Act::Url(path) => Some(path.clone()),
                                _ => None,
                            });
                            let to = d.id;
                            self.zone(id, |z| z.take(&from));
                            self.zone(to, |z| {
                                z.put(std::slice::from_ref(&from));
                                if let Some(onto) = &onto {
                                    z.arrange(&from, onto);
                                }
                            });
                        }
                        None => {
                            if let Some(onto) = item(hit) {
                                self.zone(id, |z| z.arrange(&from, &onto));
                            }
                        }
                    }
                }
                let Some((place, moved)) = self.end_hold().filter(|h| h.button == *button).map(|h| (h.place, h.moved)) else { return true };
                let Some(spot) = place.filter(|_| !moved && hit == place).and_then(|p| self.desks.get(n)?.surface.page.spot(p)).cloned() else { return true };
                match button {
                    Button::Left if matches!(spot.act, Act::Url(_)) => {
                        // Who is used to double clicks gets one program, not two.
                        if self.desk_click.as_ref().is_none_or(|(l, t)| *l != spot.label || t.elapsed() > Duration::from_millis(600)) {
                            self.desk_act(n, spot.act);
                        }
                        self.desk_click = Some((spot.label, Instant::now()));
                    }
                    Button::Left => self.desk_act(n, spot.act),
                    Button::Right => self.desk_act(n, spot.alt),
                    Button::Middle => {}
                }
            }
            _ => {}
        }
        true
    }
    fn desk_act(&mut self, n: usize, a: Act) {
        let id = self.desks[n].monitor.id;
        let Some(s) = self.screen(id).or(self.screens.first()) else { return };
        let (x, y) = util::cursor();
        let (x, y) = s.point(x - s.m.x, y - s.m.y);
        let at = At { monitor: s.m.id, slot: Slot::Sheet, from: rect(x, y, 0.0, 0.0), x, y };
        self.act(a, at);
    }
    fn drag_desk(&mut self, n: usize) {
        let Some(h) = &mut self.hold else { return };
        let (x, y) = util::cursor();
        let (dx, dy) = (x - h.from.0, y - h.from.1);
        // Only the header and the corner hold on to the pointer.
        if h.button != Button::Left || !h.moved && dx.abs().max(dy.abs()) < DRAG {
            return;
        }
        h.moved = true;
        // An item on its way to another place in the group: it lands when let go.
        if matches!(h.place, Some(Place::Body(_))) {
            return;
        }
        let (id, was, resize) = (h.id, h.was, h.resize);
        let monitors = util::monitors();
        let k = unit(&monitors);
        let scale = self.desks[n].scale;
        if resize {
            let (w, h) = ((was.w + dx as f32) / scale, (was.h + dy as f32) / scale);
            self.zone(id, |z| {
                let least = z.least();
                (z.w, z.h) = (w.max(least.0), h.max(least.1));
            });
            return;
        }
        let gap = GAP * scale;
        let (mut across, mut down) = (vec![], vec![]);
        let here = util::monitor_at(x, y);
        if let Some(m) = monitors.iter().find(|m| m.id == here) {
            across.extend([m.x as f32 + gap, (m.x + m.w) as f32 - gap]);
            down.extend([m.y as f32 + gap, (m.y + m.h) as f32 - gap]);
        }
        for r in self.desks.iter().filter(|d| d.id != id).map(|d| d.at) {
            across.extend([r.x, r.right(), r.right() + gap, r.x - gap]);
            down.extend([r.y, r.bottom(), r.bottom() + gap, r.y - gap]);
        }
        let (px, py) = (zones::snap(was.x + dx as f32, was.w, &across, SNAP * scale).round(), zones::snap(was.y + dy as f32, was.h, &down, SNAP * scale).round());
        self.desks[n].go(rect(px, py, was.w, was.h));
        self.zone(id, |z| (z.x, z.y) = (px / k, py / k));
    }
    fn end_hold(&mut self) -> Option<Hold> {
        let h = self.hold.take()?;
        win::capture(None);
        // Another screen may have another scale, and nothing stays out of reach.
        if h.moved && !h.resize {
            self.build_desks();
        }
        Some(h)
    }
    pub fn load_zones(&mut self) {
        self.st.zones = zones::load(&file("zones.json"));
    }
}
