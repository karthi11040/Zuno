//! Settings. Each page is a list of rows; every change applies at once.
use super::bar::{limit, utc};
use super::welcome::mark;
use crate::state::*;
use crate::ui::*;
use std::rc::Rc;
use zuno_core::config::*;
use zuno_core::date::minutes;
use zuno_core::i18n::{plural, tr};
use zuno_core::release::Version;
use zuno_core::usage::seats;
use zuno_core::{rect, Rect};

pub const W: f32 = 880.0;
pub const H: f32 = 620.0;
const NAV: f32 = 216.0;
const ROW_PAD: f32 = 16.0;
const ROW_RADIUS: f32 = 14.0;

fn page(p: Page) -> (char, &'static str) {
    match p {
        Page::General => (g::SETTINGS, tr("General")),
        Page::Look => (g::BRUSH, tr("Appearance")),
        Page::Bar => (g::APPS, tr("Bar")),
        Page::Notch => (g::WINDOW, tr("Notch")),
        Page::Groups => (g::FOLDER, tr("Desktop groups")),
        Page::Home => (g::HOME, tr("Home panel")),
        Page::Search => (g::SEARCH, tr("Start and search")),
        Page::Alerts => (g::BELL, tr("Notifications")),
        Page::Keys => (g::KEYBOARD, tr("Shortcuts")),
        Page::Ai => (g::BOLT, tr("AI limits")),
        Page::Feeds => (g::GLOBE, tr("Weather and accounts")),
        Page::Privacy => (g::SHIELD, tr("Privacy")),
        Page::About => (g::INFO, tr("About")),
    }
}

fn page_keywords(p: Page) -> &'static str {
    match p {
        Page::General => "language startup update reset uninstall autostart",
        Page::Look => "theme color dark light wallpaper font opacity glass blur animation accent",
        Page::Bar => "taskbar macbook dock width menu file edit view go window help tray pins disk network battery screen time apps",
        Page::Notch => "island lyrics compact expanded music toast pill battery ring camera",
        Page::Groups => "desktop widget recycle bin dustbin clock calendar photo todo weather system battery group rename icon",
        Page::Home => "panel lyrics compact expanded agenda todo notes clipboard music",
        Page::Search => "start menu files drive google index shortcut",
        Page::Alerts => "notification banner dnd do not disturb sound screenshot code",
        Page::Keys => "hotkey shortcut keyboard ctrl alt shift",
        Page::Ai => "claude openai gemini codex limit usage quota token",
        Page::Feeds => "weather city github currency calendar account",
        Page::Privacy => "camera microphone screen location privacy indicator",
        Page::About => "version github release update license credit",
    }
}

pub fn draw(ui: &mut Ui, p: Page) {
    let c = ui.c;
    let mut a = ui.p.area();
    let mut nav = a.cut_left(NAV).inset(12.0, 14.0);
    let mut top = nav.cut_top(46.0);
    top.cut_left(8.0);
    mark(ui, top.cut_left(22.0).center(20.0, 20.0));
    top.cut_left(10.0);
    ui.text(zuno_core::APP, top, 15.0, 600, c.text);
    // Search input to filter Settings pages & features.
    let sr = nav.cut_top(34.0);
    ui.field(sr, Field::Settings, tr("Search settings…"), Some(g::SEARCH), 13.0);
    nav.cut_top(8.0);
    let q_low = ui.st.draft(Field::Settings).trim().to_lowercase();
    for x in Page::ALL {
        let (gl, name) = page(x);
        if !q_low.is_empty() && !name.to_lowercase().contains(&q_low) && !page_keywords(x).contains(&q_low) {
            continue;
        }
        let r = nav.cut_top(40.0).inset(0.0, 1.5);
        let on = x == p;
        if on {
            ui.out.ring = Some((r, 12.0));
        }
        ui.spot(r, name, 12.0, Act::Open(What::Settings(x))).role = Role::Radio(on);
        let mut q = r.inset(11.0, 0.0);
        ui.p.icon(gl, q.cut_left(18.0), 15.0, if on { c.accent } else { c.dim });
        q.cut_left(11.0);
        ui.text(name, q, 13.0, if on { 600 } else { 400 }, c.text);
        if x == Page::About && ui.st.update.newer().is_some() {
            ui.p.circle(r.right() - 14.0, r.cy(), 3.5, c.accent);
        }
    }
    ui.p.fill(rect(a.x, a.y + 16.0, 1.0, a.h - 32.0), 0.0, c.line);
    let mut a = a.inset(26.0, 16.0);
    let mut head = a.cut_top(42.0);
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::CLOSE, tr("Close"), Act::Close);
    ui.text(page(p).1, head, 20.0, 600, c.text);
    ui.spot(head, tr("Move"), 0.0, Act::MoveSheet).glow = None;
    a.cut_top(8.0);
    // Measure the page by laying it out without painting.
    let h = {
        let mut l = List { ui, a: rect(0.0, 0.0, a.w, 1e5), dry: true };
        rows(&mut l, p);
        1e5 - l.a.h
    };
    ui.out.body = Some((a, h + 12.0));
}

pub fn body(ui: &mut Ui, p: Page) {
    let a = ui.p.area();
    rows(&mut List { ui, a, dry: false }, p);
}

struct List<'u, 'a, 'p> {
    ui: &'u mut Ui<'a, 'p>,
    a: Rect,
    dry: bool,
}

