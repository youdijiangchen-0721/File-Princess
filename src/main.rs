#![windows_subsystem = "windows"]
use std::{
    ptr::{null, null_mut},
    sync::{Arc, Mutex, mpsc},
    thread,
    time::{Duration, Instant},
};
use windows_sys::{
    Win32::{
        Foundation::*,
        Media::{timeBeginPeriod, timeEndPeriod},
        System::{LibraryLoader::GetModuleHandleW, Threading::CreateMutexW},
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    w,
};
mod animation;
mod assets;
mod desktop;
mod overlay;
mod tray;
mod watcher;
use animation::{Job, Player, State};
use desktop::{Item, Snapshot};
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn fake(x: f32, y: f32, z: f32) -> Item {
    Item {
        icon: RECT {
            left: (x - z / 2.) as _,
            top: (y - z / 2.) as _,
            right: (x + z / 2.) as _,
            bottom: (y + z / 2.) as _,
        },
        ..Default::default()
    }
}
fn job(s: &Snapshot, mut files: Vec<Item>, demo: usize, w: f32, h: f32, size: f32) -> Job {
    let home = s
        .home
        .clone()
        .unwrap_or_else(|| fake(w * 0.22, h * 0.55, 80.));
    let bin = s
        .bin
        .as_ref()
        .map(Item::pos)
        .unwrap_or([w * 0.88, h * 0.75]);
    let size = if size > 0. {
        size
    } else {
        home.size().clamp(64., 96.)
    };
    let dpi = unsafe { GetDpiForSystem() }.max(96);
    let mut examples = s
        .files
        .values()
        .filter(|i| i.image.is_some() && i.path != home.path)
        .cycle();
    for i in 0..demo {
        let source = examples.next();
        let mut f = fake(
            w * (0.32 + 0.072 * i as f32),
            h * (0.42 + 0.23 * (i % 2) as f32),
            source.map_or(size * 0.8, Item::size),
        );
        if let Some(item) = source {
            f.image = item.image.clone();
            f.name = item.name.clone();
            let dx = (f.pos()[0] - item.pos()[0]).round() as i32;
            let dy = f.icon.bottom - item.icon.bottom;
            f.label = RECT {
                left: item.label.left + dx,
                right: item.label.right + dx,
                top: item.label.top + dy,
                bottom: item.label.bottom + dy,
            };
        }
        if f.name.is_empty() {
            f.name = format!("模拟文件 {}.txt", i + 1);
        }
        files.push(f);
    }
    // Rasterize once per queued item; no GDI work in the frame loop.
    for f in &mut files {
        if f.label.right <= f.label.left || f.label.bottom <= f.label.top {
            let half = (42 * dpi / 96) as i32;
            let cx = f.pos()[0] as i32;
            f.label = RECT {
                left: cx - half,
                right: cx + half,
                top: f.icon.bottom + 1,
                bottom: f.icon.bottom + 1 + (36 * dpi / 96) as i32,
            };
        }
        let r = f.label;
        f.caption =
            overlay::caption(&f.name, r.right - r.left, r.bottom - r.top, dpi).map(Arc::new);
    }
    Job {
        home,
        bin,
        files,
        width: w,
        height: h,
        size,
    }
}
// Modal dialogs may dispatch the wake message themselves. Always inspect
// the channel when control returns to the outer loop, even after WM_COMMAND.
fn drain_deletions(rx: &mpsc::Receiver<Vec<Item>>, mut enqueue: impl FnMut(Vec<Item>)) {
    for files in rx.try_iter() {
        enqueue(files);
    }
}
fn main() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_APARTMENTTHREADED,
        );
        match std::env::args().nth(1).as_deref() {
            Some("--export") => return assets::export().unwrap(),
            Some("--diagnose") => return diagnose(),
            _ => {}
        }
        let name = w!("GlassPet.8659C117.Owner");
        let mutex = CreateMutexW(null_mut(), 0, w!("Local\\GlassPet.8659C117"));
        if mutex.is_null() {
            return;
        }
        if GetLastError() == ERROR_ALREADY_EXISTS {
            for _ in 0..20 {
                let h = FindWindowW(name, name);
                if !h.is_null() {
                    PostMessageW(h, WM_APP + 2, 0, 0);
                    break;
                }
                thread::sleep(Duration::from_millis(25));
            }
            CloseHandle(mutex);
            return;
        }
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(tray::proc),
            hInstance: instance,
            lpszClassName: name,
            ..Default::default()
        };
        RegisterClassW(&wc);
        let create = |style, title| {
            CreateWindowExW(
                style,
                name,
                title,
                WS_POPUP,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                instance,
                null(),
            )
        };
        let owner = create(WS_EX_TOOLWINDOW, name);
        let overlay = create(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            null(),
        );
        if owner.is_null() || overlay.is_null() {
            return tray::report("无法创建窗口");
        }
        let taskbar = RegisterWindowMessageW(w!("TaskbarCreated"));
        tray::notify(owner, true);
        let mut art = assets::Art::load(&assets::dir());
        desktop::recover_icon();
        let mut away = None;
        let mut player = Player::default();
        let (tx, rx) = mpsc::channel();
        let cache = watcher::start(owner as _, tx);
        watcher::hooks(owner);
        watcher::clipboard();
        RegisterHotKey(owner, 1, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, 84);
        let mut dib = None;
        let mut last = Instant::now();
        let mut m = MSG::default();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            let mut idle = player.state == State::Idle;
            let width = GetSystemMetrics(SM_CXSCREEN);
            let height = GetSystemMetrics(SM_CYSCREEN);
            let size = art.size;
            let make = |files: Vec<Item>, n| {
                let snapshot = cache.lock().unwrap().clone();
                let fresh = if files.is_empty() {
                    desktop::scan(&snapshot)
                } else {
                    None
                };
                job(
                    fresh.as_ref().unwrap_or(&snapshot),
                    files,
                    n,
                    width as _,
                    height as _,
                    size,
                )
            };
            if m.message == taskbar && m.hwnd == owner {
                tray::notify(owner, true);
            } else if m.message == WM_CLIPBOARDUPDATE {
                watcher::clipboard()
            } else if m.message == WM_HOTKEY || m.message == WM_APP + 2 || m.message == WM_COMMAND {
                let cmd = match m.message {
                    WM_HOTKEY => 2,
                    WM_COMMAND => m.wParam,
                    _ => 4,
                };
                match cmd {
                    1 => match desktop::shortcut() {
                        Ok(()) => tray::report("桌面快捷方式已更新"),
                        Err(e) => tray::report(&e.to_string()),
                    },
                    2 => player.push(make(vec![], 1)),
                    3 => player.push(make(vec![], 7)),
                    4 => player.push(make(vec![], 0)),
                    5 => match assets::export() {
                        Ok(()) => {
                            art = assets::Art::load(&assets::dir());
                            tray::report("已补齐模板，已有文件保持不变")
                        }
                        Err(e) => tray::report(&e.to_string()),
                    },
                    6 => {
                        let _ = std::process::Command::new("explorer.exe")
                            .arg(assets::dir())
                            .spawn();
                    }
                    7 => break,
                    _ => {}
                }
            } else if m.message == WM_TIMER && m.hwnd == owner && m.wParam == 1 && !idle {
                let now = Instant::now();
                player.tick((now - last).as_secs_f32().min(0.06));
                last = now;
                if player.state == State::Idle {
                    KillTimer(owner, 1);
                    timeEndPeriod(1);
                    drop(away.take());
                    ShowWindow(overlay, SW_HIDE);
                    dib = None;
                    idle = true;
                } else if let Some(d) = &mut dib {
                    render(d, &player, &art);
                    d.present(overlay);
                }
            } else {
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
            drain_deletions(&rx, |files| player.push(make(files, 0)));
            if idle && player.state != State::Idle {
                dib = overlay::Dib::new(width, height);
                if dib.is_some() {
                    away = desktop::AwayIcon::hide(player.home_path());
                }
                last = Instant::now();
                timeBeginPeriod(1);
                SetTimer(owner, 1, 16, None);
            }
        }
        if player.state != State::Idle {
            timeEndPeriod(1);
        }
        drop(away);
        tray::notify(owner, false);
        UnregisterHotKey(owner, 1);
        DestroyWindow(overlay);
        DestroyWindow(owner);
        CloseHandle(mutex);
    }
}
fn render(d: &mut overlay::Dib, player: &Player, art: &assets::Art) {
    let (w, h) = (d.w, d.h);
    d.bytes().fill(0);
    let bytes = d.bytes();
    let mut p = tiny_skia::PixmapMut::from_bytes(bytes, w as _, h as _).unwrap();
    player.draw(&mut p, art);
}

