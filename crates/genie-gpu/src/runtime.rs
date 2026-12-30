use super::gpu::{fail, Capture, Gpu, Image, Surface};
use super::{progress, PxRect};
use std::{
    collections::HashMap,
    mem::size_of,
    sync::{
        mpsc::{self, Receiver, SyncSender},
        Mutex, OnceLock,
    },
    time::{Duration, Instant},
};
use windows::{
    core::{w, Error, Result, PCWSTR},
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::{Direct3D11::ID3D11Query, Dwm::*},
        System::{
            LibraryLoader::GetModuleHandleW,
            WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED},
        },
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
};

const LIMIT: usize = 8;
const CACHE_LIMIT: usize = 12;
const CACHE_BYTES: u64 = 192 * 1024 * 1024;
const MAX_AGE: Duration = Duration::from_secs(300);
const FRESH: Duration = Duration::from_millis(200);
const START_TIMEOUT: Duration = Duration::from_millis(600);
type Activate = fn(isize);
type Ack = SyncSender<bool>;

/// Snapshot of the last observed hardware and completed work. Counts accumulate per process.
#[derive(Debug, Default, Clone)]
pub struct Diagnostics {
    pub adapter: String,
    pub completed: u64,
    pub frames: u64,
    pub verified_draws: u64,
    pub vertex_invocations: u64,
    pub pixel_invocations: u64,
    pub last_error: String,
}
static REPORT: OnceLock<Mutex<Diagnostics>> = OnceLock::new();
fn report() -> std::sync::MutexGuard<'static, Diagnostics> {
    REPORT.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner())
}
pub fn diagnostics() -> Diagnostics {
    report().clone()
}
fn log_error(e: impl std::fmt::Display) {
    let message = e.to_string();
    eprintln!("Genie · {message}");
    report().last_error = message;
}

#[derive(Clone, Copy)]
enum Mode {
    Warm,
    Forget,
    Snapshot,
    Play { icon: PxRect, reverse: bool, wait: bool, activate: Option<Activate> },
}

struct Request {
    h: isize,
    mode: Mode,
    reply: Ack,
    at: Instant,
}
fn send(h: isize, mode: Mode) -> bool {
    static THREAD: OnceLock<Mutex<Option<SyncSender<Request>>>> = OnceLock::new();
    let (reply, rx) = mpsc::sync_channel(0);
    let request = Request { h, mode, reply, at: Instant::now() };
    let mut handle = THREAD.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    if handle.is_none() {
        let (tx, jobs) = mpsc::sync_channel(32);
        match std::thread::Builder::new().name("genie-d3d11".into()).spawn(move || {
            if let Err(e) = worker(jobs) {
                log_error(e);
            }
        }) {
            Ok(_) => *handle = Some(tx),
            Err(e) => {
                log_error(e);
                return false;
            }
        }
    }
    if let Some(tx) = handle.as_ref() {
        match tx.try_send(request) {
            Ok(()) => {}
            Err(mpsc::TrySendError::Full(_)) => {
                log_error("Request queue full");
                return false;
            }
            Err(mpsc::TrySendError::Disconnected(_)) => {
                *handle = None;
                log_error("Renderer stopped");
                return false;
            }
        }
    }
    drop(handle);
    match rx.recv_timeout(START_TIMEOUT) {
        Ok(ok) => ok,
        Err(mpsc::RecvTimeoutError::Disconnected) => false,
        Err(mpsc::RecvTimeoutError::Timeout) => {
            log_error("First-frame acknowledgement timed out");
            false
        }
    }
}

/// Optional. Front-load device creation and shader compilation away from a minimize event.
pub fn warm_up() -> bool {
    send(0, Mode::Warm)
}

/// Call on window destruction or whenever a cached snapshot should be discarded.
pub fn forget(h: isize) {
    let _ = send(h, Mode::Forget);
}

/// Refresh a GPU snapshot ahead of external minimizes. Call from a worker, not a window hook.
pub fn snapshot_if_visible(h: isize, scale: f32) {
    let _ = try_snapshot(h, scale);
}
pub fn try_snapshot(h: isize, _scale: f32) -> bool {
    h != 0 && send(h, Mode::Snapshot)
}

/// Success requires a successful first Present. With wait_first, also wait for composition.
pub fn play(h: isize, dst: PxRect, _scale: f32, wait_first: bool) -> bool {
    h != 0 && dst.valid(4) && send(h, Mode::Play { icon: dst, reverse: false, wait: wait_first, activate: None })
}