type Pick<'x> = (&'x str, bool, Change);

impl List<'_, '_, '_> {
    fn section(&mut self, s: &str) {
        self.a.cut_top(8.0);
        let r = self.a.cut_top(28.0);
        if !self.dry {
            self.ui.text(s, r.inset(4.0, 0.0), 12.5, 600, self.ui.c.dim);
        }
    }
    /// Inline controls use the padded content area. A switch uses the entire card.
    fn row(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        self.card(title, sub, ctl).map(|r| r.inset(ROW_PAD, 0.0))
    }
    fn card(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        let r = self.a.cut_top(if sub.is_empty() { 50.0 } else { 62.0 }).inset(0.0, 3.0);
        if self.dry {
            return None;
        }
        let c = self.ui.c;
        self.ui.p.fill(r, ROW_RADIUS, c.card);
        let q = r.inset(ROW_PAD, 0.0);
        let w = q.w - ctl - 14.0;
        if sub.is_empty() {
            self.ui.text(title, rect(q.x, q.y, w, q.h), 13.5, 400, c.text);
        } else {
            self.ui.text(title, rect(q.x, q.y + 9.0, w, 20.0), 13.5, 400, c.text);
            self.ui.text(sub, rect(q.x, q.y + 29.0, w, 18.0), 12.0, 400, c.faint);
        }
        Some(r)
    }
    fn toggle(&mut self, title: &str, sub: &str, on: bool, f: fn(&mut Config)) {
        self.switch(title, sub, on, Act::Set(Rc::new(f)));
    }
    fn switch(&mut self, title: &str, sub: &str, on: bool, act: Act) {
        if let Some(r) = self.card(title, sub, 44.0) {
            self.ui.toggle(r, ROW_PAD, ROW_RADIUS, on, title, act);
        }
    }
    fn pick(&mut self, title: &str, sub: &str, items: &[Pick]) {
        let w = items.iter().map(|i| self.ui.p.measure(i.0, 12.5, 600)).fold(0.0, f32::max) + 26.0;
        let w = (w * items.len() as f32).min((self.a.w - 2.0 * ROW_PAD) * 0.62);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 17.0, w, 34.0);
        let v: Vec<_> = items.iter().map(|(l, on, f)| (l.to_string(), *on, Act::Set(f.clone()))).collect();
        let from = self.ui.out.spots.len();
        self.ui.segments(r, &v);
        // Whoever cannot see the row hears which one it is.
        self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
    }
    /// One island: its place in the bar with arrows to change it, and a switch unless it is part of the bar itself.
    fn island(&mut self, i: Island, at: Option<usize>, n: usize) {
        let name = island_name(i);
        let Some(r) = self.card(name, "", 130.0) else { return };
        let c = self.ui.c;
        let mut q = r.inset(ROW_PAD, 0.0);
        let switch = q.cut_right(42.0);
        if !i.fixed() && i != Island::Tray {
            let on = at.is_some();
            let t = rect(switch.x, switch.cy() - 12.0, 42.0, 24.0);
            self.ui.p.fill(t, 12.0, if on { c.accent } else { c.track });
            self.ui.p.circle(if on { t.right() - 12.0 } else { t.x + 12.0 }, t.cy(), 8.5, if on { c.on_accent } else { c.dim });
            let act = Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != i) } else { c.bar.order.push(i) }));
            self.ui.spot(t, name, 12.0, act).role = Role::Toggle(on);
        }
        let Some(at) = at else { return };
        q.cut_right(12.0);
        for (glyph, label, to) in [(g::DOWN, tr("Move later"), at + 1), (g::UP, tr("Move earlier"), at.wrapping_sub(1))] {
            let b = q.cut_right(34.0).center(30.0, 30.0);
            if to >= n {
                self.ui.p.icon(glyph, b, 12.0, c.faint.alpha(0.3));
                continue;
            }
            let act = Act::Set(Rc::new(move |c| {
                if at < c.bar.order.len() && to < c.bar.order.len() {
                    c.bar.order.swap(at, to);
                }
            }));
            self.ui.p.fill(b, 9.0, c.track);
            self.ui.icon_button(b, glyph, label, act).detail = name.into();
        }
    }
    fn button(&mut self, title: &str, sub: &str, label: &str, act: Act) {
        let w = self.ui.p.measure(label, 13.0, 600) + 32.0;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail =
                [title, sub].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>().join(", ");
        }
    }
    fn field(&mut self, title: &str, sub: &str, f: Field, hint: &str) {
        let w = (self.a.w - 2.0 * ROW_PAD) * 0.36;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.field(rect(q.right() - w, q.cy() - 17.0, w, 34.0), f, hint, None, 13.0);
            if let Some(s) = self.ui.out.spots.last_mut() {
                s.detail = title.into();
            }
        }
    }
    fn note(&mut self, s: &str) {
        let w = self.a.w - 8.0;
        let h = self.ui.p.shared().measure(s, 12.5, 400, Some(w)).1;
        let r = self.a.cut_top(h + 12.0);
        if !self.dry {
            self.ui.para(s, rect(r.x + 4.0, r.y + 4.0, w, h), 12.5, self.ui.c.dim);
        }
    }
}

macro_rules! picks {
    ($cur:expr, $a:ident . $b:ident; $($label:expr => $val:expr),+ $(,)?) => {
        &[$(($label, $cur == $val, Rc::new(|c: &mut Config| c.$a.$b = $val) as Change)),+]
    };
}

