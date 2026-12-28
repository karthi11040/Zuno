//! Where the islands of one screen go.
use crate::state::State;
use crate::ui::Ctx;
use crate::views::bar;
use std::cmp::Ordering;
use zuno_compose::painter::Shared;
use zuno_core::config::{Edge, Island};
use zuno_core::layout::{fit_apps, grow, row, Item, Placed};
use zuno_core::{rect, Rect};

pub const GAP: f32 = 8.0;
pub const MARGIN: f32 = 8.0;
/// The strip kept free for the bar.
pub const STRIP: f32 = bar::PILL_H + MARGIN * 2.0 - 4.0;
/// The Mac layout's top menu bar height.
pub const MENU_BAR: f32 = 38.0;
/// Resting MacBook-style notch dimensions at the top edge.
pub const NOTCH_W: f32 = 212.0;
pub const NOTCH_H: f32 = 41.0;
/// How much of the resting notch is above the screen, which hides its upper corners.
pub const LIP: f32 = 22.0;

/// Places in units of the interface, on a screen of `w`×`h` such units. Fills in `ctx.apps`.
/// `grown`: an island that has turned into a panel of that size; the others make room for it.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    let order = &st.cfg.bar.order;
    let mid = order.iter().position(|i| *i == Island::Pill).unwrap_or(order.len());
    let mut items: Vec<_> = order.iter().map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { bar::size(st, sh, *ctx, *i).0 } }).collect();
    // Keep the user's position in the order even when all favourite apps are closed.
    items.retain(|i| i.kind != Island::Tray || i.w > 0.0);
    let split = st.cfg.split();
    let notch = items.iter().find(|i| split && i.kind == Island::Pill).copied();
    items.retain(|i| !split || i.kind != Island::Pill);
    // The apps take what the others leave.
    let n = st.tasks_on(ctx.monitor).len();
    let mac = st.cfg.general.mac_layout;
    // A Mac's dock has the whole width to itself: nothing from the top row takes apps out of it.
    if mac {
        ctx.apps = fit_apps(n, bar::slot(st), 10.0 + bar::slot(st), ctx.w - MARGIN * 2.0);
    }
    loop {
        if mac {
            break;
        }
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + GAP).sum();
        let (least, room) = (10.0 + bar::SLOT, ctx.w - MARGIN * 2.0 - others);
        ctx.apps = fit_apps(n, bar::SLOT, least, room);
        if ctx.apps >= n.min(4) && room >= least {
            break;
        }
        // Too tight: apps matter more than the widgets, and those furthest from the pill go first.
        let far = |i: &Item<Island>| order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid);
        let Some(out) = items.iter().filter(|i| !i.kind.fixed()).max_by_key(|i| far(i)).map(|i| i.kind) else { break };
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = bar::size(st, sh, *ctx, Island::Apps).0;
    }
    let mut placed = if mac {
        let steps = bar::menu_bar_steps(st, sh);
        mac_plan(&items, &order[..mid], ctx.w, top_bar(st, ctx.w), notch.map_or(0.0, |n| n.w), &steps, grown).0
    } else {
        row(&items, ctx.w, GAP)
    };
    if let Some((i, s)) = grown.filter(|_| !mac) {
        // A panel stays over its island, and one from the side opens away from the pill.
        let at = order.iter().position(|o| *o == i).unwrap_or(mid);
        let hold = match at.cmp(&mid) {
            Ordering::Less => 1.0,
            Ordering::Equal => 0.5,
            Ordering::Greater => 0.0,
        };
        placed = grow(&placed, i, s.0, hold, ctx.w, GAP, MARGIN);
    }
    if let Some(n) = notch {
        let w = grown.filter(|g| g.0 == Island::Pill).map_or(n.w, |g| g.1 .0);
        placed.insert(0, Placed { kind: Island::Pill, x: ((ctx.w - w) / 2.0).round(), w });
    }
    let place = |p: Placed<Island>| {
        let rest = if p.kind == Island::Pill { bar::PILL_H } else { bar::height(st, p.kind) };
        let h = match grown {
            Some((i, s)) if i == p.kind => s.1,
            _ if p.kind == Island::Pill => bar::pill_height(st, sh),
            _ => bar::height(st, p.kind),
        };
        let bottom = st.cfg.edge_of(p.kind) == Edge::Bottom;
        let line = if bottom { ctx.h - MARGIN - bar::PILL_H / 2.0 } else { MARGIN + bar::PILL_H / 2.0 };
        // The notch hangs from the very edge.
        if split && p.kind == Island::Pill && grown.is_none_or(|g| g.0 != Island::Pill) {
            return (p.kind, rect(p.x, -LIP, p.w, h + LIP));
        }
        // A panel grown from the notch reaches the edge too: the pointer that called it is often
        // right there, and a gap would close it and open it again without end.
        if split && p.kind == Island::Pill {
            return (p.kind, rect(p.x, 0.0, p.w, h));
        }
        // A larger dock stands on the edge's margin rather than around the bar's middle line.
        if mac && p.kind == Island::Apps {
            return (p.kind, rect(p.x, ctx.h - MARGIN - h, p.w, h));
        }
        if mac {
            return (p.kind, rect(p.x, 0.0, p.w, MENU_BAR));
        }
        // Panels grow away from the edge.
        (p.kind, rect(p.x, if bottom { line + rest / 2.0 - h } else { line - rest / 2.0 }, p.w, h))
    };
    placed.into_iter().map(place).collect()
}