fn native_restore(h: isize) {
    unsafe {
        let _ = ShowWindowAsync(hwnd(h), SW_RESTORE);
        let _ = SetForegroundWindow(hwnd(h));
    }
}

pub fn play_restore(h: isize, src_icon: PxRect, scale: f32, activate_after: bool) -> bool {
    play_restore_with(h, src_icon, scale, activate_after.then_some(native_restore))
}

/// Callback must return promptly. Do not call a synchronous Genie API from inside it.
pub fn play_restore_with(h: isize, src_icon: PxRect, _scale: f32, activate: Option<Activate>) -> bool {
    h != 0 && src_icon.valid(4) && send(h, Mode::Play { icon: src_icon, reverse: true, wait: false, activate })
}

fn hwnd(h: isize) -> HWND {
    HWND(h as *mut _)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    h: isize,
    pid: u32,
    tid: u32,
}
impl Key {
    fn get(h: isize) -> Option<Self> {
        let mut pid = 0;
        let tid = unsafe { GetWindowThreadProcessId(hwnd(h), Some(&mut pid)) };
        (tid != 0 && pid != 0).then_some(Self { h, pid, tid })
    }

    fn alive(self) -> bool {
        Self::get(self.h) == Some(self)
    }

    fn visible(self) -> bool {
        unsafe { IsWindowVisible(hwnd(self.h)).as_bool() && !IsIconic(hwnd(self.h)).as_bool() }
    }

    fn permitted(self) -> bool {
        let mut flags = 0;
        // Some windows do not support this query. WGC still enforces OS capture policy.
        unsafe { GetWindowDisplayAffinity(hwnd(self.h), &mut flags).is_err() || flags == WDA_NONE.0 }
    }

    fn bounds(self) -> Vec<PxRect> {
        unsafe {
            let mut out = Vec::with_capacity(2);
            let mut r = RECT::default();
            let mut add = |r: RECT| {
                let rect = PxRect { x: r.left, y: r.top, w: r.right.saturating_sub(r.left), h: r.bottom.saturating_sub(r.top) };
                if rect.valid(1) && !out.contains(&rect) {
                    out.push(rect);
                }
            };
            if DwmGetWindowAttribute(hwnd(self.h), DWMWA_EXTENDED_FRAME_BOUNDS, (&mut r as *mut RECT).cast(), size_of::<RECT>() as u32).is_ok() {
                add(r);
            }
            if GetWindowRect(hwnd(self.h), &mut r).is_ok() {
                add(r);
            }
            out
        }
    }
}