pub fn island_name(i: Island) -> &'static str {
    match i {
        Island::Status => tr("Clock and status"),
        Island::Tray => tr("Tray icons"),
        Island::Pill => tr("Pill"),
        Island::Apps => tr("Apps"),
        Island::Memory => tr("Memory"),
        Island::Cpu => tr("Processor"),
        Island::Disk => tr("Disks"),
        Island::Network => tr("Network"),
        Island::Ai => tr("AI limits"),
        Island::Github => "GitHub",
        Island::Currency => "Currency",
        Island::Notes => "Notes",
        Island::ScreenTime => tr("Screen time"),
        Island::Wallpaper => tr("Wallpaper"),
    }
}

fn rows(l: &mut List, p: Page) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    match p {
        Page::General => {
            l.section(tr("Basics"));
            let called = |x: Lang| if x == Lang::Auto { tr("Automatic") } else { zuno_core::i18n::name(x) };
            let now = format!("{}  {}", called(cfg.general.language), if st.lang_open { '▴' } else { '▾' });
            l.button(tr("Language"), "", &now, Act::Languages);
            if st.lang_open {
                for &x in Lang::ALL {
                    let on = x == cfg.general.language;
                    if let Some(r) = l.card(called(x), "", 24.0) {
                        if on {
                            l.ui.p.icon(g::CHECK, rect(r.right() - ROW_PAD - 16.0, r.y, 16.0, r.h), 13.0, l.ui.c.accent);
                        }
                        l.ui.spot(r, called(x), ROW_RADIUS, Act::Set(Rc::new(move |c| c.general.language = x))).role = Role::Radio(on);
                    }
                }
            }
            l.field(tr("What to call you"), "", Field::Name, st.user.split(' ').next().unwrap_or(""));
            l.pick(tr("Size"), "", picks!(cfg.general.size, general.size; tr("Small") => Size::Small, tr("Normal") => Size::Normal, tr("Large") => Size::Large, tr("Larger") => Size::Larger));
            l.pick(tr("Clock"), "", picks!(cfg.general.clock, general.clock; tr("Automatic") => Clock::Auto, "24 h" => Clock::H24, "12 h" => Clock::H12));
            l.toggle(tr("Week starts on Monday"), "", cfg.general.week_starts_monday, |c| c.general.week_starts_monday ^= true);
            l.section("Windows");
            l.switch(tr("Start with Windows"), "", st.autostart, Act::Autostart(!st.autostart));
            l.toggle(tr("Replace the taskbar"), tr("The Windows taskbar hides while this runs"), cfg.general.replace_taskbar, |c| c.general.replace_taskbar ^= true);
            l.toggle(tr("Step aside for games"), tr("Hides everything and lets go of the keyboard while a game is full screen"), cfg.games.step_aside, |c| c.games.step_aside ^= true);
        }
        Page::Look => {
            l.section(tr("Glass"));
            l.pick(tr("Theme"), "", picks!(cfg.look.theme, look.theme; tr("Dark") => Theme::Dark, tr("Light") => Theme::Light, tr("Like Windows") => Theme::Auto));
            l.pick(
                tr("Background"),
                tr("Live blurs what is behind; wallpaper costs less"),
                picks!(cfg.look.glass, look.glass; tr("Live") => Glass::Live, tr("Wallpaper") => Glass::Wallpaper, tr("Solid") => Glass::Solid),
            );
            if let Some(q) = l.row(tr("Tint"), tr("How strongly the glass is coloured"), 230.0) {
                let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
                l.ui.slider(r, (cfg.look.tint - 0.3) / 0.65, None, tr("Tint"), Slide::Tint);
            }
            accent(l);
            l.field(tr("Typeface"), tr("Name of an installed font; empty for the system one"), Field::Font, "Segoe UI");
            l.section(tr("Motion"));
            l.pick(tr("Character"), "", picks!(cfg.look.style, look.style; tr("Springy") => MotionStyle::Springy, tr("Calm") => MotionStyle::Calm));
            l.pick(tr("Speed"), "", picks!(cfg.look.speed, look.speed; tr("Relaxed") => MotionSpeed::Relaxed, tr("Normal") => MotionSpeed::Normal, tr("Snappy") => MotionSpeed::Snappy));
            l.toggle(tr("Scroll long titles"), "", cfg.look.marquee, |c| c.look.marquee ^= true);
            l.toggle(tr("Colour from the album cover"), "", cfg.look.album_colour, |c| c.look.album_colour ^= true);
            if !st.look.animations {
                l.note(tr("Animation effects are switched off in Windows, so everything appears at once here too."));
            }
        }
        Page::Bar => {
            l.toggle(tr("MacBook style"), tr("A bar along the top, the island in the middle and a dock below"), cfg.general.mac_layout, |c| c.general.mac_layout ^= true);
            if cfg.general.mac_layout {
                l.toggle(tr("Show app menus"), tr("File, Edit, View, Go, Window, Help on the top bar"), cfg.bar.show_menus, |c| c.bar.show_menus ^= true);
                l.pick(tr("Top bar width"), "", picks!(cfg.bar.top_width, bar.top_width; "100%" => 1.0, "85%" => 0.85, "70%" => 0.7, "55%" => 0.55));
                l.pick(tr("Dock size"), "", picks!(cfg.bar.dock_size, bar.dock_size; tr("Small") => 1.0, tr("Normal") => 1.3, tr("Large") => 1.6, tr("Larger") => 1.9));
            }
            l.section(tr("Position"));
            l.pick(tr("Place on the screen"), "", picks!(cfg.bar.edge, bar.edge; tr("Bottom") => Edge::Bottom, tr("Top") => Edge::Top));
            l.toggle(tr("On every screen"), "", cfg.bar.all_screens, |c| c.bar.all_screens ^= true);
            if cfg.bar.all_screens {
                l.pick(
                    tr("Open apps"),
                    tr("On the bar of each screen"),
                    picks!(cfg.bar.apps_on, bar.apps_on; tr("All") => AppsOn::Everywhere, tr("All on main") => AppsOn::MainAndOwn, tr("Only its own") => AppsOn::Own),
                );
            }
            l.toggle(tr("Floating panels"), tr("Open panels without moving the icons on the bar"), cfg.bar.floating_panels, |c| c.bar.floating_panels ^= true);
            l.pick(
                tr("Hide by itself"),
                tr("Touch the edge of the screen to bring it back"),
                picks!(cfg.bar.hide, bar.hide; tr("Never") => Hide::Never, tr("When in the way") => Hide::Covered, tr("Always") => Hide::Always),
            );
            match cfg.bar.hide {
                Hide::Never => l.toggle(tr("Keep space for the bar"), tr("Maximised windows end above it"), cfg.bar.reserve_space, |c| c.bar.reserve_space ^= true),
                Hide::Covered => l.note(tr("The bar leaves while a window reaches it. The pill still comes out for notifications, codes and the volume.")),
                Hide::Always => l.note(tr("The pill still comes out for notifications, codes and the volume.")),
            }
            l.section(tr("Islands"));
            l.note(tr("Drag islands along the bar, or use the arrows. The list is in the order of the bar."));
            l.button(tr("Tray icons"), "", tr("Choose"), Act::Open(What::Quick(Quick::Tray)));
            // What is on the bar, left to right, and then what could be.
            let off = Island::ALL.iter().copied().filter(|i| !cfg.bar.order.contains(i) && *i != Island::Tray);
            for i in cfg.bar.order.iter().copied().chain(off) {
                let at = cfg.bar.order.iter().position(|x| *x == i);
                l.island(i, at, cfg.bar.order.len());
            }
            if cfg.bar.order.contains(&Island::Disk) {
                l.pick(tr("On the disk island"), "", picks!(cfg.bar.disk, bar.disk; tr("Free space") => DiskShows::Free, tr("Activity") => DiskShows::Activity));
            }
            l.section(tr("Apps"));
            l.toggle(tr("Middle-click to close an app"), tr("Closes all its windows instead of opening a new one"), cfg.bar.middle_click_closes, |c| c.bar.middle_click_closes ^= true);
            if let Some(q) = l.row(tr("App icon size"), "", 250.0) {
                let size = cfg.bar.icon_size;
                let slider = rect(q.right() - 198.0, q.cy() - 14.0, 132.0, 28.0);
                let range = Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN;
                l.ui.slider(slider, (size - Bar::ICON_SIZE_MIN) / range, None, tr("App icon size"), Slide::IconSize);
                let color = l.ui.c.text;
                l.ui.right(&format!("{} px", size as u32), rect(q.right() - 58.0, q.y, 58.0, q.h), 12.5, 400, color);
            }
            l.toggle(tr("Magnify icons"), "", cfg.bar.magnify, |c| c.bar.magnify ^= true);
            l.toggle(tr("Show names while pointing"), "", cfg.bar.labels, |c| c.bar.labels ^= true);
            for id in &cfg.bar.hidden_apps {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Hidden from the bar"), tr("Show again"), Act::Set(Rc::new(move |c| c.bar.hidden_apps.retain(|x| *x != k))));
            }
        }
        Page::Home => {
            l.section(tr("What the pill opens"));
            l.toggle(tr("Music"), "", cfg.home.media, |c| c.home.media ^= true);
            l.toggle(tr("Song lyrics"), tr("Asks lrclib.net by title and artist"), cfg.home.lyrics, |c| c.home.lyrics ^= true);
            if cfg.home.lyrics {
                l.pick(tr("Lyrics view"), "", picks!(cfg.home.lyrics_view, home.lyrics_view; "Compact" => LyricsView::Compact, "Expanded" => LyricsView::Expanded));
            }
            l.toggle(tr("Timer and focus"), "", cfg.home.timer, |c| c.home.timer ^= true);
            l.toggle(tr("Stash"), tr("Remembers what you copied"), cfg.home.stash, |c| c.home.stash ^= true);
            l.toggle(tr("To do"), "", cfg.home.todo, |c| c.home.todo ^= true);
            l.toggle(tr("Notifications"), "", cfg.home.notifications, |c| c.home.notifications ^= true);
            l.toggle(tr("Calendar"), "", cfg.home.calendar, |c| c.home.calendar ^= true);
            l.section(tr("Focus"));
            l.pick(tr("Length"), "", picks!(cfg.home.focus_minutes, home.focus_minutes; "15" => 15, "25" => 25, "45" => 45, "60" => 60, "90" => 90));
        }
        Page::Search => {
            l.section(tr("Search"));
            l.pick(
                tr("Search the web with"),
                "",
                picks!(cfg.search.engine, search.engine; "Google" => Engine::Google, "DuckDuckGo" => Engine::DuckDuckGo, "Bing" => Engine::Bing, "Brave" => Engine::Brave),
            );
            l.toggle(tr("Find files"), tr("Uses the index Windows already keeps"), cfg.search.files, |c| c.search.files ^= true);
            l.section(tr("Start"));
            l.toggle(tr("Show recent files"), "", cfg.search.recent, |c| c.search.recent ^= true);
            l.toggle(tr("Show all apps"), tr("Without them only the pinned ones; search still finds everything"), cfg.search.all_apps, |c| c.search.all_apps ^= true);
            l.section(tr("Good to know"));
            l.note(tr("Type a sum to calculate it, “timer 10” to start a timer, “yt”, “gh”, “wiki” or “maps” and a few words to search there."));
        }
        Page::Notch => {
            l.section(tr("Notch / Dynamic Island"));
            l.toggle(tr("Enable Notch"), tr("Runs as a separate top Dynamic Island without moving your bottom taskbar"), cfg.general.notch_enabled, |c| {
                c.general.notch_enabled ^= true;
            });
            l.pick(tr("Open the notch"), "", picks!(cfg.general.notch_hover, general.notch_hover; tr("On click") => false, tr("On hover") => true));
            l.toggle(tr("Song lyrics"), tr("Asks lrclib.net by title and artist"), cfg.home.lyrics, |c| c.home.lyrics ^= true);
            if cfg.home.lyrics {
                l.pick(tr("Lyrics view"), "", picks!(cfg.home.lyrics_view, home.lyrics_view; "Compact" => LyricsView::Compact, "Expanded" => LyricsView::Expanded));
            }
            l.toggle(tr("Show notifications in pill"), "", cfg.alerts.in_pill, |c| c.alerts.in_pill ^= true);
            l.toggle(tr("Device and power alerts"), tr("Plugging in, pulling out, charger, connections and updates"), cfg.alerts.devices, |c| c.alerts.devices ^= true);
            l.toggle(tr("Battery ring in the notch"), "", cfg.alerts.battery_ring, |c| c.alerts.battery_ring ^= true);
            l.toggle(tr("Offer login codes"), tr("A code from a message is one click from the clipboard"), cfg.alerts.codes, |c| c.alerts.codes ^= true);
            l.toggle(tr("Screenshots in pill"), tr("They wait in the pill for 90 seconds, ready to drag"), cfg.alerts.shots, |c| c.alerts.shots ^= true);
        }
        Page::Groups => {
            l.section(tr("Desktop groups"));
            l.toggle(tr("Enable Desktop groups"), tr("Named pieces of glass on the desktop, below every window"), cfg.general.desktop_groups, |c| c.general.desktop_groups ^= true);
            if cfg.general.desktop_groups {
                l.field(tr("New group"), tr("Type a name and press Enter"), Field::Group, tr("Name"));
                // A widget that is on the desktop is not offered a second time.
                for k in zuno_core::zones::Kind::WIDGETS.into_iter().filter(|k| !st.zones.iter().any(|z| z.kind == *k)) {
                    l.button(crate::acts::kind_name(k), tr("A widget on the desktop"), tr("Add"), Act::WidgetNew(k));
                }
                // What is on the desktop already can be customised or removed here.
                for z in st.zones.iter().filter(|z| z.kind != zuno_core::zones::Kind::Group) {
                    let name = crate::acts::kind_name(z.kind);
                    let pct = (z.opacity * 100.0).round() as i32;
                    let sub = if matches!(z.kind, zuno_core::zones::Kind::Photo | zuno_core::zones::Kind::Clock | zuno_core::zones::Kind::Calendar | zuno_core::zones::Kind::System) {
                        format!("{pct}% · {}", crate::views::zone::style_label(z))
                    } else {
                        format!("{} {pct}%", tr("Opacity"))
                    };
                    if let Some(q) = l.row(name, &sub, 152.0) {
                        let c = l.ui.c;
                        let mut right = q;
                        let del = right.cut_right(32.0).center(30.0, 30.0);
                        l.ui.icon_button(del, g::DELETE, tr("Delete"), Act::ZoneRemove(z.id)).detail = name.into();
                        right.cut_right(4.0);
                        let cust = right.cut_right(32.0).center(30.0, 30.0);
                        l.ui.p.fill(cust, 8.0, c.track);
                        l.ui.icon_button(cust, g::EDIT, tr("Customize & opacity"), Act::ZoneRename(z.id));
                        right.cut_right(4.0);
                        let plus = right.cut_right(30.0).center(28.0, 28.0);
                        l.ui.p.fill(plus, 8.0, c.track);
                        l.ui.icon_button(plus, g::ADD, tr("More opaque"), Act::ZoneGlass(z.id, z.opacity + 0.15));
                        right.cut_right(4.0);
                        let minus = right.cut_right(30.0).center(28.0, 28.0);
                        l.ui.button(minus, None, "−", Kind::Normal, Act::ZoneGlass(z.id, z.opacity - 0.15)).detail = tr("More transparent").into();
                    }
                }
                for z in st.zones.iter().filter(|z| z.kind == zuno_core::zones::Kind::Group) {
                    let n = z.items.len() + z.tabs.iter().map(|t| t.items.len()).sum::<usize>();
                    let sub = plural(n as u64, "item", "items", ["element", "elementy", "elementów"]);
                    if let Some(q) = l.row(&z.name, &sub, 120.0) {
                        let c = l.ui.c;
                        let mut right = q;
                        let del = right.cut_right(32.0).center(30.0, 30.0);
                        l.ui.icon_button(del, g::DELETE, tr("Remove"), Act::ZoneRemove(z.id)).detail = z.name.clone();
                        right.cut_right(4.0);
                        let ico = right.cut_right(32.0).center(30.0, 30.0);
                        l.ui.p.fill(ico, 8.0, c.track);
                        l.ui.icon_button(ico, g::PICTURE, tr("Change icon…"), Act::ChooseIcon(format!("zone:{}", z.id)));
                        right.cut_right(4.0);
                        let ren = right.cut_right(32.0).center(30.0, 30.0);
                        l.ui.p.fill(ren, 8.0, c.track);
                        l.ui.icon_button(ren, g::EDIT, tr("Rename"), Act::ZoneRename(z.id));
                    }
                }
                l.note(tr("Drop files, folders or programs on a group. They stay where they are; the group only points to them. Move it by its header, resize it by the corner, and click the header to roll it up."));
            }
        }
        Page::Alerts => {
            l.section(tr("Notifications"));
            l.toggle(tr("Do not disturb"), tr("New ones wait quietly in the home panel"), cfg.alerts.do_not_disturb, |c| c.alerts.do_not_disturb ^= true);
            l.toggle(tr("Show in the pill"), "", cfg.alerts.in_pill, |c| c.alerts.in_pill ^= true);
            l.toggle(tr("Direct reply & suggestions"), tr("Reply to WhatsApp and message notifications right from the top pill with quick-reply suggestions"), cfg.alerts.quick_reply, |c| {
                c.alerts.quick_reply ^= true
            });
            l.pick(tr("For how long"), "", picks!(cfg.alerts.seconds, alerts.seconds; "4 s" => 4, "6 s" => 6, "10 s" => 10, "20 s" => 20, "30 s" => 30, "60 s" => 60));
            l.toggle(tr("Offer login codes"), tr("A code from a message is one click from the clipboard"), cfg.alerts.codes, |c| c.alerts.codes ^= true);
            l.toggle(tr("Screenshots"), tr("They wait in the pill for a moment, to be dragged where you need them"), cfg.alerts.shots, |c| c.alerts.shots ^= true);
            l.section(tr("From other programs"));
            for id in &cfg.alerts.muted {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Muted"), tr("Unmute"), Act::Set(Rc::new(move |c| c.alerts.muted.retain(|x| *x != k))));
            }
            if st.notes_denied {
                l.button(tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"), tr("Open settings"), Act::Url("ms-settings:privacy-notifications".into()));
            }
            l.button(tr("Windows shows its own banners too"), tr("You can switch them off there"), tr("Open settings"), Act::Url("ms-settings:notifications".into()));
        }
        Page::Keys => {
            l.section(tr("Shortcuts for everything"));
            for (letter, what, _) in crate::hotkeys::all(cfg) {
                if let Some(q) = l.row(what, "", 170.0) {
                    l.ui.right(&format!("Ctrl + Alt + Shift + {letter}"), q, 12.5, 600, l.ui.c.dim);
                }
            }
            l.section(tr("Taken over from Windows"));
            l.toggle(tr("Windows key"), tr("Start, Win+1–9, Win+A, Win+B, Win+S"), cfg.general.win_key, |c| c.general.win_key ^= true);
            l.toggle("Alt+Tab", tr("Live window switcher; type to filter, Del closes"), cfg.general.alt_tab, |c| c.general.alt_tab ^= true);
            l.toggle(tr("Volume keys"), tr("The pill shows the volume instead of the Windows bubble"), cfg.general.media_keys, |c| c.general.media_keys ^= true);
            l.toggle(
                "Win+V",
                if cfg.feeds.clipboard { tr("What you copied, with pictures and a search") } else { tr("Needs “Remember what I copy”, under Privacy") },
                cfg.general.clips_key,
                |c| c.general.clips_key ^= true,
            );
            l.section(tr("All shortcuts"));
            for (k, t) in [
                ("Win", tr("Start and search")),
                ("Win + 1…9", tr("Open or switch to an app on the bar")),
                ("Win + Shift + 1…9", tr("New window of that app")),
                ("Win + A", tr("Quick settings")),
                ("Win + B", tr("Apps in the background")),
                ("Win + V", tr("What you copied")),
                ("Alt + Tab", tr("Switch windows")),
                ("Ctrl + ↵", tr("Open a result as administrator")),
                ("Esc", tr("Close")),
            ] {
                if let Some(q) = l.row(t, "", 190.0) {
                    let w = l.ui.p.measure(k, 12.5, 600) + 20.0;
                    let r = rect(q.right() - w, q.cy() - 13.0, w, 26.0);
                    l.ui.p.fill(r, 8.0, l.ui.c.track);
                    l.ui.center(k, r, 12.5, 600, l.ui.c.dim);
                }
            }
            l.note(tr("While a window that runs as administrator is in front, Windows keeps these keys to itself."));
        }
        Page::Ai => {
            l.section(tr("Where the numbers come from"));
            if st.claude_ready {
                l.button("Claude Code", tr("Connected: limits update while you use it"), tr("Disconnect"), Act::ClaudeDisconnect);
            } else {
                l.button("Claude Code", tr("Reads your limits from its status line, never your account"), tr("Connect"), Act::ClaudeSetup);
            }
            l.toggle("Codex", tr("Reads what it writes down on this PC"), cfg.ai.codex, |c| c.ai.codex ^= true);
            for (i, s) in cfg.ai.sources.iter().enumerate() {
                let name = if s.starts_with("https://") { short_url(s) } else { zuno_platform::util::file_stem(s) };
                let sub = match st.found.own.get(i) {
                    Some(0) => tr("No limits in there").to_string(),
                    Some(n) => plural(*n as u64, "account with limits", "accounts with limits", ["konto z limitami", "konta z limitami", "kont z limitami"]),
                    None => String::new(),
                };
                let gone = s.clone();
                l.button(&name, &sub, tr("Remove"), Act::Set(Rc::new(move |c| c.ai.sources.retain(|x| *x != gone))));
            }
            l.field(tr("Something else"), tr("A JSON file or an https:// address"), Field::Limits, "C:\\…\\limits.json");
            l.button(tr("Example of such a file"), tr("Any program or script can write one"), tr("Copy"), Act::Copy(EXAMPLE.into()));
            if !st.accounts.is_empty() {
                l.section(tr("Accounts"));
                for (p, seat) in st.accounts.iter().zip(seats(&cfg.ai, &st.accounts)) {
                    let used = p.main(cfg.ai.number, utc(st)).map_or(String::new(), |w| limit(&cfg.ai, w.used));
                    let sub = if p.maker == p.name { used } else { format!("{}, {used}", p.maker) };
                    let to = |s: Seat| -> Change {
                        let id = p.id.clone();
                        Rc::new(move |c: &mut Config| {
                            c.ai.accounts.insert(id.clone(), s);
                        })
                    };
                    l.pick(&p.name, &sub, &[(tr("On the bar"), Seat::Bar), (tr("In the panel"), Seat::Panel), (tr("Hidden"), Seat::Hidden)].map(|(n, s)| (n, seat == s, to(s))));
                }
            }
            l.section(tr("On the bar"));
            l.pick(
                tr("How much to show"),
                tr("A click always shows everything"),
                picks!(cfg.ai.detail, ai.detail; tr("Only rings") => Detail::Rings, tr("Numbers") => Detail::Numbers, tr("Names too") => Detail::Names),
            );
            l.pick(tr("Numbers and rings show"), "", picks!(cfg.ai.count, ai.count; tr("What is left") => Count::Left, tr("What is used") => Count::Used));
            l.pick(tr("Which limit"), "", picks!(cfg.ai.number, ai.number; tr("The most used") => Number::Fullest, tr("Session") => Number::Session, tr("Week") => Number::Week));
            let on = cfg.bar.order.contains(&Island::Ai);
            l.switch(tr("Show this island"), "", on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != Island::Ai) } else { c.bar.order.push(Island::Ai) })));
            l.section(tr("Notifications"));
            l.toggle(tr("Tell me about my limits"), tr("When one is nearly used up, and when it is back"), cfg.ai.warn, |c| c.ai.warn ^= true);
        }
        Page::Feeds => {
            l.section(tr("Weather"));
            match &cfg.weather.town {
                Some(t) => l.button(&t.name, &t.region, tr("Remove"), Act::Set(Rc::new(|c| c.weather.town = None))),
                None => {
                    l.field(tr("Town"), tr("Weather comes from Open-Meteo once you choose one"), Field::Town, tr("Search for a town"));
                    for t in st.towns.iter().take(6) {
                        l.button(&t.name, &t.region, tr("Choose"), Act::Town(t.clone()));
                    }
                }
            }
            l.pick(tr("Units"), "", picks!(cfg.weather.units, weather.units; "°C" => Units::Celsius, "°F" => Units::Fahrenheit));
            l.section(tr("Calendars"));
            for (i, u) in cfg.feeds.calendars.iter().enumerate() {
                l.button(
                    &short_url(u),
                    tr("Refreshes every half hour"),
                    tr("Remove"),
                    Act::Set(Rc::new(move |c| {
                        if i < c.feeds.calendars.len() {
                            c.feeds.calendars.remove(i);
                        }
                    })),
                );
            }
            l.field(tr("Add a calendar"), tr("Private .ics address from Google, Outlook or Apple"), Field::Calendar, "https://…");
            l.section(tr("Accounts"));
            l.field("GitHub", tr("Shows public contributions of this user"), Field::Github, tr("User name"));
            l.section(tr("Currency"));
            l.pick(tr("From currency"), "", picks!(cfg.feeds.currency_from, feeds.currency_from; "USD" => "usd".to_string(), "EUR" => "eur".to_string(), "GBP" => "gbp".to_string(), "INR" => "inr".to_string(), "JPY" => "jpy".to_string(), "BTC" => "btc".to_string()));
            l.pick(tr("To currency"), "", picks!(cfg.feeds.currency_to, feeds.currency_to; "INR" => "inr".to_string(), "USD" => "usd".to_string(), "EUR" => "eur".to_string(), "GBP" => "gbp".to_string(), "JPY" => "jpy".to_string(), "AUD" => "aud".to_string(), "CAD" => "cad".to_string(), "BTC" => "btc".to_string()));
        }
        Page::Privacy => {
            l.section(tr("What stays here"));
            l.note(tr("There is no account and no tracking. Notes, codes, clipboard and screen time live in one folder on this PC and are never sent anywhere."));
            l.toggle(tr("Remember what I copy"), tr("Passwords from password managers are always skipped"), cfg.feeds.clipboard, |c| c.feeds.clipboard ^= true);
            l.section(tr("What goes online"));
            l.note(tr("GitHub is asked for new versions, unless you switch that off. The rest only if you switch it on: weather (Open-Meteo), calendars at the addresses you add, public contributions from GitHub. Web searches open in your browser."));
            l.button(tr("Your data"), "", tr("Open folder"), Act::Url(zuno_platform::util::data_dir().to_string_lossy().into_owned()));
        }
        Page::About => {
            l.section(zuno_core::APP);
            let repo = format!("https://github.com/{}", zuno_core::release::REPO);
            let ver = Version::own().to_string();
            let sys = format!("Windows ({})", std::env::consts::ARCH);
            let bug_url = format!("{repo}/issues/new?template=bug_report.yml&version={}&system={}", url_encode(&ver), url_encode(&sys));
            l.button(tr("Star it on GitHub"), tr("If Zuno is useful to you, it helps others find it."), tr("Open"), Act::Url(repo.clone()));
            if let Some(url) = zuno_core::COFFEE {
                l.button(tr("Buy me a coffee"), tr("If Zuno is useful to you"), tr("Open"), Act::Url(url.into()));
            }
            l.button(
                tr("Report a bug"),
                tr("The version and system details are added to the form; you see and can change them before sending."),
                tr("Open"),
                Act::Url(bug_url),
            );
            l.button(tr("Suggest something"), "", tr("Open"), Act::Url(format!("{repo}/issues/new?template=feature_request.yml")));
            l.button(tr("Release notes"), "", tr("Open"), Act::Url(format!("{repo}/releases")));
            let u = &st.update;
            let title = format!("{} {}", tr("Version"), Version::own());
            let last = || u.looked.map_or(String::new(), |t| format!("{} {}", tr("looked at"), st.clock(minutes(t))));
            match (&u.stage, u.newer()) {
                (Stage::Fetching(_) | Stage::Ready, _) => drop(l.row(&title, tr("Fetching the new version"), 0.0)),
                (_, Some(r)) => l.button(&title, &tr("Zuno {} is here").replace("{}", &r.version.to_string()), tr("See what is new"), Act::Open(What::Update)),
                (Stage::Looking, _) => drop(l.row(&title, tr("Looking for a new version…"), 0.0)),
                (Stage::Failed(e), _) => l.button(&title, e, tr("Look again"), Act::LookForUpdate),
                (Stage::Rest, None) if u.looked.is_some() => l.button(&title, &format!("{} · {}", tr("This is the newest version"), last()), tr("Look again"), Act::LookForUpdate),
                (Stage::Rest, None) => l.button(&title, "", tr("Look for a new one"), Act::LookForUpdate),
            }
            l.toggle(tr("Look for new versions"), tr("Asks GitHub a few times a day; nothing is installed by itself"), cfg.general.updates, |c| c.general.updates ^= true);
            l.note(tr("Free software under the GPL 3.0 licence. An independent project, not connected with Microsoft."));
            l.button(tr("Quit"), tr("The Windows taskbar comes back at once"), tr("Quit"), Act::Quit);
        }
    }
}

