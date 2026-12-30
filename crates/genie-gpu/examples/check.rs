//! Animate only this demo window. Exit code 0 requires real D3D11 pipeline counters.
#[cfg(not(windows))]
fn main() {
    eprintln!("Run this check on a local Windows desktop.");
    std::process::exit(2);
}

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    // Set before creating any worker thread.
    std::env::set_var("GENIE_GPU_VERIFY", "1");
    println!("Genie GPU check  |  A test window will shrink and return twice.");
    match demo::run() {
        Ok(()) => {
            println!("PASS  |  Hardware shader execution confirmed for all four animations.");
            std::process::ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("FAIL  |  {e}\n{:#?}", genie_gpu::diagnostics());
            std::process::ExitCode::FAILURE
        }
    }
}

#[cfg(windows)]
mod demo {
    use genie_gpu::{diagnostics, forget, play, play_restore_with, try_snapshot, warm_up, PxRect};
    use std::time::{Duration, Instant};
    use windows::{
        core::{w, Result as WinResult},
        Win32::{
            Foundation::{HWND, RECT},
            System::LibraryLoader::GetModuleHandleW,
            UI::{HiDpi::*, WindowsAndMessaging::*},
        },
    };

    fn show(h: isize) {
        unsafe {
            let _ = ShowWindowAsync(HWND(h as *mut _), SW_SHOWNOACTIVATE);
        }
    }

    fn exercise(h: isize, icons: [PxRect; 2]) -> Result<(), String> {
        if !warm_up() {
            return Err("Could not initialize hardware Direct3D 11".into());
        }
        let base = diagnostics();
        println!("Adapter  |  {}", base.adapter);
        std::thread::sleep(Duration::from_millis(600));
        let mut expected = base.completed;
        for icon in icons {
            if !try_snapshot(h, 1.) {
                return Err("Could not capture the test window".into());
            }
            for reverse in [false, true] {
                let before = diagnostics();
                let started = if reverse { play_restore_with(h, icon, 1., Some(show)) } else { play(h, icon, 1., true) };
                if !started {
                    return Err("Overlay did not start".into());
                }
                if !reverse {
                    unsafe {
                        let _ = ShowWindowAsync(HWND(h as *mut _), SW_HIDE);
                    }
                }
                expected += 1;
                let start = Instant::now();
                while diagnostics().completed < expected {
                    if start.elapsed() > Duration::from_secs(4) {
                        return Err("Overlay did not finish".into());
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
                let after = diagnostics();
                let count = after.frames - before.frames;
                if count < 3
                    || after.verified_draws != before.verified_draws + 1
                    || after.pixel_invocations <= before.pixel_invocations
                    || after.vertex_invocations <= before.vertex_invocations
                    || !after.last_error.is_empty()
                {
                    return Err("Missing frames or hardware pipeline evidence".into());
                }
                println!("{}  |  {count} frames presented", if reverse { "Restore " } else { "Minimize" });
                std::thread::sleep(Duration::from_millis(220));
            }
        }
        forget(h);
        Ok(())
    }

    fn make_window() -> WinResult<(HWND, [PxRect; 2])> {
        unsafe {
            SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)?;
            let mut area = RECT::default();
            SystemParametersInfoW(SPI_GETWORKAREA, 0, Some((&mut area as *mut RECT).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0))?;
            let (width, height) = (area.right - area.left, area.bottom - area.top);
            let (w, h) = ((width * 3 / 5).min(900), (height / 2).min(540));
            let inst = GetModuleHandleW(None)?;
            let window = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                w!("STATIC"),
                w!("Genie GPU check"),
                WS_OVERLAPPEDWINDOW | WS_VISIBLE | WINDOW_STYLE(0x201),
                area.left + (width - w) / 2,
                area.top + (height - h) / 2,
                w,
                h,
                None,
                None,
                Some(inst.into()),
                None,
            )?;
            // Stripes make repeated rows, seams, and clipping obvious to the eye.
            for n in 0..9 {
                let style = if n % 2 == 0 { 4 } else { 5 };
                CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    w!("STATIC"),
                    w!(""),
                    WS_CHILD | WS_VISIBLE | WINDOW_STYLE(style),
                    w / 12 + n * (w / 11),
                    h / 5,
                    w / 18,
                    h / 7,
                    Some(window),
                    None,
                    Some(inst.into()),
                    None,
                )?;
            }
            let bottom = PxRect { x: area.left + width / 4, y: area.bottom - 58, w: 44, h: 44 };
            let side = PxRect { x: area.right - 58, y: area.top + height / 2, w: 44, h: 44 };
            Ok((window, [bottom, side]))
        }
    }

    pub fn run() -> Result<(), String> {
        let (window, icons) = make_window().map_err(|e| e.to_string())?;
        let h = window.0 as isize;
        let task = std::thread::spawn(move || exercise(h, icons));
        unsafe {
            while !task.is_finished() {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                if !IsWindow(Some(window)).as_bool() {
                    return Err("Window closed".into());
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            let _ = DestroyWindow(window);
        }
        task.join().map_err(|_| "Check thread exited".to_owned())?
    }
}
