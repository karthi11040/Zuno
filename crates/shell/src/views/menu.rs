//! Right-click menus.
use crate::search;
use crate::state::*;
use crate::ui::*;
use zuno_compose::painter::Shared;
use zuno_core::i18n::tr;
use zuno_core::rect;
use zuno_core::removal::{self, Remove};
use zuno_core::stash::StashKind;

struct Item {
    glyph: char,
    label: String,
    act: Act,
    bad: bool,
}
const ROW: f32 = 34.0;
const GAP: f32 = 9.0;
/// Marks a line that only says something.
const QUESTION: char = ' ';

/// Names what the uninstaller belongs to, which may be more than the app that was clicked.
pub fn question(st: &State, id: &str) -> String {
    let name = match st.app(id).map(|a| &a.remove) {
        Some(Remove::Entry(e)) => removal::title(&st.app_name(id), e),
        _ => st.app_name(id),
    };
    tr("Uninstall {}?").replace("{}", &name)
}
fn items(st: &State, monitor: isize, m: &Menu) -> Vec<Option<Item>> {
    let i = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: false });
    let bad = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: true });
    match m {
        Menu::App(id) => {
            let t = st.tasks.iter().find(|t| t.id == *id);
            let windows = st.windows_on(id, monitor).len();
            let open = windows > 0;
            let game = id.starts_with("steam:");
            let mut v = vec![];
            if open && !game {
                v.push(i(g::ADD, tr("New window"), Act::NewWindow(id.clone())));
            } else if !open {
                v.push(i(g::WINDOW, tr("Open"), Act::Launch(id.clone())));
            }
            if !game {
                v.push(i(g::SHIELD, tr("Run as administrator"), Act::Admin(id.clone())));
            }
            v.extend(search::place(st, id).map(|(glyph, label, act)| i(glyph, label, act)));
            if windows > 1 {
                // The way to them without a mouse to hover with.
                v.push(i(g::APPS, tr("All windows"), Act::Windows(id.clone())));
            }
            v.push(None);
            v.push(if t.is_some_and(|t| t.pinned) { i(g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.clone())) } else { i(g::PIN, tr("Pin to the bar"), Act::Pin(id.clone())) });
            v.push(if st.cfg.bar.icons.contains_key(id) { i(g::RESTART, tr("Original icon"), Act::ResetIcon(id.clone())) } else { i(g::PICTURE, tr("Change icon…"), Act::ChooseIcon(id.clone())) });
            v.push(i(g::HIDE, tr("Hide from the bar"), Act::HideApp(id.clone())));
            if open {
                v.push(None);
                v.push(i(g::CLOSE, if windows > 1 { tr("Close all windows") } else { tr("Close") }, Act::CloseApp(id.clone())));
                // Explorer is also the desktop.
                if !id.eq_ignore_ascii_case(zuno_core::tasks::EXPLORER) {
                    v.push(bad(g::STOP, tr("End task"), Act::EndTask(id.clone())));
                }
            }
            v
        }
        Menu::StartApp(id) => {
            let [run, pins, gone] = search::with_app(st, id);
            let mut v = vec![i(g::WINDOW, tr("Open"), Act::Launch(id.clone()))];
            v.extend(run.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            v.push(None);
            v.extend(pins.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            if !gone.is_empty() {
                v.push(None);
                v.extend(gone.into_iter().map(|(glyph, label, act)| bad(glyph, label, act)));
            }
            v
        }
        Menu::Uninstall(id) => {
            // The question comes first, right under the pointer, so a second click hits nothing.
            let first = Item { glyph: QUESTION, label: question(st, id), act: Act::None, bad: false };
            vec![Some(first), None, bad(g::DELETE, tr("Uninstall"), Act::Uninstall(id.clone())), i(g::CLOSE, tr("Cancel"), Act::None)]
        }
        Menu::File(path) => {
            vec![i(g::WINDOW, tr("Open"), Act::Url(path.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(path.clone())), i(g::COPY, tr("Copy the path"), Act::Copy(path.clone()))]
        }
        Menu::Zone(id, Some(path)) => vec![
            i(g::WINDOW, tr("Open"), Act::Url(path.clone())),
            i(g::FOLDER, tr("Show in folder"), Act::Reveal(path.clone())),
            None,
            i(g::CLOSE, tr("Take out of the group"), Act::ZoneTake(*id, path.clone())),
        ],
        Menu::Zone(id, None) if st.zones.iter().any(|z| z.id == *id && z.kind != zuno_core::zones::Kind::Group) => {
            use zuno_core::zones::Kind as Tile;
            let Some(z) = st.zones.iter().find(|z| z.id == *id) else { return vec![] };
            let mut v = vec![];
            if z.kind == Tile::Photo {
                let pics = super::zone::pictures(z);
                v.push(i(g::ADD, tr("Add a picture"), Act::ChooseIcon(format!("zone:{id}"))));
                if !pics.is_empty() {
                    let cur = pics[z.picture(pics.len(), st.now)].clone();
                    if pics.len() > 1 {
                        v.push(i(g::RIGHT, tr("Next picture"), Act::PhotoNext(*id)));
                        let how = if z.rotate { tr("Keep this picture") } else { tr("Change every 5 minutes") };
                        v.push(i(g::PICTURE, how, Act::PhotoRotate(*id)));
                    }
                    v.push(bad(g::DELETE, tr("Delete photo"), Act::PhotoRemove(*id, cur)));
                }
            }
            if matches!(z.kind, Tile::Clock | Tile::Calendar | Tile::System | Tile::Photo) {
                let style = super::zone::style_label(z);
                v.push(i(g::BRUSH, &format!("{}: {style}", tr("Theme")), Act::ZoneStyle(*id, None)));
            }
            if !v.is_empty() {
                v.push(None);
            }
            let pct = (z.opacity * 100.0).round() as i32;
            v.push(i(g::SETTINGS, &format!("{} ({pct}%)", tr("Customize & opacity")), Act::ZoneRename(*id)));
            v.push(i(g::APPS, tr("Add a widget"), Act::Open(What::Settings(Page::Groups))));
            v.push(None);
            v.push(bad(g::DELETE, tr("Remove"), Act::ZoneRemove(*id)));
            v
        }
        Menu::Zone(id, None) => {
            let key = format!("zone:{id}");
            let own = st.zones.iter().any(|z| z.id == *id && z.icon.is_some());
            let icon = if own { i(g::RESTART, tr("Original icon"), Act::ResetIcon(key)) } else { i(g::PICTURE, tr("Change icon…"), Act::ChooseIcon(key)) };
            vec![
                i(g::ADD, tr("New group"), Act::ZoneNew),
                i(g::APPS, tr("Add a widget"), Act::Open(What::Settings(Page::Groups))),
                icon,
                i(g::EDIT, tr("Rename"), Act::ZoneRename(*id)),
                i(g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Groups))),
                None,
                bad(g::DELETE, tr("Remove the group"), Act::ZoneRemove(*id)),
            ]
        }
        Menu::Bar => {
            let mut v = vec![];
            if st.update.newer().is_some() {
                v = vec![i(g::DOWNLOAD, tr("Update Zuno"), Act::Open(What::Update)), None];
            }
            v.extend([
                i(g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General))),
                i(g::APPS, tr("What is on the bar"), Act::Open(What::Settings(Page::Bar))),
                None,
                i(g::SPEED, tr("Task Manager"), Act::Url("taskmgr.exe".into())),
                i(g::RESTART, tr("Restart Explorer"), Act::RestartExplorer),
                None,
                i(g::CLOSE, tr("Quit"), Act::Quit),
            ]);
            v
        }
        Menu::System => {
            let mut v = vec![
                i(g::SEARCH, tr("Start and search"), Act::Toggle(What::Start)),
                i(g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General))),
                i(g::SPEED, tr("Task Manager"), Act::Url("taskmgr.exe".into())),
            ];
            if st.update.newer().is_some() {
                v.push(i(g::DOWNLOAD, tr("Update Zuno"), Act::Open(What::Update)));
            }
            v.extend([
                None,
                i(g::MOON, tr("Sleep"), Act::Session(Session::Sleep)),
                i(g::RESTART, tr("Restart"), Act::Session(Session::Restart)),
                i(g::POWER, tr("Shut down"), Act::Session(Session::ShutDown)),
                None,
                i(g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
                i(g::SIGN_OUT, tr("Sign out"), Act::Session(Session::SignOut)),
            ]);
            v
        }
        Menu::Top(tab) => {
            let (front_id, _) = st.front_app();
            let active_win = (st.active != 0 && st.owner.contains_key(&st.active)).then_some(st.active);
            match tab {
                TopMenu::File => {
                    let mut v = vec![];
                    if let Some(id) = front_id.filter(|id| !id.starts_with("steam:")) {
                        v.push(i(g::ADD, tr("New window"), Act::NewWindow(id)));
                    } else {
                        v.push(i(g::FOLDER, "Explorer", Act::Url("explorer.exe".into())));
                    }
                    v.push(i(g::SEARCH, tr("Start and search"), Act::Toggle(What::Start)));
                    v.push(i(g::EDIT, tr("New note"), Act::Open(What::Notepad)));
                    v.push(None);
                    if let Some(h) = active_win {
                        v.push(i(g::CLOSE, tr("Close"), Act::CloseWindow(h)));
                    }
                    v.push(i(g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General))));
                    v
                }
                TopMenu::Edit => vec![
                    i(g::PASTE, tr("Clipboard"), Act::Toggle(What::Clips)),
                    i(g::EDIT, tr("Notes"), Act::Toggle(What::Widget(zuno_core::config::Island::Notes))),
                    i(g::PICKER, tr("Colour picker"), Act::ColorPicker),
                ],
                TopMenu::View => vec![
                    i(g::BRUSH, tr("Appearance"), Act::Open(What::Settings(Page::Look))),
                    i(g::APPS, tr("Bar"), Act::Open(What::Settings(Page::Bar))),
                    None,
                    i(g::FOLDER, tr("Desktop groups"), Act::Set(std::rc::Rc::new(|c| c.general.desktop_groups ^= true))),
                    i(g::WINDOW, tr("Floating panels"), Act::Set(std::rc::Rc::new(|c| c.bar.floating_panels ^= true))),
                ],
                TopMenu::Go => vec![
                    i(g::HOME, tr("Home"), Act::Toggle(What::Home)),
                    i(g::SEARCH, tr("Start and search"), Act::Toggle(What::Start)),
                    i(g::INFO, tr("Quick settings"), Act::Toggle(What::Quick(Quick::Main))),
                    None,
                    i(g::SUN, tr("Weather"), Act::Toggle(What::Weather)),
                    i(g::BOLT, tr("AI limits"), Act::Toggle(What::Widget(zuno_core::config::Island::Ai))),
                    i(g::CLOCK, tr("Screen time"), Act::Toggle(What::Widget(zuno_core::config::Island::ScreenTime))),
                ],
                TopMenu::Window => {
                    let mut v = vec![i(g::APPS, tr("Switch windows"), Act::Open(What::Switcher))];
                    if let Some(id) = front_id {
                        if !st.windows_on(&id, monitor).is_empty() {
                            v.push(i(g::WINDOW, tr("All windows"), Act::Windows(id)));
                        }
                    }
                    if let Some(h) = active_win {
                        v.push(None);
                        v.push(i(g::DOWN, tr("Minimize"), Act::Minimize(h)));
                        v.push(i(g::CLOSE, tr("Close"), Act::CloseWindow(h)));
                    }
                    v
                }
                TopMenu::Help => {
                    let update = if st.update.newer().is_some() { i(g::DOWNLOAD, tr("Update Zuno"), Act::Open(What::Update)) } else { i(g::DOWNLOAD, tr("Look for a new one"), Act::LookForUpdate) };
                    vec![i(g::KEYBOARD, tr("Shortcuts"), Act::Open(What::Settings(Page::Keys))), i(g::INFO, tr("About"), Act::Open(What::Settings(Page::About))), None, update]
                }
            }
        }
        Menu::Power => vec![
            i(g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
            i(g::MOON, tr("Sleep"), Act::Session(Session::Sleep)),
            i(g::SIGN_OUT, tr("Sign out"), Act::Session(Session::SignOut)),
            None,
            i(g::RESTART, tr("Restart"), Act::Session(Session::Restart)),
            i(g::POWER, tr("Shut down"), Act::Session(Session::ShutDown)),
        ],
        Menu::Tray(pid, key) => {
            let (glyph, label) = if st.cfg.bar.tray_pins.contains(key) { (g::UNPIN, tr("Unpin from the bar")) } else { (g::PIN, tr("Pin to the bar")) };
            let mut rows = vec![i(glyph, label, super::quick::toggle_pin(key.clone()))];
            if let Some(pid) = pid {
                rows.push(bad(g::STOP, tr("End task"), Act::EndProcess(*pid)));
            }
            rows
        }
        Menu::Stash(id) => {
            let Some(x) = st.stash.items.iter().find(|i| i.id == *id) else { return vec![] };
            let mut v = vec![
                i(g::PASTE, tr("Paste"), Act::Paste(*id)),
                i(g::COPY, tr("Copy"), Act::StashCopy(*id)),
                i(if x.pinned { g::UNPIN } else { g::PIN }, if x.pinned { tr("Unpin") } else { tr("Keep") }, Act::StashPin(*id)),
                None,
            ];
            match &x.kind {
                StashKind::Files(f) => {
                    if let Some(f) = f.first() {
                        v.push(i(g::WINDOW, tr("Open"), Act::Url(f.clone())));
                        v.push(i(g::FOLDER, tr("Show in folder"), Act::Reveal(f.clone())));
                    }
                }
                StashKind::Text(_) if x.link().is_some() => v.extend(x.link().map(|l| i(g::GLOBE, tr("Open link"), Act::Url(l.into())))),
                StashKind::Image(p) => {
                    v.extend([i(g::WINDOW, tr("Open"), Act::Url(p.clone())), i(g::EDIT, tr("Draw on it"), Act::Edit(p.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(p.clone()))])
                }
                _ => {}
            }
            if v.last().is_some_and(|l| l.is_some()) {
                v.push(None);
            }
            v.push(bad(g::DELETE, tr("Delete"), Act::StashDelete(*id)));
            v
        }
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, m: &Menu) -> (f32, f32) {
    let v = items(st, ctx.monitor, m);
    let w = v.iter().flatten().map(|i| sh.measure(&i.label, 13.0, if i.glyph == QUESTION { 600 } else { 400 }, None).0 - if i.glyph == QUESTION { 28.0 } else { 0.0 });
    let w = w.fold(120.0, f32::max).min(320.0);
    (w.ceil() + 68.0, v.iter().map(|i| if i.is_some() { ROW } else { GAP }).sum::<f32>() + 14.0)
}

pub fn draw(ui: &mut Ui, m: &Menu) {
    let c = ui.c;
    let mut a = ui.p.area().inset(7.0, 7.0);
    for i in items(ui.st, ui.ctx.monitor, m) {
        let Some(i) = i else {
            let r = a.cut_top(GAP);
            ui.p.fill(rect(r.x + 8.0, r.cy() - 0.5, r.w - 16.0, 1.0), 0.0, c.line);
            continue;
        };
        let r = a.cut_top(ROW);
        if i.glyph == QUESTION {
            ui.text(&i.label, r.inset(11.0, 0.0), 13.0, 600, c.text);
            continue;
        }
        ui.spot(r, &i.label, 11.0, i.act);
        let mut q = r.inset(11.0, 0.0);
        let col = if i.bad { c.bad } else { c.text };
        ui.p.icon(i.glyph, q.cut_left(16.0), 14.0, if i.bad { c.bad } else { c.dim });
        q.cut_left(12.0);
        ui.text(&i.label, q, 13.0, 400, col);
    }
}