fn diagnose() {
    let s = desktop::scan(&Default::default()).unwrap_or_default();
    std::fs::write(
        "diagnostic.log",
        format!(
            "count={} files={} exist={} icons={} labels={} bin={} home={} origin={:?}",
            unsafe {
                SendMessageW(
                    desktop::list(),
                    windows_sys::Win32::UI::Controls::LVM_GETITEMCOUNT,
                    0,
                    0,
                )
            },
            s.files.len(),
            s.files
                .values()
                .filter(|v| std::path::Path::new(&v.path).exists())
                .count(),
            s.files.values().filter(|v| v.image.is_some()).count(),
            s.files
                .values()
                .filter(|f| f.label.bottom > f.label.top
                    && f.label.right > f.label.left
                    && !f.name.is_empty())
                .count(),
            s.bin.is_some(),
            s.home.is_some(),
            s.home.as_ref().map(Item::pos)
        ),
    )
    .unwrap();
}

#[test]
fn render_entire_show() {
    let art = assets::Art::load(&assets::dir());
    let mut player = Player::default();
    let mut dib = unsafe { overlay::Dib::new(640, 480).unwrap() };
    let mut s = Snapshot::default();
    let mut sample = fake(100., 100., 48.);
    sample.image = Some(Arc::new(art.get("open", 0.).0.clone()));
    s.files.insert("sample".into(), sample);
    for count in [1, 7, 0] {
        player.push(job(&s, vec![], count, 640., 480., 64.));
    }
    for _ in 0..1500 {
        render(&mut dib, &player, &art);
        if !matches!(player.state, State::RunOffScreen | State::Pause) {
            assert!(dib.bytes().iter().any(|b| *b != 0));
        }
        player.tick(1. / 30.);
        if player.state == State::Idle {
            return;
        }
    }
    panic!("show did not finish");
}