/// Limits from anywhere, in the format of `usage::own`.
const EXAMPLE: &str = r#"{"name": "Budget", "windows": [{"label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200}]}"#;

fn accent(l: &mut List) {
    let st = l.ui.st;
    let cur = st.cfg.look.accent.clone();
    let Some(q) = l.row(tr("Accent"), tr("Automatic follows the wallpaper"), 321.0) else { return };
    let c = l.ui.c;
    let choices = ["", "windows", "#7aa2f7", "#a78bfa", "#f472b6", "#fb7185", "#fb923c", "#facc15", "#4ade80", "#2dd4bf"];
    let mut x = q.right();
    for hex in choices.iter().rev() {
        let r = rect(x - 28.0, q.cy() - 13.0, 26.0, 26.0);
        x -= 31.0;
        let letter = match *hex {
            "" => "A",
            "windows" => "W",
            _ => "",
        };
        let own = st.look.accent.filter(|_| *hex == "windows").map(|c| zuno_core::color::readable(zuno_core::color::rgb(c)));
        let col = own.or(zuno_core::color::Color::parse(hex)).unwrap_or(st.accent);
        l.ui.p.circle(r.cx(), r.cy(), 10.0, col);
        if !letter.is_empty() {
            l.ui.center(letter, r, 11.0, 600, zuno_core::color::rgb(0x101014));
        }
        if *hex == cur {
            l.ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
        }
        let v = hex.to_string();
        let name = match *hex {
            "" => tr("Automatic"),
            "windows" => tr("As in Windows"),
            _ => hex,
        };
        l.ui.spot(r, name, 13.0, Act::Set(Rc::new(move |c| c.look.accent = v.clone()))).role = Role::Radio(*hex == cur);
    }
}

fn short_url(u: &str) -> String {
    let host = u.split("//").nth(1).unwrap_or(u).split('/').next().unwrap_or(u);
    format!("{host}/…")
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}