/// How wide the Mac layout's top bar is on a screen `w` wide; it stands in the middle.
pub fn top_bar(st: &State, w: f32) -> f32 {
    (w * st.cfg.bar.top_width.clamp(0.5, 1.0)).round()
}

/// Rightmost X (in screen units) available to left-side menu bar items without overlapping the notch or widgets.
pub fn mac_menu_stop(st: &State, sh: &Shared, ctx: Ctx) -> f32 {
    let order = &st.cfg.bar.order;
    let mid = order.iter().position(|i| *i == Island::Pill).unwrap_or(order.len());
    let mut items: Vec<_> = order.iter().filter(|i| !matches!(**i, Island::Apps | Island::Pill)).map(|i| Item { kind: *i, w: bar::size(st, sh, ctx, *i).0 }).collect();
    items.retain(|i| i.kind != Island::Tray || i.w > 0.0);
    let notch = if st.cfg.split() { bar::size(st, sh, ctx, Island::Pill).0 } else { 0.0 };
    let steps = bar::menu_bar_steps(st, sh);
    mac_plan(&items, &order[..mid], ctx.w, top_bar(st, ctx.w), notch, &steps, None).1
}

const MAC_GAP: f32 = 4.0;

#[derive(Default)]
struct MacPack {
    left: Vec<Item<Island>>,
    right: Vec<Item<Island>>,
}

fn pack_side(dst: &mut Vec<Item<Island>>, used: &mut f32, src: &[Item<Island>], room: f32, prepend: bool) -> Vec<Item<Island>> {
    let mut overflow = vec![];
    for &it in src {
        let need = if dst.is_empty() { it.w } else { *used + MAC_GAP + it.w };
        if need <= room {
            if prepend {
                dst.insert(0, it);
            } else {
                dst.push(it);
            }
            *used = need;
        } else {
            overflow.push(it);
        }
    }
    overflow
}

fn pack_mac_sides(pref_left: &[Item<Island>], pref_right: &[Item<Island>], left_room: f32, right_room: f32) -> (MacPack, usize) {
    let (mut left, mut right) = (vec![], vec![]);
    let (mut used_l, mut used_r) = (0.0f32, 0.0f32);
    let spill_l = pack_side(&mut left, &mut used_l, pref_left, left_room, false);
    let spill_r = pack_side(&mut right, &mut used_r, pref_right, right_room, false);
    let spill_l_rev: Vec<_> = spill_l.into_iter().rev().collect();
    let rem_r = pack_side(&mut right, &mut used_r, &spill_l_rev, right_room, true);
    let rem_l = pack_side(&mut left, &mut used_l, &spill_r, left_room, false);
    let unplaced = rem_l.len() + rem_r.len();
    (MacPack { left, right }, unplaced)
}

