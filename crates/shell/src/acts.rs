//! Doing what was asked for.
use crate::app::{App, Tick};
use crate::jobs;
use crate::overlay::{grows_from, panel_owner, Slot};
use crate::state::*;
use crate::surface::{Poke, STEP};
use crate::views::topic;
use std::time::{Duration, Instant};
use zuno_core::edit::TextBox;
use zuno_core::i18n::tr;
use zuno_core::stash::StashKind;
use zuno_core::store::{OwnEvent, Todo};
use zuno_core::{quickadd, Rect};
use zuno_platform::{apps, audio, clipboard, media, net, notify, power, taskbar, tray, util, wallpaper, wins};

/// Where an action was started.
#[derive(Clone, Copy)]
pub struct At {
    pub monitor: isize,
    pub slot: Slot,
    pub from: Rect,
    pub x: f32,
    pub y: f32,
}

impl App {
    pub fn act(&mut self, a: Act, at: At) {
        // A menu is gone once something was chosen from it.
        if at.slot == Slot::Menu {
            self.close_menu();
        }
        match a {
            Act::None | Act::Slide(_) | Act::ZoneSize => {}
            Act::ZoneRoll(id) => self.zone(id, |z| z.rolled_up ^= true),
            Act::ZoneTab(id, i) => self.zone(id, |z| z.active_tab = i),
            Act::ZoneTake(id, path) => self.zone(id, |z| {
                if z.kind == zuno_core::zones::Kind::Photo {
                    z.remove_picture(&path);
                } else {
                    z.take(&path);
                }
            }),
            Act::ZoneRemove(id) => self.remove_zone(id),
            Act::MoveSheet => {}
            Act::Ports => {
                self.st.ports = match self.st.ports {
                    Some(_) => None,
                    None => Some((zuno_platform::ports::listening(), None)),
                };
                self.dirty |= topic::VIEW;
            }
            Act::EndPort(pid) => {
                let armed = self.st.ports.as_ref().is_some_and(|p| p.1 == Some(pid));
                if armed {
                    if !wins::end_task(pid) {
                        self.say(tr("Windows did not allow it"), "");
                    }
                    self.st.ports = Some((zuno_platform::ports::listening(), None));
                } else if let Some(p) = &mut self.st.ports {
                    p.1 = Some(pid);
                }
                self.dirty |= topic::VIEW;
            }
            Act::ZoneGlass(id, v) => self.zone(id, |z| z.opacity = v.clamp(0.05, 1.0)),
            Act::ZoneHold => {}
            Act::ZoneStyle(id, s) => self.zone(id, |z| z.style = s.unwrap_or_else(|| z.style.wrapping_add(1))),
            Act::PhotoRemove(id, path) => {
                let mut removed = false;
                self.zone(id, |z| removed = z.remove_picture(&path));
                if removed {
                    let mut icons = self.st.icons.borrow_mut();
                    icons.remove(&format!("{}{path}", crate::icons::BIG));
                    icons.remove(&path);
                }
            }
            Act::CalMonth(by) => {
                self.st.cal_off = if by == 0 { 0 } else { self.st.cal_off + by };
                self.dirty |= topic::ZONES;
            }
            Act::PhotoNext(id) => self.zone(id, |z| z.active_tab = z.active_tab.wrapping_add(1)),
            // What is up stays up.
            Act::PhotoRotate(id) => {
                let now = self.st.now;
                self.zone(id, |z| {
                    let n = z.items.len() + z.icon.is_some() as usize;
                    let up = z.picture(n, now);
                    z.rotate = !z.rotate;
                    z.active_tab = 0;
                    z.active_tab = (up + n.max(1) - z.picture(n, now)) % n.max(1);
                });
            }
            Act::TodoNew => {
                self.open(What::TodoAdd, Some(at.monitor), Some(zuno_core::rect(at.x, at.y, 0.0, 0.0)));
                self.set_field(Some(Field::Todo));
            }
            Act::WidgetNew(kind) => {
                zuno_core::zones::add_widget(&mut self.st.zones, kind, kind_name(kind));
                self.zones_changed();
                self.build_desks();
            }
            Act::ZoneNew => {
                self.add_zone(tr("New group"));
                if let Some(id) = self.st.zones.last().map(|z| z.id) {
                    self.act(Act::ZoneRename(id), at);
                }
            }
            Act::ZoneRename(id) => {
                self.open(What::Rename(id), Some(at.monitor), Some(zuno_core::rect(at.x, at.y, 0.0, 0.0)));
                if let Some(z) = self.st.zones.iter().find(|z| z.id == id && z.kind == zuno_core::zones::Kind::Group) {
                    let mut name = zuno_core::edit::TextBox::new(&z.name);
                    // Selected, so that typing replaces it.
                    name.anchor = 0;
                    self.st.drafts.insert(Field::Rename(id), name);
                    self.set_field(Some(Field::Rename(id)));
                }
            }
            Act::Languages => {
                self.st.lang_open ^= true;
                self.dirty |= topic::VIEW;
            }
            Act::Streak => {
                self.st.streak_open ^= true;
                self.dirty |= topic::GITHUB | topic::VIEW;
            }
            Act::Open(What::Menu(m)) => {
                // A menu of the bar has nothing to do with the panel that is open next to it.
                if matches!(at.slot, Slot::Bar(i) if self.panel().is_some_and(|p| grows_from(&self.st, p) != Some(i))) {
                    self.close(false);
                }
                let (x, y) =
                    if matches!(m, Menu::System | Menu::Top(_)) || (at.slot == Slot::MenuBar && matches!(m, Menu::App(_))) { (at.from.x, crate::layout::MENU_BAR + 4.0) } else { (at.x, at.y) };
                self.open_menu(What::Menu(m), at.monitor, x, y)
            }
            // It must not take the keyboard from whatever the screenshot is for.
            Act::Open(What::Shot) => self.open_soft(What::Shot, at.monitor, at.from),
            Act::Open(w) => {
                let from = matches!(w, What::Windows(_)).then_some(at.from);
                self.open(w, Some(at.monitor), from)
            }
            Act::Toggle(w) => {
                if self.is_open(&w, at.monitor) && !self.soft {
                    self.close(true)
                } else {
                    let from = (crate::overlay::grows_from(&self.st, &w).is_none() && panel_owner(&w).is_some() || matches!(w, What::Widget(zuno_core::config::Island::Apps))).then_some(at.from);
                    self.open(w, Some(at.monitor), from)
                }
            }
            Act::Close => self.close(true),

            Act::App(id) => self.app(&id, at.monitor),
            Act::Windows(id) => self.open(What::Windows(id), Some(at.monitor), Some(at.from)),
            Act::Launch(id) => self.launch(id, false),
            Act::Admin(id) => self.launch(id, true),
            Act::NewWindow(id) => self.launch(id, false),
            Act::Pin(id) => {
                let mut v = self.st.pins().to_vec();
                if !v.contains(&id) {
                    v.push(id);
                }
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::Unpin(id) => {
                let mut v = self.st.pins().to_vec();
                v.retain(|p| *p != id);
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::StartPin(id, on) => {
                let mut v = crate::views::start::pinned(&self.st);
                v.retain(|p| *p != id);
                if on {
                    v.push(id);
                }
                self.set(|c| c.bar.start_pins = Some(v));
            }
            Act::AskUninstall(id) => {
                self.st.confirm_uninstall = Some(id);
                self.dirty |= topic::SEARCH;
            }
            Act::CancelUninstall => {
                self.st.confirm_uninstall = None;
                self.dirty |= topic::SEARCH;
            }
            Act::Uninstall(id) => {
                self.st.confirm_uninstall = None;
                self.expect();
                self.close(false);
                if let Some(a) = self.st.app(&id).cloned() {
                    self.say(&tr("Uninstalling {}").replace("{}", &a.name), "");
                    jobs::uninstall(&self.link, a);
                }
            }
            Act::HideApp(id) => self.set(|c| c.bar.hidden_apps.push(id)),
            Act::ChooseIcon(id) => {
                // A group's picture is chosen from the settings too, which stay.
                if !id.starts_with("zone:") {
                    self.close(false);
                }
                jobs::choose_icon(&self.link, id);
            }
            Act::ResetIcon(id) => match id.strip_prefix("zone:").and_then(|n| n.parse().ok()) {
                Some(n) => self.zone(n, |z| z.icon = None),
                None => self.set(|c| {
                    c.bar.icons.remove(&id);
                }),
            },
            Act::CloseApp(id) => {
                for h in self.windows_of(&id, at.monitor) {
                    wins::close(h);
                }
            }
            Act::EndTask(id) => {
                let mut pids: Vec<u32> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd) == Some(&id)).map(|w| w.pid).collect();
                pids.sort_unstable();
                pids.dedup();
                let failed = pids.into_iter().filter(|p| !wins::end_task(*p)).count();
                if failed > 0 {
                    self.say(tr("Windows did not allow it"), &self.st.app_name(&id));
                }
            }
            Act::EndProcess(pid) => {
                if !wins::end_task(pid) {
                    self.say(tr("Windows did not allow it"), "");
                }
            }
            Act::Window(h) => {
                self.close(false);
                // Switching via Alt+Tab should never play the Genie effect.
                crate::genie::suppress(h);
                self.last_genie = Some((h, Instant::now()));
                wins::activate(h);
            }
            Act::Minimize(h) => {
                self.close(false);
                self.genie_minimize(h);
            }
            Act::CloseWindow(h) => {
                // Closing does not generate Windows' minimize notification,
                // so capture the live window explicitly before the GPU Genie
                // animation starts.
                if let Some(scale) = self
                    .st
                    .wins
                    .iter()
                    .find(|w| w.hwnd == h)
                    .and_then(|w| self.screens.iter().find(|s| s.m.id == w.monitor))
                    .map(|s| s.scale)
                {
                    crate::genie::snapshot_if_visible(h, scale);
                }
                let animated = self.play_genie(h, false);
                if animated {
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_millis(280));
                        wins::close(h);
                    });
                } else {
                    wins::close(h);
                }
                self.switch_all.retain(|&x| x != h);
                if self.st.switch.contains(&h) {
                    self.st.switch.retain(|&x| x != h);
                    self.st.selected = self.st.selected.min(self.st.switch.len().saturating_sub(1));
                    self.dirty |= topic::VIEW | topic::APPS;
                    if self.st.switch.is_empty() && self.panel() == Some(&What::Switcher) {
                        self.close(true);
                    }
                }
                self.after(Tick::Windows, 120);
            }

            Act::Media(c) => {
                if c == media::Cmd::Toggle {
                    // Do not wait for the player to answer.
                    if let Some(t) = &mut self.st.track {
                        (t.position, t.at, t.playing) = (t.now(), Instant::now(), !t.playing);
                        self.dirty |= topic::MEDIA;
                    }
                }
                let _ = self.to.media.send(c);
            }
            Act::Timer(s) => self.timer(s, false),
            Act::Focus => self.timer(self.st.cfg.home.focus_minutes * 60, true),
            Act::TimerPause => {
                if let Some(t) = &mut self.st.timer {
                    match t.paused.take() {
                        Some(left) => t.ends = Instant::now() + left,
                        None => t.paused = Some(t.left()),
                    }
                }
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }
            Act::TimerStop => {
                self.st.timer = None;
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }

            Act::Tab(t) => {
                self.set_field(None);
                self.st.tab = t;
                self.dirty |= topic::VIEW;
            }
            Act::Paste(id) => self.paste(id),
            Act::StashCopy(id) => self.copy_item(id),
            Act::Sort(s) => self.sort_clips(s),
            Act::Edit(p) => self.draw_on(p),
            Act::StashPin(id) => {
                if let Some(i) = self.st.stash.items.iter_mut().find(|i| i.id == id) {
                    i.pinned ^= true;
                }
                self.forget_pictures(vec![]);
            }
            Act::StashDelete(id) => {
                let gone = self.st.stash.remove(id);
                self.forget_pictures(gone);
            }
            Act::StashToNote(id) => {
                if let Some(zuno_core::stash::StashKind::Text(t)) = self.st.stash.get(id).map(|i| i.kind.clone()) {
                    self.st.drafts.insert(Field::Note, TextBox::new(&t));
                    self.open(What::Notepad, None, None);
                    self.set_field(Some(Field::Note));
                    self.dirty |= topic::VIEW;
                }
            }
            Act::StashEditInline(id) => {
                if let Some(zuno_core::stash::StashKind::Text(t)) = self.st.stash.get(id).map(|i| i.kind.clone()) {
                    self.st.drafts.insert(Field::ClipEdit, TextBox::new(&t));
                    self.set_field(Some(Field::ClipEdit));
                    self.dirty |= topic::VIEW;
                }
            }
            Act::StashSaveNew => {
                let text = self.st.draft(Field::ClipEdit).to_string();
                if !text.trim().is_empty() {
                    let _ = zuno_platform::clipboard::write(self.link_host(), &zuno_platform::clipboard::Clip::Text(text.clone()));
                    let gone = self.st.stash.push(zuno_core::stash::StashKind::Text(text), zuno_platform::util::now(), None);
                    self.forget_pictures(gone);
                    self.st.selected = 0;
                    self.set_field(None);
                    self.dirty |= topic::VIEW;
                }
            }
            Act::StashClear => {
                let gone = self.st.stash.clear();
                self.forget_pictures(gone);
            }
            Act::TodoDone(i) => {
                if let Some(t) = self.st.todos.get_mut(i) {
                    t.done ^= true;
                    self.st.ticked = t.done.then(|| (i, std::time::Instant::now()));
                }
                if self.st.ticked.is_some() && !self.motion.reduced {
                    self.after(Tick::Check, 16);
                } else {
                    self.st.ticked = None;
                }
                self.todos_changed();
            }
            Act::TodoDelete(i) => {
                if i < self.st.todos.len() {
                    self.st.todos.remove(i);
                }
                self.todos_changed();
            }
            Act::NoteOpen(id) => {
                let note = self.st.notes.iter().find(|n| n.id == id).or(self.st.toast.as_ref().map(|t| &t.note)).cloned();
                self.dismiss(id);
                match note {
                    Some(notify::Note { link: Some(l), .. }) => self.act(Act::Url(l), at),
                    Some(n) if !n.aumid.is_empty() => self.show(&self.st.sender(&n)),
                    _ => {}
                }
            }
            Act::NoteDismiss(id) => self.dismiss(id),
            Act::NoteReplyToggle(id) => {
                let mut opened = false;
                if let Some(t) = self.st.toast.as_mut().filter(|t| t.note.id == id) {
                    t.reply_open = !t.reply_open;
                    opened = t.reply_open;
                    t.until = Instant::now() + Duration::from_secs(if opened { 60 } else { self.st.cfg.alerts.seconds as u64 });
                }
                if opened {
                    self.set_field(Some(Field::NoteReply));
                    if let Some(h) = self.screens.first().map(|s| s.input) {
                        crate::win::focus(h);
                    }
                } else if self.st.field == Some(Field::NoteReply) {
                    self.set_field(None);
                }
                self.dirty |= topic::NOTES | topic::EDIT;
            }
            Act::NoteReplySend(id, text) => {
                let msg = text.unwrap_or_else(|| self.st.draft(Field::NoteReply).trim().to_string());
                if msg.is_empty() {
                    return;
                }
                let note = self.st.notes.iter().find(|n| n.id == id).or(self.st.toast.as_ref().map(|t| &t.note)).cloned();
                self.st.drafts.remove(&Field::NoteReply);
                if self.st.field == Some(Field::NoteReply) {
                    self.set_field(None);
                }
                self.dismiss(id);
                if let Some(n) = note {
                    let _ = zuno_platform::clipboard::write(self.link_host(), &zuno_platform::clipboard::Clip::Text(msg.clone()));
                    match &n.link {
                        Some(l) => self.act(Act::Url(l.clone()), at),
                        None if !n.aumid.is_empty() => self.show(&self.st.sender(&n)),
                        _ => {}
                    }
                    let reply = msg.clone();
                    let our_win = self.screens.first().map(|s| s.input).unwrap_or(0);
                    let our_show = self.screens.first().map(|s| s.show).unwrap_or(0);
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_millis(450));
                        let fg = zuno_platform::wins::foreground();
                        if fg != 0 && fg != our_win && fg != our_show {
                            zuno_platform::keys::type_text(&reply);
                            std::thread::sleep(Duration::from_millis(60));
                            zuno_platform::keys::send_enter();
                        }
                    });
                    self.say(&format!("{}: {}", tr("Replied"), if n.title.is_empty() { &n.app } else { &n.title }), &msg);
                }
            }
            Act::NotesClear => {
                let _ = self.to.notes.send(notify::Cmd::Clear);
                self.st.notes.clear();
                self.st.toast = None;
                self.dirty |= topic::NOTES;
            }
            Act::CopyCode => {
                if let Some(c) = self.st.code.clone() {
                    if self.copy(&c.digits) {
                        self.st.code = Some(Code { copied: true, until: Instant::now() + Duration::from_millis(1800), ..c });
                        self.dirty |= topic::PILL;
                    }
                }
            }

            Act::Day(d) => {
                self.st.day = d;
                self.dirty |= topic::VIEW;
            }
            Act::Month => {
                self.st.month ^= true;
                self.dirty |= topic::VIEW;
            }
            Act::EventDelete(i) => {
                if i < self.st.own.len() {
                    self.st.own.remove(i);
                }
                self.events_changed();
            }
            Act::Field(f) => self.set_field(Some(f)),
            Act::Submit(f) => self.submit(f),
            Act::Result(i) => {
                if let Some(h) = self.st.results.get(i).cloned() {
                    self.act(h.act, at);
                }
            }

            Act::Session(s) => {
                self.close(false);
                self.save();
                match s {
                    Session::Lock => util::session::lock(),
                    Session::Sleep => util::session::sleep(),
                    Session::SignOut => util::session::sign_out(),
                    Session::Restart => util::session::restart(),
                    Session::ShutDown => util::session::shut_down(),
                }
            }

            Act::Wifi(on) => {
                self.st.net.wifi = Some(on);
                let _ = self.to.net.send(net::Cmd::WifiPower(on));
                self.dirty |= topic::NET;
            }
            Act::Bluetooth(on) => {
                self.st.net.bluetooth = Some(on);
                let _ = self.to.net.send(net::Cmd::BluetoothPower(on));
                self.dirty |= topic::NET;
            }
            Act::Connect(ssid, ask) => {
                if ask {
                    self.st.drafts.insert(Field::WifiPassword, TextBox::default());
                    self.st.wifi_ask = Some(ssid);
                    self.set_field(Some(Field::WifiPassword));
                    self.dirty |= topic::VIEW;
                } else {
                    self.st.wifi_ask = None;
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, None));
                }
            }
            Act::Disconnect => {
                let _ = self.to.net.send(net::Cmd::Disconnect);
            }
            Act::BtConnect(id, addr, is_le) => {
                let _ = self.to.net.send(net::Cmd::BtConnect(id, addr, is_le));
            }
            Act::BtDisconnect(id, addr, is_le) => {
                let _ = self.to.net.send(net::Cmd::BtDisconnect(id, addr, is_le));
            }
            Act::NetRefresh => {
                let _ = self.to.net.send(net::Cmd::Scan);
            }
            Act::Output(id) => {
                self.st.sound.device.clone_from(&id);
                let _ = self.to.audio.send(audio::Cmd::Device(id));
                self.dirty |= topic::SOUND;
            }
            Act::Mixer => {
                self.st.mixer ^= true;
                let _ = self.to.audio.send(audio::Cmd::Watch(self.st.mixer));
                self.dirty |= topic::SOUND;
            }
            Act::Mute => {
                self.st.sound.muted ^= true;
                let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                self.dirty |= topic::SOUND;
            }
            Act::MuteApp(exe, on) => {
                for s in self.st.sound.sessions.iter_mut().filter(|s| s.exe == exe) {
                    s.muted = on;
                }
                let _ = self.to.audio.send(audio::Cmd::SessionMute(exe, on));
                self.dirty |= topic::SOUND;
            }
            Act::Mode(m) => {
                power::set_mode(m);
                self.st.mode = power::mode();
                self.dirty |= topic::POWER;
            }
            Act::Plan(id) => {
                power::set_plan(id);
                self.st.plans = power::plans();
                self.st.mode = power::mode();
                self.dirty |= topic::POWER;
            }

            Act::Tray(i) => {
                let again = self.tray_click.take().is_some_and(|(k, t)| k == i && t.elapsed() < tray::double_click_time());
                if !again {
                    self.tray_click = Some((i, Instant::now()));
                    self.later(Tick::TrayClick, tray::double_click_time().as_millis() as u64);
                }
                self.tray_icon(i, at, if again { tray::Click::Double } else { tray::Click::Left });
            }
            Act::TrayMenu(i) => self.tray_icon(i, at, tray::Click::Right),

            Act::Wallpaper(p) => {
                let link = self.link.clone();
                util::thread("set wallpaper", move || {
                    wallpaper::set(&p);
                    link.send(crate::jobs::Msg::WallpaperChanged);
                });
            }
            Act::ScreenDay(d) => {
                self.st.screen_day = d.clamp(-59, 0);
                self.dirty |= topic::VIEW | topic::SCREEN;
            }
            Act::GithubYear(y) => {
                let current = self.st.today().y;
                let y = y.clamp(2008, current);
                if self.st.github_year != y {
                    self.st.github_year = y;
                    self.st.github.clear();
                    self.dirty |= topic::GITHUB;
                    let arg = (y < current).then_some(y);
                    crate::jobs::github(&self.link, &self.st.cfg.feeds.github, arg);
                }
            }
            Act::Url(u) => {
                self.expect();
                self.close_for_launch();
                let shot = u.starts_with("ms-screenclip:");
                util::thread("open", move || {
                    if shot {
                        // Our own panel should not be in the picture.
                        std::thread::sleep(Duration::from_millis(350));
                    }
                    util::open(&u);
                });
            }
            Act::Reveal(p) => {
                self.expect();
                self.close_for_launch();
                util::thread("open", move || util::reveal(&p));
            }
            Act::OpenCmd(dir) => {
                self.expect();
                self.close_for_launch();
                util::thread("open-cmd", move || {
                    use std::os::windows::process::CommandExt;
                    let target = std::path::Path::new(&dir);
                    let cwd = if target.is_dir() { target } else { target.parent().unwrap_or(target) };
                    let _ = std::process::Command::new("cmd.exe").current_dir(cwd).creation_flags(0x0000_0010).spawn();
                });
            }
            Act::Copy(t) => {
                if self.copy(&t) {
                    self.close(true);
                    self.say(tr("Copied"), &t);
                }
            }
            Act::Town(t) => {
                self.st.drafts.insert(Field::Town, TextBox::default());
                self.set_field(None);
                self.set(|c| c.weather.town = Some(t));
            }
            Act::Set(f) => self.set(|c| f(c)),
            Act::Autostart(on) => {
                if let Err(e) = crate::install::set_autostart(on) {
                    self.say(tr("That did not work"), &e.message());
                }
                self.st.autostart = crate::install::autostart();
                self.dirty |= topic::VIEW;
            }
            Act::ClaudeSetup => {
                match crate::install::claude_setup() {
                    Ok(()) => self.say("Claude Code", tr("Connected. The limits appear after its next answer.")),
                    Err(e) => self.say(tr("That did not work"), &e),
                }
                self.st.claude_ready = crate::install::claude_ready();
                self.dirty |= topic::VIEW | topic::LIMITS;
            }
            Act::ClaudeDisconnect => {
                let _ = std::fs::remove_file(crate::jobs::claude_file());
                self.st.claude_ready = false;
                self.dirty |= topic::VIEW | topic::LIMITS;
                self.say("Claude Code", tr("Disconnected"));
            }
            Act::EyeSkip | Act::EyeSnooze => {
                self.st.eye_until = None;
                self.dirty |= topic::PILL;
            }
            Act::NoteCreate => {
                let dir = zuno_platform::util::notes_dir();
                let title = self.st.draft(Field::Notes).trim().to_string();
                if let Ok(n) = zuno_core::notes::create(&dir, &title) {
                    self.st.drafts.remove(&Field::Notes);
                    self.edit_note(n.path);
                }
            }
            Act::NoteEdit(path) => self.edit_note(path.into()),
            Act::NoteBack => {
                self.set_field(None);
                self.st.note = None;
                self.dirty |= topic::VIEW;
            }
            Act::NoteBig => {
                self.st.note_big = !self.st.note_big;
                self.note_follow();
                self.dirty |= topic::VIEW;
            }
            Act::NoteRename(path) => {
                let path = std::path::PathBuf::from(path);
                if self.st.note.as_ref() != Some(&path) {
                    self.edit_note(path.clone());
                }
                let mut t = TextBox::new(&zuno_platform::util::file_stem(&path.to_string_lossy()));
                t.anchor = 0;
                self.st.drafts.insert(Field::NoteName, t);
                self.st.note_drop = None;
                self.set_field(Some(Field::NoteName));
                self.dirty |= topic::VIEW;
            }
            Act::NoteDelete(path) => {
                let path = std::path::PathBuf::from(path);
                if self.st.note_drop.as_ref() != Some(&path) {
                    self.st.note_drop = Some(path);
                } else {
                    // Leaving the text saves it first: what goes to the bin is what was seen.
                    if self.st.note.as_ref() == Some(&path) {
                        self.set_field(None);
                        self.st.note = None;
                    }
                    if let Err(e) = zuno_core::notes::trash(&zuno_platform::util::notes_dir(), &path) {
                        self.say(tr("That did not work"), &e.to_string());
                    }
                    self.st.note_drop = None;
                }
                self.dirty |= topic::VIEW | topic::EDIT;
            }
            Act::NoteFull => {
                let note = self.st.note.clone();
                self.open(What::Notepad, Some(at.monitor), None);
                if let Some(p) = note {
                    self.edit_note(p);
                }
            }
            Act::CurrencyRefresh => {
                crate::jobs::currency(&self.link, &self.st.cfg.feeds.currency_from);
                self.dirty |= topic::CURRENCY;
            }
            Act::LookForUpdate => self.look_for_update(),
            Act::Update => {
                if let (Some(r), false) = (self.st.update.newer().cloned(), self.st.update.busy()) {
                    self.st.update.stage = Stage::Fetching(0.0);
                    self.dirty |= topic::UPDATE;
                    crate::update::fetch(&self.link, r, self.run.trial);
                }
            }
            Act::ColorPicker => {
                self.close(false);
                crate::pick::colour(&self.link);
            }
            Act::Quit => self.quit(),
            Act::RestartExplorer => util::thread("explorer", || {
                let mut pids: Vec<u32> = taskbar::explorer_bars().into_iter().map(wins::pid).collect();
                pids.dedup();
                for p in pids {
                    wins::end(p);
                }
                // Windows usually starts it again by itself.
                std::thread::sleep(Duration::from_secs(3));
                if taskbar::explorer_bars().is_empty() {
                    util::run("explorer.exe", "", false);
                }
            }),
        }
    }

    fn windows_of(&self, id: &str, monitor: isize) -> Vec<isize> {
        self.st.windows_on(id, monitor).iter().map(|w| w.hwnd).collect()
    }
    /// A click on an app: start it, bring it forward, put it away, or go to its next window.
    fn app(&mut self, id: &str, monitor: isize) {
        let w = self.windows_of(id, monitor);
        let front = w.iter().position(|h| *h == self.st.active);
        let away = front.is_some_and(|i| self.st.wins.iter().any(|x| x.hwnd == w[i] && x.minimized));
        let Some(first) = w.first().copied() else {
            return self.launch(id.to_string(), false);
        };
        match front.filter(|_| !away) {
            Some(i) if w.len() == 1 => {
                self.close(false);
                self.poke(id, Poke::Dip);
                self.genie_minimize(w[i]);
            }
            Some(_) => {
                self.close(false);
                self.poke(id, Poke::Hop(STEP));
                // The one at the very back comes next, so clicking again goes through all of them.
                wins::activate(*w.last().unwrap());
            }
            None => {
                self.close(false);
                self.poke(id, Poke::Hop(STEP));
                if self.st.wins.iter().any(|x| x.hwnd == first && x.minimized) {
                    self.genie_restore(first);
                } else {
                    wins::activate(first);
                }
            }
        }
    }
    /// A click on something an app said: bring it forward. Unlike a click on its icon, this never puts it away.
    fn show(&mut self, id: &str) {
        // On whatever screen it is.
        let all: Vec<isize> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd).is_some_and(|o| o == id)).map(|w| w.hwnd).collect();
        let Some(w) = zuno_core::tasks::to_show(&all, self.st.active) else {
            return self.launch(id.to_string(), false);
        };
        self.close(false);
        self.poke(id, Poke::Hop(STEP));
        wins::activate(w);
    }
    fn launch(&mut self, id: String, admin: bool) {
        self.expect();
        self.close(false);
        self.starts(&id);
        util::thread("launch", move || {
            apps::launch(&id, admin);
        });
    }
    fn timer(&mut self, secs: i64, focus: bool) {
        self.st.timer = Some(Timer { total: secs, ends: Instant::now() + Duration::from_secs(secs.max(1) as u64), paused: None, focus });
        self.cancel(Tick::Second);
        self.dirty |= topic::TIMER;
        if self.panel() == Some(&What::Start) {
            self.close(true);
        }
    }
    fn dismiss(&mut self, id: u32) {
        if id != 0 {
            let _ = self.to.notes.send(notify::Cmd::Remove(id));
            self.st.notes.retain(|n| n.id != id);
        }
        if self.st.toast.as_ref().is_some_and(|t| t.note.id == id) {
            self.st.toast = None;
        }
        self.dirty |= topic::NOTES;
    }
    fn tray_icon(&mut self, i: usize, at: At, c: tray::Click) {
        // Keyboard users can have their pointer on an entirely different monitor.
        if let (Some(t), Some(screen)) = (self.st.tray.get(i).cloned(), self.screen(at.monitor)) {
            let x = screen.m.x + (at.x * screen.scale).round() as i32;
            let y = screen.m.y + (at.y * screen.scale).round() as i32;
            // Some programs open their menu with the left button too.
            if c == tray::Click::Right || self.shown.panel.is_none() {
                self.begin_tray_menu(screen.input, t.hwnd, tray::owner_pid(&t));
            }
            tray::click(&t, c, x, y);
        }
    }
    pub fn copy(&self, t: &str) -> bool {
        // Automatic checks leave the user's clipboard alone.
        if self.run.hands_off {
            return true;
        }
        clipboard::write(self.link_host(), &clipboard::Clip::Text(t.into()))
    }
    fn todos_changed(&mut self) {
        self.unsaved.todos = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::LISTS;
    }
    fn events_changed(&mut self) {
        self.unsaved.own = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::AGENDA;
    }

    /// Enter in a field, or the button next to it.
    pub fn submit(&mut self, f: Field) {
        let text = self.st.draft(f).trim().to_string();
        let clear = |a: &mut App| {
            a.st.drafts.insert(f, TextBox::default());
            a.dirty |= topic::EDIT;
        };
        match f {
            Field::Search | Field::Filter | Field::Clips => {}
            Field::Todo | Field::Agenda => {
                let today = self.st.today();
                let Some(e) = quickadd::parse(&text, today) else { return };
                // On another day's page a day has to be named only to mean a different one.
                let day = if f == Field::Agenda && e.day == today { self.st.day } else { e.day };
                match (f, e.minutes) {
                    (Field::Todo, None) => {
                        self.st.todos.push(Todo { text: e.title, done: false, day });
                        self.todos_changed();
                    }
                    (_, m) => {
                        self.st.own.push(OwnEvent { title: e.title, start: day.at(m.unwrap_or(0)) });
                        self.events_changed();
                        if f == Field::Todo {
                            self.st.day = day;
                        }
                    }
                }
                clear(self);
            }
            Field::Timer => {
                if let Some(s) = quickadd::duration(&text) {
                    clear(self);
                    self.set_field(None);
                    self.timer(s, false);
                }
            }
            Field::WifiPassword => {
                if let Some(ssid) = self.st.wifi_ask.take() {
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, Some(self.st.draft(f).to_string())));
                }
                clear(self);
                self.set_field(None);
                self.dirty |= topic::VIEW;
            }
            Field::Town => {
                if let Some(t) = self.st.towns.first().cloned() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| c.weather.town = Some(t));
                }
            }
            Field::Calendar => {
                let url = text.replacen("webcal://", "https://", 1);
                if url.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if url.starts_with("https://") {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.feeds.calendars.contains(&url) {
                            c.feeds.calendars.push(url)
                        }
                    });
                }
            }
            Field::Group => {
                if !text.is_empty() {
                    clear(self);
                    self.set_field(None);
                    self.add_zone(&text);
                }
            }
            Field::Rename(id) => {
                if !text.is_empty() {
                    clear(self);
                    self.set_field(None);
                    self.zone(id, |z| z.name = text);
                    if self.panel() == Some(&What::Rename(id)) {
                        self.close(true);
                    }
                }
            }
            Field::Limits => {
                // Explorer copies paths in quotes.
                let from = text.trim().trim_matches('"').to_string();
                if from.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if from.starts_with("https://") || std::path::Path::new(&from).is_file() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.ai.sources.contains(&from) {
                            c.ai.sources.push(from)
                        }
                    });
                } else if !from.is_empty() {
                    self.say(tr("There is no such file"), &from);
                }
            }
            Field::Name | Field::Font | Field::Github | Field::Currency | Field::Notes => self.set_field(None),
            Field::NoteName => self.set_field(Some(Field::Note)),
            // Enter is a new line there, handled with the other keys.
            Field::Note => {}
            Field::Settings => {}
            Field::NoteReply => {
                if let Some(id) = self.st.toast.as_ref().map(|t| t.note.id) {
                    self.act(Act::NoteReplySend(id, None), self.keyboard());
                }
            }
            Field::ClipEdit => {
                let text = self.st.draft(Field::ClipEdit).to_string();
                if !text.trim().is_empty() {
                    let _ = zuno_platform::clipboard::write(self.link_host(), &zuno_platform::clipboard::Clip::Text(text.clone()));
                    let gone = self.st.stash.push(zuno_core::stash::StashKind::Text(text), zuno_platform::util::now(), None);
                    self.forget_pictures(gone);
                    self.st.selected = 0;
                    self.set_field(None);
                    self.dirty |= topic::VIEW;
                }
            }
        }
    }
    fn edit_note(&mut self, path: std::path::PathBuf) {
        self.set_field(None);
        match std::fs::read_to_string(&path) {
            Ok(text) if text.chars().count() <= zuno_core::edit::NOTE_MOST => {
                let mut t = TextBox::new(&text.replace("\r\n", "\n"));
                t.lines = true;
                self.st.drafts.insert(Field::Note, t);
                (self.st.note, self.st.note_top, self.st.note_drop) = (Some(path), 0, None);
                self.set_field(Some(Field::Note));
                self.note_follow();
            }
            // Too long, or not text: Windows can do it, and nothing here can spoil it.
            _ => {
                let _ = zuno_platform::util::open(&path.to_string_lossy());
            }
        }
        self.dirty |= topic::VIEW | topic::EDIT;
    }
    /// What has been written goes to the file.
    pub fn save_note(&mut self) {
        let (Some(path), Some(t)) = (&self.st.note, self.st.drafts.get(&Field::Note)) else { return };
        let same = std::fs::read_to_string(path).is_ok_and(|old| old.replace("\r\n", "\n") == t.text);
        if !same {
            // Windows' editors expect both characters.
            if let Err(e) = zuno_core::notes::atomic_write(path, t.text.replace('\n', "\r\n").as_bytes()) {
                self.say(tr("That did not work"), &e.to_string());
            }
        }
    }
    /// The lines of the open note as the panel breaks them.
    fn note_lines(&self) -> Vec<(usize, usize)> {
        let sh = self.gfx.shared.clone();
        let width = crate::views::widgets::note_width(&self.st);
        zuno_core::edit::wrap(self.st.draft(Field::Note), width, |s| sh.measure(s, crate::views::widgets::NOTE_SIZE, 400, None).0)
    }
    /// Keep the line with the caret in sight.
    pub fn note_follow(&mut self) {
        let lines = self.note_lines();
        let caret = self.st.drafts.get(&Field::Note).map_or(0, |t| t.caret);
        let at = lines.iter().rposition(|l| l.0 <= caret).unwrap_or(0);
        let rows = crate::views::widgets::note_rows(&self.st);
        self.st.note_top = self.st.note_top.min(at).max((at + 1).saturating_sub(rows));
        self.dirty |= topic::EDIT;
    }
    pub fn note_scroll(&mut self, by: i32) {
        let most = self.note_lines().len().saturating_sub(crate::views::widgets::note_rows(&self.st));
        self.st.note_top = (self.st.note_top as i32 + by).clamp(0, most as i32) as usize;
        self.dirty |= topic::EDIT;
    }
    /// A click or a drag at a point of the editor, measured from its top left.
    pub fn note_point(&mut self, x: f32, y: f32, select: bool) {
        let lines = self.note_lines();
        let row = (y / crate::views::widgets::NOTE_LINE).floor().max(0.0) as usize + self.st.note_top;
        let Some(&(from, to)) = lines.get(row.min(lines.len().saturating_sub(1))) else { return };
        let sh = self.gfx.shared.clone();
        let Some(t) = self.st.drafts.get_mut(&Field::Note) else { return };
        let line: String = t.text.chars().skip(from).take(to - from).collect();
        t.place(from + sh.char_at(&line, crate::views::widgets::NOTE_SIZE, 400, x), select);
        self.note_follow();
    }
    /// The keys that mean something else in a text of many lines; `true` when this was one.
    pub fn note_key(&mut self, k: u16, ctrl: bool, shift: bool) -> bool {
        use windows::Win32::UI::Input::KeyboardAndMouse::*;
        let lines = self.note_lines();
        let sh = self.gfx.shared.clone();
        let wide = |s: &str| sh.measure(s, crate::views::widgets::NOTE_SIZE, 400, None).0;
        let rows = crate::views::widgets::note_rows(&self.st);
        let Some(t) = self.st.drafts.get_mut(&Field::Note) else { return false };
        let at = lines.iter().rposition(|l| l.0 <= t.caret).unwrap_or(0);
        let text: Vec<char> = t.text.chars().collect();
        let part = |a: usize, b: usize| text[a..b].iter().collect::<String>();
        let k = VIRTUAL_KEY(k);
        match k {
            VK_RETURN => t.insert("\n"),
            VK_HOME if !ctrl => t.place(lines[at].0, shift),
            VK_END if !ctrl => t.place(lines[at].1, shift),
            VK_UP | VK_DOWN | VK_PRIOR | VK_NEXT => {
                let by = if matches!(k, VK_UP | VK_DOWN) { 1 } else { rows };
                let to = if matches!(k, VK_UP | VK_PRIOR) { at.saturating_sub(by) } else { (at + by).min(lines.len() - 1) };
                let x = wide(&part(lines[at].0, t.caret.clamp(lines[at].0, lines[at].1)));
                t.place(lines[to].0 + sh.char_at(&part(lines[to].0, lines[to].1), crate::views::widgets::NOTE_SIZE, 400, x), shift);
            }
            _ => return false,
        }
        true
    }
    /// Fields that hold a setting take effect when they are left.
    pub fn commit_field(&mut self) {
        let Some(f) = self.st.field else { return };
        let t = self.st.draft(f).trim().to_string();
        match f {
            Field::Note => self.save_note(),
            Field::NoteName => {
                let Some(path) = self.st.note.clone() else { return };
                match zuno_core::notes::rename(&path, &t) {
                    Ok(to) => self.st.note = Some(to),
                    Err(e) => self.say(tr("That did not work"), &e.to_string()),
                }
                self.dirty |= topic::VIEW;
            }
            Field::Name => self.set(|c| c.general.name = t),
            // Clicking elsewhere keeps what was typed.
            Field::Rename(id) if !t.is_empty() => self.zone(id, |z| z.name = t),
            Field::Font => self.set(|c| c.look.font = t),
            Field::Github => {
                // A pasted address of the profile is fine too.
                let name = t.trim_end_matches('/').rsplit(['/', '@']).next().unwrap_or("").to_string();
                self.set(|c| c.feeds.github = name)
            }
            _ => {}
        }
    }

    /// The colour under the pointer, and the click that takes it.
    pub fn picked(&mut self, p: Option<(zuno_core::color::Color, i32, i32, bool)>) {
        self.shown.picker = None;
        self.dirty |= topic::VIEW;
        let Some((c, x, y, taken)) = p else { return };
        let hex = c.hex();
        if taken {
            self.copy(&hex);
            self.keep(StashKind::Text(hex.clone()));
            self.say(tr("Copied"), &hex);
        } else {
            self.cursor_tip(hex, x, y);
        }
    }

    /// To-dos ticked off before today have done their duty.
    pub fn tidy(&mut self) {
        let today = self.st.today();
        self.st.todos.retain(|t| !(t.done && t.day < today));
        let old = self.st.now - 90 * 86400;
        self.st.own.retain(|e| e.start > old);
    }
}

/// What a widget is called.
pub fn kind_name(k: zuno_core::zones::Kind) -> &'static str {
    use zuno_core::zones::Kind;
    match k {
        Kind::Group => tr("Desktop"),
        Kind::Photo => tr("Photo"),
        Kind::Clock => tr("Clock"),
        Kind::Calendar => tr("Calendar"),
        Kind::Weather => tr("Weather"),
        Kind::Music => tr("Music"),
        Kind::Battery => tr("Battery"),
        Kind::System => tr("System"),
        Kind::Todo => tr("To do"),
        Kind::RecycleBin => tr("Recycle Bin"),
    }
}