#[test]
#[ignore = "optional MP4 preview requires ffmpeg"]
fn preview_intro() {
    preview_show("intro");
}
#[test]
#[ignore = "optional MP4 preview requires ffmpeg"]
fn preview_stack() {
    preview_show("stack");
}
#[cfg(test)]
#[test]
#[ignore = "optional MP4 preview requires ffmpeg"]
fn preview_return() {
    preview_show("return");
}
#[cfg(test)]
#[test]
#[ignore = "optional MP4 preview requires ffmpeg"]
fn preview_circus() {
    preview_show("circus");
}
#[cfg(test)]
fn preview_show(name: &str) {
    let stack = name == "stack";
    let ending = name == "return";
    let circus = name == "circus";
    use std::{
        io::Write,
        process::{Command, Stdio},
    };
    let mut enc = Command::new("ffmpeg")
        .args([
            "-loglevel",
            "error",
            "-y",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "bgra",
            "-s",
            "896x504",
            "-r",
            "60",
            "-i",
            "-",
            "-c:v",
            "libx264",
            "-crf",
            "16",
            "-pix_fmt",
            "yuv420p",
            "-movflags",
            "+faststart",
            if circus {
                "circus.mp4"
            } else if ending {
                "return.mp4"
            } else if stack {
                "stack.mp4"
            } else {
                "intro.mp4"
            },
        ])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let mut pipe = enc.stdin.take().unwrap();
    let art = assets::Art::load(&assets::dir());
    let mut show = Player::default();
    if stack {
        use windows_sys::Win32::UI::Shell::*;
        let mut items = vec![];
        for (n, name) in [
            "日记.txt",
            "地图.png",
            "音乐.mp3",
            "照片.jpg",
            "备份.zip",
            "简报.pdf",
            "计划.docx",
        ]
        .iter()
        .enumerate()
        {
            let mut f = fake(
                186. + 86. * n as f32,
                if n % 2 == 0 { 397. } else { 324. },
                46.,
            );
            f.name = name.to_string();
            unsafe {
                let mut info = SHFILEINFOW::default();
                if SHGetFileInfoW(
                    wide(name).as_ptr(),
                    128,
                    &mut info,
                    size_of::<SHFILEINFOW>() as _,
                    SHGFI_USEFILEATTRIBUTES | SHGFI_ICON | SHGFI_LARGEICON,
                ) != 0
                {
                    f.image = overlay::Dib::icon(info.hIcon).map(Arc::new);
                    DestroyIcon(info.hIcon);
                }
            }
            items.push(f);
        }
        let s = Snapshot {
            home: Some(fake(66., 215., 56.)),
            bin: Some(fake(72., 388., 64.)),
            ..Default::default()
        };
        show.push(job(&s, items, 0, 896., 504., 120.));
        while show.state != State::Run {
            show.tick(1. / 60.);
        }
    } else if circus {
        show.push(Job {
            home: fake(220., 232., 124.),
            width: 896.,
            height: 504.,
            size: 182.,
            ..Default::default()
        });
    } else if !ending {
        show.push(Job {
            home: fake(206., 216., 186.),
            files: vec![fake(1400., 340., 72.)],
            width: 896.,
            height: 504.,
            size: 248.,
            bin: [830., 130.],
        });
    }
    if ending {
        show.push(Job {
            home: fake(448., 252., 220.),
            files: vec![fake(565., 355., 60.)],
            width: 896.,
            height: 504.,
            size: 140.,
            bin: [750., 355.],
        });
        while show.state != State::RunOffScreen {
            show.tick(1. / 60.);
        }
    }
    let mut d = unsafe { overlay::Dib::new(896, 504).unwrap() };
    let mut bg = tiny_skia::Pixmap::new(896, 504).unwrap();
    for (i, v) in bg.data_mut().chunks_exact_mut(4).enumerate() {
        let x = (i % 896) as f32 / 896.;
        let y = (i / 896) as f32 / 504.;
        let light = 1. - (x - 0.6).hypot(y - 0.6);
        v.copy_from_slice(&[
            (43. + 62. * light) as u8,
            (20. + 32. * light) as u8,
            (21. + 33. * light) as u8,
            255,
        ]);
    }
    for k in 1..88 {
        assets::dot(
            &mut bg.as_mut(),
            ((k * 137) % 896) as f32,
            ((k * k * 29) % 504) as f32,
            0.5 + (k % 3) as f32 * 0.37,
            [255, 214, 193, 112],
        );
    }
    if stack {
        unsafe {
            use windows_sys::Win32::UI::Shell::*;
            let mut info = SHSTOCKICONINFO::default();
            info.cbSize = size_of::<SHSTOCKICONINFO>() as u32;
            if SHGetStockIconInfo(SIID_RECYCLER, SHGSI_ICON, &mut info) >= 0 {
                if let Some(icon) = overlay::Dib::icon(info.hIcon) {
                    bg.draw_pixmap(
                        40,
                        350,
                        icon.as_ref(),
                        &Default::default(),
                        tiny_skia::Transform::identity(),
                        None,
                    );
                }
                DestroyIcon(info.hIcon);
            }
        }
        let bin = overlay::caption("回收站", 74, 23, 120).unwrap();
        bg.draw_pixmap(
            32,
            405,
            bin.as_ref(),
            &Default::default(),
            tiny_skia::Transform::identity(),
            None,
        );
    }
    while show.state != State::Idle
        && if ending || circus {
            true
        } else if stack {
            show.state != State::RunOffScreen
        } else {
            show.state != State::Pickup
        }
    {
        d.bytes().copy_from_slice(bg.data());
        show.draw(
            &mut tiny_skia::PixmapMut::from_bytes(d.bytes(), 896, 504).unwrap(),
            &art,
        );
        pipe.write_all(d.bytes()).unwrap();
        show.tick(1. / 60.);
    }
    if ending || circus {
        for _ in 0..30 {
            pipe.write_all(d.bytes()).unwrap();
        }
    }
    drop(pipe);
    assert!(enc.wait().unwrap().success());
}