/// The top row of a Mac: menu bar + left widgets on the left, centered notch,
/// right widgets + tray + status cluster flush on the right, and apps centered in the dock.
fn mac_plan(items: &[Item<Island>], before_pill: &[Island], w: f32, bar_w: f32, notch: f32, menu_steps: &[f32], grown: Option<(Island, (f32, f32))>) -> (Vec<Placed<Island>>, f32) {
    let outer = ((w - bar_w) / 2.0).round();
    let notch_left = ((w - notch) / 2.0).round() - GAP;
    let notch_right = ((w + notch) / 2.0).round() + GAP;
    let mut out = vec![];
    let mut right_cur = w - outer;
    let mut anchors: Vec<_> = items.iter().filter(|i| matches!(i.kind, Island::Status | Island::Tray)).collect();
    anchors.sort_by_key(|i| i.kind != Island::Status);
    for i in anchors {
        let x = right_cur - i.w;
        if i.kind == Island::Status || x >= notch_right {
            let x = x.max(notch_right);
            out.push(Placed { kind: i.kind, x, w: (right_cur - x).max(1.0) });
            right_cur = x - MAC_GAP;
        }
    }
    let right_room = (right_cur - notch_right).max(0.0);
    let mut pref_left = vec![];
    let mut pref_right = vec![];
    for &i in items {
        if matches!(i.kind, Island::Status | Island::Tray | Island::Apps | Island::Pill) {
            continue;
        }
        if before_pill.contains(&i.kind) {
            pref_left.push(i);
        } else {
            pref_right.push(i);
        }
    }
    let mut chosen: Option<(usize, MacPack)> = None;
    for &step in menu_steps.iter().rev() {
        let left_min = outer + step + GAP;
        let left_room = (notch_left - left_min).max(0.0);
        let (pack, unplaced) = pack_mac_sides(&pref_left, &pref_right, left_room, right_room);
        let count = pack.left.len() + pack.right.len();
        if unplaced == 0 {
            chosen = Some((count, pack));
            break;
        }
        if chosen.as_ref().is_none_or(|b| count > b.0) {
            chosen = Some((count, pack));
        }
    }
    let pack = chosen.map(|c| c.1).unwrap_or_default();
    let mut x = right_cur;
    for i in pack.right.iter().rev() {
        x -= i.w;
        out.push(Placed { kind: i.kind, x, w: i.w });
        x -= MAC_GAP;
    }
    let mut lx = notch_left;
    for i in pack.left.iter().rev() {
        lx -= i.w;
        out.push(Placed { kind: i.kind, x: lx, w: i.w });
        lx -= MAC_GAP;
    }
    let menu_stop = if pack.left.is_empty() { (notch_left - GAP).max(outer) } else { (lx + MAC_GAP - GAP).max(outer) };
    for i in items.iter().filter(|i| i.kind == Island::Apps) {
        out.push(Placed { kind: i.kind, x: ((w - i.w) / 2.0).round(), w: i.w });
    }
    // An open panel stays over its island, and on the screen.
    if let Some((g, s)) = grown {
        for p in out.iter_mut().filter(|p| p.kind == g) {
            p.x = (p.x + p.w / 2.0 - s.0 / 2.0).clamp(MARGIN, (w - s.0 - MARGIN).max(MARGIN));
            p.w = s.0;
        }
    }
    (out, menu_stop)
}

/// The edge that something opens from: the one `from` is near.
pub fn edge_near(st: &State, ctx: Ctx, from: Rect) -> Edge {
    if !st.cfg.split() {
        st.cfg.bar.edge
    } else if from.cy() < ctx.h / 2.0 {
        Edge::Top
    } else {
        Edge::Bottom
    }
}