unsafe extern "system" fn wnd_proc(w: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_ERASEBKGND => LRESULT(1),
        _ => unsafe { DefWindowProcW(w, msg, wp, lp) },
    }
}
const CLASS: PCWSTR = w!("ZunoGenieD3D11.Overlay.v1");
struct Window(HWND);
impl Window {
    fn new(c: PxRect) -> Result<Self> {
        unsafe {
            let module = GetModuleHandleW(None)?;
            let w = Self(CreateWindowExW(
                WS_EX_NOREDIRECTIONBITMAP | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                CLASS,
                PCWSTR::null(),
                WS_POPUP,
                c.x,
                c.y,
                c.w,
                c.h,
                None,
                None,
                Some(module.into()),
                None,
            )?);
            let mut actual = RECT::default();
            GetWindowRect(w.0, &mut actual)?;
            if (actual.left, actual.top, actual.right, actual.bottom) != (c.x, c.y, c.x + c.w, c.y + c.h) {
                return Err(fail("Overlay window did not receive the requested physical bounds"));
            }
            Ok(w)
        }
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}

fn pump() {
    unsafe {
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

struct Pending {
    capture: Capture,
    request: Request,
}

struct Overlay {
    // Release the composition target and swap chain before destroying the HWND.
    surface: Surface,
    window: Window,
    image: Image,
    icon: PxRect,
    start: Instant,
    from: f32,
    last: f32,
    reverse: bool,
    activate: Option<Activate>,
    settling: Option<Instant>,
    ready: Option<Instant>,
    ack: Option<Ack>,
    query: Option<ID3D11Query>,
    frames: u64,
}

impl Overlay {
    fn start(gpu: &Gpu, key: Key, image: Image, req: Request, from: Option<f32>) -> Result<Self> {
        let Mode::Play { icon, reverse, wait, activate } = req.mode else {
            return Err(fail("Expected animation"));
        };
        let canvas = image.rect.canvas(icon).ok_or_else(|| fail("Overlay is too large or out of range"))?;
        let window = Window::new(canvas)?;
        let surface = gpu.surface(window.0, canvas, image.rect, icon)?;
        let first = from.unwrap_or(if reverse { 1. } else { 0. });
        let query = if std::env::var_os("GENIE_GPU_VERIFY").is_some() { Some(gpu.query()?) } else { None };
        gpu.draw(&surface, &image, first, alpha(first, reverse), query.as_ref())?;
        if !key.alive() || !key.permitted() || req.at.elapsed() >= START_TIMEOUT {
            return Err(fail("Window changed or first frame was late"));
        }
        unsafe {
            let _ = ShowWindow(window.0, SW_SHOWNOACTIVATE);
            if !IsWindowVisible(window.0).as_bool() {
                return Err(fail("Overlay could not be shown"));
            }
        }
        let ack = if wait {
            gpu.wait_commit()?;
            Some(req.reply)
        } else {
            req.reply.send(true).map_err(|_| fail("Caller cancelled"))?;
            None
        };
        Ok(Self { surface, window, image, icon, start: Instant::now(), from: first, last: first, reverse, activate, settling: None, ready: None, ack, query, frames: 1 })
    }

    fn check_query(&mut self, gpu: &Gpu) -> Result<()> {
        if let Some(q) = &self.query {
            if let Some((vs, ps)) = gpu.counters(q)? {
                self.query = None;
                if vs == 0 || ps == 0 {
                    return Err(fail("Hardware query returned zero shader invocations"));
                }
                let mut d = report();
                d.verified_draws += 1;
                d.vertex_invocations += vs;
                d.pixel_invocations += ps;
                eprintln!("Genie hardware query · VS {vs}, PS {ps}");
            }
        }
        Ok(())
    }

    fn tick(&mut self, gpu: &Gpu, key: Key, now: Instant) -> Result<bool> {
        if !key.alive() || !key.permitted() || !unsafe { IsWindowVisible(self.window.0).as_bool() } {
            return Err(fail("Target closed, overlay hidden or capture excluded"));
        }
        self.check_query(gpu)?;
        let mut opacity = 1.0;
        if let Some(since) = self.settling {
            // Keep the full-size snapshot until the real window has returned. A
            // non-activating restore is owned by the host and skips this phase.
            if !key.visible() && now.duration_since(since) < Duration::from_millis(320) {
                return Ok(false);
            }
            let ready = *self.ready.get_or_insert(now);
            let elapsed = now.duration_since(ready).as_secs_f32();
            if elapsed < 0.120 {
                return Ok(false);
            }
            opacity = (1. - (elapsed - 0.120) / 0.090).clamp(0., 1.);
        }
        let t = progress(self.from, self.reverse, now.duration_since(self.start));
        gpu.draw(&self.surface, &self.image, t, opacity * alpha(t, self.reverse), None)?;
        self.last = t;
        self.frames += 1;
        if !self.reverse {
            return Ok(t >= 1.);
        }
        if t > 0. {
            return Ok(false);
        }
        if let Some(activate) = self.activate.take() {
            activate(key.h);
            self.settling = Some(Instant::now());
            return Ok(false);
        }
        Ok(self.settling.is_none() || opacity <= 0.)
    }

    fn abort(&mut self, key: Key) {
        // A restore that was already accepted still needs its native handoff on device loss.
        if self.ack.is_none() && key.alive() {
            if let Some(activate) = self.activate.take() {
                activate(key.h);
            }
        }
    }
}

fn alpha(t: f32, reverse: bool) -> f32 {
    if reverse {
        1.
    } else {
        ((1. - t) / 0.15).clamp(0., 1.)
    }
}

#[derive(Default)]
struct State {
    cache: HashMap<Key, Image>,
    pending: HashMap<Key, Pending>,
    active: HashMap<Key, Overlay>,
}

impl State {
    fn cache_image(&mut self, key: Key, image: &Image) {
        if image.bytes > CACHE_BYTES {
            self.cache.remove(&key);
            return;
        }
        self.cache.insert(key, image.clone());
        while self.cache.len() > CACHE_LIMIT || self.cache.values().map(|i| i.bytes).sum::<u64>() > CACHE_BYTES {
            let Some(oldest) = self.cache.iter().min_by_key(|(_, i)| i.at).map(|(&k, _)| k) else {
                break;
            };
            self.cache.remove(&oldest);
        }
    }

    fn discard(&mut self, h: isize) {
        self.active.retain(|k, _| k.h != h);
        self.pending.retain(|k, _| k.h != h);
        self.cache.retain(|k, _| k.h != h);
    }

    fn submit(&mut self, gpu: &Gpu, req: Request) -> Result<()> {
        if req.at.elapsed() >= START_TIMEOUT {
            return Err(fail("Expired overlay request"));
        }
        match req.mode {
            Mode::Warm => {
                let _ = req.reply.send(true);
                return Ok(());
            }
            Mode::Forget => {
                self.discard(req.h);
                let _ = req.reply.send(true);
                return Ok(());
            }
            _ => {}
        }
        let key = Key::get(req.h).ok_or_else(|| fail("Invalid target window"))?;
        if !key.permitted() {
            self.discard(req.h);
            return Err(fail("Capture excluded by target"));
        }
        if let Some(current) = self.active.get_mut(&key) {
            if let Mode::Play { icon, reverse, activate, wait } = req.mode {
                if current.reverse == reverse || current.ack.is_some() {
                    return Err(fail("Duplicate or pending animation"));
                }
                if current.icon == icon {
                    current.from = current.last;
                    current.start = Instant::now();
                    current.reverse = reverse;
                    current.activate = activate;
                    current.settling = None;
                    current.ready = None;
                    if wait {
                        current.ack = Some(req.reply);
                    } else if req.reply.send(true).is_err() {
                        self.active.remove(&key);
                    }
                    return Ok(());
                }
                // A changed dock location needs a new canvas. Keep the old one
                // until the replacement has successfully presented.
                let next = Overlay::start(gpu, key, current.image.clone(), req, Some(current.last))?;
                self.active.insert(key, next);
                return Ok(());
            }
            return Err(fail("Window is already animating"));
        }
        if !key.visible() && matches!(req.mode, Mode::Play { .. }) {
            if let Some(image) = self.cache.get(&key).filter(|i| i.at.elapsed() <= MAX_AGE).cloned() {
                if self.pending.contains_key(&key) || self.active.len() + self.pending.len() < LIMIT {
                    self.pending.remove(&key);
                    return self.ready(gpu, key, req, image);
                }
            }
        }
        if let Some(p) = self.pending.get_mut(&key) {
            if matches!(p.request.mode, Mode::Snapshot) && matches!(req.mode, Mode::Play { .. }) {
                p.request = req;
                return Ok(());
            }
            return Err(fail("Capture already in progress"));
        }
        if self.active.len() + self.pending.len() >= LIMIT {
            return Err(fail("Too many concurrent overlays"));
        }
        let visible = key.visible();
        let bounds = if visible { key.bounds() } else { Vec::new() };
        if let Some(image) = self.cache.get(&key) {
            let matches = (!visible || bounds.contains(&image.rect)) && image.at.elapsed() <= MAX_AGE;
            if !matches {
                self.cache.remove(&key);
            } else if !visible || image.at.elapsed() < FRESH {
                return self.ready(gpu, key, req, image.clone());
            }
        }
        if !visible {
            return Err(fail("Hidden window has no cached GPU snapshot"));
        }
        let capture = Capture::start(gpu, hwnd(req.h), &bounds)?;
        self.pending.insert(key, Pending { capture, request: req });
        Ok(())
    }

    fn ready(&mut self, gpu: &Gpu, key: Key, req: Request, image: Image) -> Result<()> {
        if !key.alive() || !key.permitted() {
            return Err(fail("Window no longer available"));
        }
        match req.mode {
            Mode::Snapshot => {
                let _ = req.reply.send(key.visible() && self.cache.contains_key(&key));
            }
            Mode::Play { .. } => {
                let current = Overlay::start(gpu, key, image, req, None)?;
                self.active.insert(key, current);
            }
            _ => unreachable!(),
        }
        Ok(())
    }

    fn poll(&mut self, gpu: &Gpu) {
        let mut ready = Vec::new();
        for (&key, p) in &self.pending {
            match p.capture.poll(gpu) {
                Ok(None) => continue,
                Ok(Some(i)) => ready.push((key, Ok(i))),
                Err(e) => ready.push((key, Err(e))),
            }
        }
        for (key, result) in ready {
            let Some(Pending { capture, request }) = self.pending.remove(&key) else {
                continue;
            };
            drop(capture);
            if !key.alive() || !key.permitted() {
                self.cache.remove(&key);
                continue;
            }
            let image = match result {
                Ok(image) if key.visible() && key.bounds().contains(&image.rect) => {
                    self.cache_image(key, &image);
                    image
                }
                other => {
                    // A minimize may race an in-flight refresh. Never cache a frame
                    // captured after the real window became hidden.
                    if key.visible() || matches!(request.mode, Mode::Snapshot) {
                        match other {
                            Err(e) => log_error(e),
                            Ok(_) => log_error("Window bounds changed during capture"),
                        }
                        continue;
                    }
                    let Some(old) = self.cache.get(&key).filter(|i| i.at.elapsed() <= MAX_AGE) else {
                        log_error("Window hidden before a usable snapshot was captured");
                        continue;
                    };
                    old.clone()
                }
            };
            if let Err(e) = self.ready(gpu, key, request, image) {
                log_error(e);
            }
        }
    }

    fn render(&mut self, gpu: &Gpu, now: Instant) -> Result<()> {
        if self.active.is_empty() {
            return Ok(());
        }
        pump();
        let mut done = Vec::new();
        self.active.retain(|&key, o| {
            if o.start >= now {
                return true;
            }
            match o.tick(gpu, key, now) {
                Ok(finished) => {
                    if finished {
                        done.push(key);
                    }
                    true
                }
                Err(e) => {
                    log_error(e);
                    o.abort(key);
                    false
                }
            }
        });
        if self.active.is_empty() {
            return Ok(());
        }
        // One compositor fence per batch. No CPU polling or sleep loop per window.
        unsafe {
            DwmFlush()?;
        }
        self.active.retain(|_, o| {
            if let Some(ack) = o.ack.take() {
                if ack.send(true).is_err() {
                    return false;
                }
                o.start = Instant::now();
            }
            true
        });
        for key in done {
            if let Some(mut o) = self.active.remove(&key) {
                o.check_query(gpu)?;
                if o.query.is_some() {
                    log_error("Pipeline statistics were not ready on the last frame");
                }
                let mut d = report();
                d.completed += 1;
                d.frames += o.frames;
                if o.reverse {
                    self.cache.remove(&key);
                }
            }
        }
        Ok(())
    }

    fn abort_all(&mut self) {
        for (&k, o) in &mut self.active {
            o.abort(k);
        }
        *self = Self::default();
    }
}

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe {
            RoUninitialize();
        }
    }
}

fn worker(rx: Receiver<Request>) -> Result<()> {
    unsafe {
        RoInitialize(RO_INIT_MULTITHREADED)?;
    }
    let _apartment = Apartment;
    unsafe {
        let prev = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        if prev.0.is_null() {
            return Err(Error::from_thread());
        }
        let class = WNDCLASSW { hInstance: GetModuleHandleW(None)?.into(), lpfnWndProc: Some(wnd_proc), lpszClassName: CLASS, ..Default::default() };
        if RegisterClassW(&class) == 0 {
            return Err(Error::from_thread());
        }
    }
    let mut gpu: Option<Gpu> = None;
    let mut state = State::default();
    let mut last_use = Instant::now();
    let mut cleanup = Instant::now();
    loop {
        let first = if !state.active.is_empty() {
            None
        } else if gpu.is_none() {
            Some(rx.recv().map_err(|_| fail("Command channel closed"))?)
        } else {
            let delay = if state.pending.is_empty() { Duration::from_secs(2) } else { Duration::from_millis(2) };
            match rx.recv_timeout(delay) {
                Ok(r) => Some(r),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
                Err(_) => return Ok(()),
            }
        };
        let frame_time = Instant::now();
        if cleanup.elapsed() >= Duration::from_secs(2) {
            state.cache.retain(|k, i| k.alive() && k.permitted() && i.at.elapsed() <= MAX_AGE);
            cleanup = frame_time;
        }
        for req in first.into_iter().chain(rx.try_iter()).take(16) {
            if matches!(req.mode, Mode::Forget) && gpu.is_none() {
                let _ = req.reply.send(true);
                continue;
            }
            if gpu.as_ref().is_some_and(|g| g.check().is_err()) {
                state.abort_all();
                gpu = None;
            }
            if gpu.is_none() {
                match Gpu::new() {
                    Ok(g) => {
                        report().adapter = g.label.clone();
                        gpu = Some(g);
                    }
                    Err(e) => {
                        log_error(e);
                        continue;
                    }
                }
            }
            if let Some(g) = &gpu {
                if let Err(e) = state.submit(g, req) {
                    log_error(e);
                }
                last_use = frame_time;
            }
        }
        if let Some(g) = &gpu {
            state.poll(g);
            if let Err(e) = state.render(g, frame_time) {
                log_error(e);
                state.abort_all();
                gpu = None;
                continue;
            }
            if state.active.is_empty() && state.pending.is_empty() && state.cache.is_empty() && last_use.elapsed() > Duration::from_secs(20) {
                gpu = None;
            }
        }
    }
}