#[test]
fn label_rendering() {
    let mut sample = tiny_skia::Pixmap::new(480, 132).unwrap();
    sample.fill(tiny_skia::Color::from_rgba8(46, 54, 86, 255));
    for (i, name) in ["旅行照片", "项目计划与会议纪要.docx", "A & B.txt"]
        .iter()
        .enumerate()
    {
        let text = overlay::caption(name, 120, 52, 144).unwrap();
        assert!(text.data().chunks_exact(4).any(|p| p[0] > 160));
        assert!(
            text.data()
                .chunks_exact(4)
                .all(|p| p[0] <= p[3] && p[1] == p[0] && p[2] == p[0])
        );
        assert!(text.data().chunks_exact(4).any(|p| p[0] == 0 && p[3] > 0));
        let x = 80 + 160 * i as i32;
        sample.draw_pixmap(
            x - 63,
            60,
            text.as_ref(),
            &Default::default(),
            tiny_skia::Transform::identity(),
            None,
        );
    }
    assert!(overlay::caption("", 120, 52, 144).is_none());
    sample.save_png("target/label-test.png").unwrap();
}

#[test]
#[ignore = "read-only Explorer integration check"]
fn label_snapshot() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = windows::Win32::System::Com::CoInitializeEx(
            None,
            windows::Win32::System::Com::COINIT_APARTMENTTHREADED,
        );
    }
    let snapshot = desktop::scan(&Snapshot::default()).unwrap();
    let dpi = unsafe { GetDpiForSystem() };
    let mut sizes = std::collections::BTreeMap::new();
    let mut ok = 0;
    for f in snapshot.files.values() {
        let r = f.label;
        let w = r.right - r.left;
        let h = r.bottom - r.top;
        *sizes
            .entry((
                f.icon.right - f.icon.left,
                f.icon.bottom - f.icon.top,
                r.top - f.icon.bottom,
                h,
            ))
            .or_insert(0) += 1;
        if overlay::caption(&f.name, w, h, dpi)
            .is_some_and(|p| p.data().chunks_exact(4).any(|v| v[0] > 0))
        {
            ok += 1;
        }
    }
    eprintln!(
        "dpi={dpi} labels={ok}/{} sizes={sizes:?}",
        snapshot.files.len()
    );
    assert_eq!(ok, snapshot.files.len());
}

#[test]
fn pending_deletions_need_no_second_wakeup() {
    let (tx, rx) = mpsc::channel();
    let mut player = Player::default();
    for x in [100., 200.] {
        tx.send(vec![fake(x, 100., 48.)]).unwrap();
    }
    // No wakeup left in the message queue after a nested modal loop.
    let mut seen = Vec::new();
    for _ in 0..2 {
        drain_deletions(&rx, |files| {
            seen.push(files[0].pos()[0]);
            player.push(job(&Snapshot::default(), files, 0, 640., 480., 64.));
        });
    }
    assert_eq!(seen, [100., 200.]);
    assert!(player.state != State::Idle);
}