/// Keep the whole row clear, even when a notification makes the pill taller.
pub fn popover(st: &State, sh: &Shared, ctx: Ctx, from: Rect, size: (f32, f32)) -> Rect {
    let gap = if st.cfg.bar.magnify { 16.0 } else { 10.0 };
    let inset = if st.cfg.general.mac_layout && edge_near(st, ctx, from) == Edge::Top { MENU_BAR + 8.0 } else { MARGIN + bar::pill_height(st, sh) + gap };
    let w = size.0.min((ctx.w - 2.0 * MARGIN).max(1.0));
    let h = size.1.min((ctx.h - inset - MARGIN).max(1.0));
    let x = (from.cx() - w / 2.0).clamp(MARGIN, (ctx.w - w - MARGIN).max(MARGIN));
    let y = if edge_near(st, ctx, from) == Edge::Bottom { ctx.h - inset - h } else { inset };
    rect(x, y, w, h)
}

/// A panel of size `s` that floats next to `from`, away from the edge.
pub fn above(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let x = (from.cx() - s.0 / 2.0).clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN));
    let bottom = ctx.h - MARGIN - bar::PILL_H;
    let top = if st.cfg.general.mac_layout { MENU_BAR } else { MARGIN + bar::PILL_H - 3.0 };
    let y = if edge_near(st, ctx, from) == Edge::Bottom { from.y.min(bottom + 3.0) - gap - s.1 } else { from.bottom().max(top) + gap };
    rect(x, y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// A menu at a point: beside the pointer, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    if st.cfg.general.mac_layout {
        let dock_strip = STRIP * bar::dock(st);
        if y > ctx.h - dock_strip {
            return above(st, ctx, rect(x, ctx.h - dock_strip, 0.0, 0.0), s, 4.0);
        }
    } else {
        let bottom = st.cfg.bar.edge == Edge::Bottom;
        if if bottom { y > ctx.h - STRIP } else { y < STRIP } {
            return above(st, ctx, rect(x, if bottom { ctx.h - STRIP } else { STRIP }, 0.0, 0.0), s, 4.0);
        }
    }
    let top = if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y };
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), top.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use zuno_compose::Gfx;
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = zuno_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, polish: false, accent: None };
        (Ctx { apps: 0, monitor: 0, w, h }, State::new(Default::default(), look))
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    #[test]
    fn tray_only_takes_space_for_visible_pins() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let original = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        let mut icon = zuno_platform::tray::Icon::default();
        icon.pin_key = "app:chat:1".into();
        icon.image = Some(zuno_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
        st.tray.push(icon);
        let shown = islands(&st, &sh, &mut ctx, None);
        assert!(shown.iter().any(|(i, r)| *i == Island::Tray && r.w > 0.0));
        st.tray[0].hidden = true;
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        st.tray[0].hidden = false;
        assert_eq!(islands(&st, &sh, &mut ctx, None), shown);
        for i in 2..=30 {
            let mut other = st.tray[0].clone();
            other.pin_key = format!("app:chat:{i}");
            st.cfg.bar.toggle_tray_pin(&other.pin_key);
            st.tray.push(other);
        }
        let width = bar::size(&st, &sh, ctx, Island::Tray).0;
        assert!(width > 42.0 && width <= ctx.w * 0.2);
    }

    #[test]
    fn neighbours_make_room_for_an_open_panel() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0)))] {
                let (mut ctx, st) = screen(w, h);
                let v = islands(&st, &sh, &mut ctx, grown);
                assert!(v.iter().any(|i| i.0 == Island::Pill));
                if let Some((i, s)) = grown {
                    let r = v.iter().find(|x| x.0 == i).unwrap().1;
                    assert_eq!((r.w, r.h), s);
                }
                for (i, r) in &v {
                    assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                }
            }
        }
    }
    #[test]
    fn expanded_music_notch_never_overlaps_left_menus_and_widgets() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.general.mac_layout = true;
        st.cfg.bar.order = Island::ALL.to_vec();
        st.track = Some(zuno_platform::media::Track {
            app: "Chrome".into(),
            title: "We Own The Night".into(),
            artist: "RILL X".into(),
            playing: true,
            position: 3.0,
            duration: 180.0,
            at: std::time::Instant::now(),
            cover: None,
            can_prev: true,
            can_next: true,
            can_seek: false,
            sources: 1,
        });
        let stop = mac_menu_stop(&st, &sh, ctx);
        let placed = islands(&st, &sh, &mut ctx, None);
        let notch = placed.iter().find(|p| p.0 == Island::Pill).unwrap().1;
        for (i, r) in &placed {
            if !matches!(*i, Island::Apps | Island::Pill | Island::Status) && r.x < notch.x {
                assert!(stop <= r.x - GAP + 0.5, "{i:?} at {} overlaps menu_stop {stop}", r.x);
            }
        }
        assert!(stop >= bar::menu_bar_steps(&st, &sh)[0] - 0.5);
    }

    #[test]
    fn the_notch_leaves_the_bar_for_the_top() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.general.notch_enabled = true;
        let get = |v: &[(Island, Rect)], i| v.iter().find(|x| x.0 == i).unwrap().1;
        let rest = islands(&st, &sh, &mut ctx, None);
        let (pill, apps) = (get(&rest, Island::Pill), get(&rest, Island::Apps));
        assert!(pill.y == -LIP && pill.bottom() == NOTCH_H && (pill.cx() - 960.0).abs() <= 1.0 && apps.y > 1000.0);
        // An open panel hangs from the top, and the bar does not move.
        let open = islands(&st, &sh, &mut ctx, Some((Island::Pill, (456.0, 700.0))));
        let panel = get(&open, Island::Pill);
        assert!(panel.y == 0.0 && (panel.w, panel.h) == (456.0, 700.0));
        assert_eq!(rest[1..], open[1..]);
        assert!(popover(&st, &sh, ctx, pill, (400.0, 500.0)).y > pill.bottom());
        assert!(popover(&st, &sh, ctx, apps, (400.0, 500.0)).bottom() < apps.y);
        // With the bar at the top there is nothing to take apart.
        st.cfg.bar.edge = Edge::Top;
        assert_eq!(get(&islands(&st, &sh, &mut ctx, None), Island::Pill).y, get(&islands(&st, &sh, &mut ctx, None), Island::Apps).y - (bar::PILL_H - bar::H) / 2.0);
    }
    #[test]
    fn a_mac_has_a_top_row_and_a_dock() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.general.mac_layout = true;
        let v = islands(&st, &sh, &mut ctx, None);
        for (i, r) in &v {
            assert_eq!(r.cy() > 540.0, *i == Island::Apps, "{i:?} {r:?}");
            assert!(r.x >= 0.0 && r.right() <= 1920.0);
        }
        // Every app is in the dock, however full the top row is.
        st.tasks = (0..14).map(|i| zuno_core::tasks::Task { id: i.to_string(), windows: vec![], pinned: true }).collect();
        let n = st.tasks_on(ctx.monitor).len();
        islands(&st, &sh, &mut ctx, None);
        assert_eq!(ctx.apps, n);
        let island = v.iter().find(|x| x.0 == Island::Pill).unwrap().1;
        let status = v.iter().find(|x| x.0 == Island::Status).unwrap().1;
        assert_eq!((island.y, island.bottom(), status.y, status.h), (-LIP, NOTCH_H, 0.0, MENU_BAR));
        assert_eq!(status.right(), 1920.0);
        let pill = v.iter().find(|x| x.0 == Island::Pill).unwrap().1;
        for (i, r) in v.iter().filter(|x| x.0 != Island::Pill && x.0 != Island::Apps) {
            assert!(r.right() <= pill.x || r.x >= pill.right(), "{i:?} runs into the island");
        }
    }
    #[test]
    fn mac_top_bar_shows_and_auto_aligns_enabled_widgets_without_overlap() {
        let sh = shared();
        for w in [1920.0, 1536.0] {
            let (mut ctx, mut st) = screen(w, 1080.0);
            st.cfg.general.mac_layout = true;
            st.cfg.bar.order = Island::ALL.iter().copied().filter(|i| *i != Island::Tray).collect();
            let v = islands(&st, &sh, &mut ctx, None);
            let pill = v.iter().find(|x| x.0 == Island::Pill).unwrap().1;
            let stop = mac_menu_stop(&st, &sh, ctx);
            let core_menu = bar::menu_bar_steps(&st, &sh)[0];
            assert!(stop >= core_menu, "left widgets crowd app title on {w}");
            let mut top: Vec<(Island, Rect)> = v.iter().copied().filter(|(i, _)| *i != Island::Apps && *i != Island::Pill).collect();
            top.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
            for pair in top.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                assert!(a.1.right() + MAC_GAP - 0.5 <= b.1.x, "{a:?} overlaps {b:?} on {w}");
            }
            for (i, r) in &top {
                assert!(r.x >= 0.0 && r.right() <= w && r.y == 0.0 && r.h == MENU_BAR, "{i:?} {r:?} out of top bar on {w}");
                assert!(r.right() <= pill.x || r.x >= pill.right(), "{i:?} overlaps notch on {w}");
            }
            for must in [Island::Memory, Island::Cpu, Island::Disk, Island::Network, Island::Ai, Island::Github, Island::Currency, Island::Notes, Island::ScreenTime, Island::Wallpaper, Island::Status]
            {
                assert!(top.iter().any(|(i, _)| *i == must), "{must:?} missing on {w}");
            }
        }
    }
    #[test]
    fn popovers_clear_the_bar_on_both_edges() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (800.0, 600.0), (540.0, 960.0)] {
            let (mut ctx, mut st) = screen(w, h);
            for edge in [Edge::Bottom, Edge::Top] {
                st.cfg.bar.edge = edge;
                let row = islands(&st, &sh, &mut ctx, None);
                for (_, from) in &row {
                    for size in [(640.0, 740.0), (800.0, 478.0), (384.0, 500.0)] {
                        let r = popover(&st, &sh, ctx, *from, size);
                        assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MARGIN && r.bottom() <= h - MARGIN, "{r:?} on {w}x{h}");
                        for (_, island) in &row {
                            match edge {
                                Edge::Bottom => assert!(r.bottom() + 10.0 <= island.y),
                                Edge::Top => assert!(r.y >= island.bottom() + 10.0),
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn start_and_search_share_an_anchor() {
        let sh = shared();
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.magnify = false;
        let button = rect(902.0, 1033.0, 36.0, 32.0);
        for size in [(640.0, 615.0), (800.0, 478.0)] {
            let r = popover(&st, &sh, ctx, button, size);
            assert_eq!((r.w, r.h), size);
            assert_eq!(r.cx(), button.cx());
            assert_eq!(r.bottom(), ctx.h - MARGIN - bar::PILL_H - 10.0);
        }
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        st.cfg.bar.order = Island::ALL.to_vec();
        for w in [1920.0, 1366.0, 1080.0, 800.0] {
            let mut ctx = screen(w, 900.0).0;
            let v = islands(&st, &sh, &mut ctx, None);
            for must in [Island::Pill, Island::Status, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            let (first, last) = (v[0].1, v[v.len() - 1].1);
            assert!(first.x >= MARGIN && (first.x - (w - last.right())).abs() <= 1.0, "{first:?} {last:?} on {w}");
        }
    }
    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let (ctx, st) = screen(1366.0, 768.0);
        for x in [0.0, 700.0, 1366.0] {
            let r = above(&st, ctx, rect(x, 720.0, 40.0, 40.0), (400.0, 600.0), 10.0);
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() < 720.0);
            let r = at(&st, ctx, x, 767.0, (200.0, 300.0));
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h);
        }
    }
}
