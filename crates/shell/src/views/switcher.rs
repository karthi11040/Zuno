//! Alt+Tab: pictures of every window with its name underneath, filtered by typing.
use crate::state::*;
use crate::ui::*;
use zuno_core::i18n::tr;
use zuno_core::rect;

const PAD: f32 = 16.0;
const HEAD: f32 = 36.0;

/// Columns and tile size for `n` windows on this screen.
fn grid(n: usize, ctx: Ctx) -> (usize, f32, f32) {
    let n = n.max(1);
    let room = (ctx.w * 0.86 - 2.0 * PAD, ctx.h * 0.74 - 2.0 * PAD);
    let tile = |cols: usize| (room.0 / cols as f32).min(330.0).min((room.1 / n.div_ceil(cols) as f32 - HEAD) * 1.6);
    // As big as possible while everything fits. Several ways to do that: rather wide than tall, and full rows.
    let most = (1..=n.min(9)).map(tile).fold(0.0, f32::max);
    let shape = |cols: usize| {
        let rows = n.div_ceil(cols);
        let wide = cols as f32 * most / (rows as f32 * (most / 1.6 + HEAD));
        (wide / 2.2).ln().abs() + 0.3 * (cols * rows - n) as f32
    };
    let cols = (1..=n.min(9)).filter(|c| tile(*c) > most - 0.5).min_by(|a, b| shape(*a).total_cmp(&shape(*b))).unwrap_or(1);
    (cols, most, most / 1.6 + HEAD)
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let n = st.switch.len();
    let filter = if st.draft(Field::Filter).is_empty() { 0.0 } else { 40.0 };
    if n == 0 {
        return (380.0, 130.0 + filter);
    }
    let (cols, w, h) = grid(n, ctx);
    ((cols as f32 * w + 2.0 * PAD).max(260.0), n.div_ceil(cols) as f32 * h + 2.0 * PAD + filter)
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    if !st.draft(Field::Filter).is_empty() {
        let mut f = a.cut_top(34.0);
        a.cut_top(6.0);
        ui.p.icon(g::SEARCH, f.cut_left(28.0), 14.0, c.dim);
        ui.edit(f, Field::Filter, "", 14.0);
    }
    if st.switch.is_empty() {
        return ui.empty(a, g::WINDOW, tr("No windows"), if st.draft(Field::Filter).is_empty() { "" } else { tr("Nothing matches") });
    }
    let (cols, w, h) = grid(st.switch.len(), ui.ctx);
    let left = a.cx() - cols as f32 * w / 2.0;
    for (i, hwnd) in st.switch.iter().enumerate() {
        let Some(win) = st.wins.iter().find(|x| x.hwnd == *hwnd) else { continue };
        let id = st.owner.get(hwnd).cloned().unwrap_or_default();
        let r = rect(left + (i % cols) as f32 * w, a.y + (i / cols) as f32 * h, w, h).inset(4.0, 4.0);
        let on = i == st.selected;
        // The chosen one is a tinted card with a mark under it.
        if on {
            ui.p.fill(r, 18.0, c.accent.alpha(0.2));
            ui.p.fill(rect(r.cx() - 16.0, r.bottom() - 4.0, 32.0, 3.0), 1.5, c.accent);
        }
        let s = ui.spot(r, &win.title, 18.0, Act::Window(*hwnd));
        s.role = Role::Radio(on);
        s.glow = None;
        let shot = rect(r.x + 7.0, r.y + 7.0, r.w - 14.0, r.h - HEAD - 7.0);
        ui.p.fill(shot, 12.0, c.card);
        // The icon stays for a window that has no picture to give; a picture covers it.
        ui.picture(&IconRef::App(id.clone()), shot.center(48.0, 48.0));
        ui.out.thumbs.push((*hwnd, shot));
        // Under the picture: what it is, in the middle, and a way to close the chosen one.
        let mut t = rect(r.x + 10.0, shot.bottom() + 4.0, r.w - 20.0, 22.0);
        let end = t.cut_right(26.0);
        if on {
            ui.icon_button(end.center(24.0, 24.0), g::CLOSE, tr("Close"), Act::CloseWindow(*hwnd));
        }
        t.cut_left(26.0);
        let w = (ui.p.measure(&win.title, 12.0, 600) + 25.0).min(t.w);
        let mut t = rect(t.cx() - w / 2.0, t.y, w, t.h);
        ui.picture(&IconRef::App(id), t.cut_left(18.0).center(17.0, 17.0));
        t.cut_left(7.0);
        ui.text(&win.title, t, 12.0, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn any_number_of_windows_fits_the_screen() {
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (1080.0, 1920.0), (2560.0, 1440.0)] {
            let ctx = Ctx { apps: 0, monitor: 0, w, h };
            for n in 1..60 {
                let (cols, tw, th) = grid(n, ctx);
                assert!(cols as f32 * tw + 2.0 * PAD <= w && n.div_ceil(cols) as f32 * th + 2.0 * PAD <= h * 0.8, "{n} on {w}x{h}");
                assert!(tw > 40.0, "{n} on {w}x{h}: {tw}");
            }
        }
    }

    #[test]
    fn wide_rather_than_tall() {
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let cols = |n| grid(n, ctx).0;
        assert_eq!((cols(1), cols(2), cols(3), cols(4)), (1, 2, 3, 2));
        assert_eq!((cols(5), cols(6), cols(7), cols(8), cols(9)), (3, 3, 4, 4, 3));
    }
}
