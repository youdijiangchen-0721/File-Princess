use crate::*;
use desktop::{Item, Snapshot};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering::Relaxed},
};
use windows_sys::Win32::{
    Security::{Authorization::*, *},
    Storage::FileSystem::*,
    System::{DataExchange::*, Memory::*, SystemInformation::GetTickCount64, Threading::*},
    UI::{Accessibility::*, Shell::DragQueryFileW},
};
static CACHE: std::sync::OnceLock<Shared> = std::sync::OnceLock::new();
type Click = Option<(Instant, String)>;
static HIT: Mutex<Click> = Mutex::new(None);
fn take_hit(hit: &mut Click, key: &str) -> bool {
    if hit
        .as_ref()
        .is_some_and(|(t, _)| t.elapsed() >= Duration::from_secs(5))
    {
        *hit = None;
    }
    if hit.as_ref().is_some_and(|(_, k)| k == key) {
        *hit = None;
        return true;
    }
    false
}
static DRAG: AtomicU64 = AtomicU64::new(0);
static SHIFT_DEL: AtomicU64 = AtomicU64::new(0);
static MENU: AtomicU64 = AtomicU64::new(0);
static RIGHT: AtomicU64 = AtomicU64::new(0);
static DIALOG: AtomicU64 = AtomicU64::new(0);
static CUT: Mutex<Option<(Instant, HashSet<String>)>> = Mutex::new(None);
fn now() -> u64 {
    unsafe { GetTickCount64() }
}
fn recent(a: &AtomicU64, ms: u64) -> bool {
    let t = a.load(Relaxed);
    t != 0 && now().saturating_sub(t) < ms
}
fn desktop_focus() -> bool {
    unsafe {
        let l = desktop::list();
        !l.is_null() && GetAncestor(l, GA_ROOT) == GetForegroundWindow()
    }
}
fn shift() -> bool {
    unsafe { GetAsyncKeyState(VK_SHIFT as i32) < 0 }
}
unsafe extern "system" fn key(n: i32, w: usize, l: isize) -> isize {
    unsafe {
        if n == 0
            && w == WM_KEYDOWN as usize
            && (*(l as *const KBDLLHOOKSTRUCT)).vkCode == VK_DELETE as u32
            && shift()
            && desktop_focus()
        {
            SHIFT_DEL.store(now(), Relaxed)
        }
        CallNextHookEx(null_mut(), n, w, l)
    }
}
thread_local! {static DOWN:std::cell::Cell<Option<POINT>>=const{std::cell::Cell::new(None)};}
unsafe extern "system" fn mouse(n: i32, w: usize, l: isize) -> isize {
    unsafe {
        if n == 0 {
            let p = (*(l as *const MSLLHOOKSTRUCT)).pt;
            match w as u32 {
                WM_RBUTTONDOWN | WM_LBUTTONDOWN => {
                    if w as u32 == WM_LBUTTONDOWN && recent(&RIGHT, 30000) && shift() {
                        MENU.store(now(), Relaxed);
                    }
                    if WindowFromPoint(p) == desktop::list() {
                        let hit = CACHE.get().and_then(|c| c.try_lock().ok()).and_then(|s| {
                            s.files
                                .iter()
                                .find(|(_, item)| {
                                    let r = item.bounds;
                                    p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom
                                })
                                .map(|(k, _)| k.clone())
                        });
                        if hit.is_some() {
                            DOWN.set(Some(p));
                        }
                        if w as u32 == WM_RBUTTONDOWN {
                            RIGHT.store(now(), Relaxed);
                        }
                        *HIT.lock().unwrap() = hit.map(|k| (Instant::now(), k));
                    }
                }
                WM_MOUSEMOVE => {
                    if let Some(a) = DOWN.get() {
                        if (a.x - p.x).abs().max((a.y - p.y).abs()) > 5 {
                            DRAG.store(now() + 30000, Relaxed);
                        }
                    }
                }
                WM_LBUTTONUP | WM_RBUTTONUP => {
                    DOWN.set(None);
                    if DRAG.load(Relaxed) > now() {
                        DRAG.store(now(), Relaxed)
                    }
                }

                _ => {}
            }
        }
        CallNextHookEx(null_mut(), n, w, l)
    }
}
unsafe extern "system" fn event(_: HWINEVENTHOOK, e: u32, h: HWND, _: i32, _: i32, _: u32, _: u32) {
    unsafe {
        match e {
            EVENT_SYSTEM_DRAGDROPSTART => DRAG.store(now() + 30000, Relaxed),
            EVENT_SYSTEM_DRAGDROPEND => DRAG.store(now(), Relaxed),
            EVENT_SYSTEM_MENUPOPUPEND | EVENT_SYSTEM_MENUEND
                if recent(&RIGHT, 30000) && shift() =>
            {
                MENU.store(now(), Relaxed)
            }
            EVENT_SYSTEM_DIALOGSTART | EVENT_SYSTEM_DIALOGEND
                if recent(&SHIFT_DEL, 5000) || recent(&MENU, 5000) || recent(&DIALOG, 90000) =>
            {
                let mut pid = 0;
                let mut explorer = 0;
                GetWindowThreadProcessId(h, &mut pid);
                GetWindowThreadProcessId(desktop::list(), &mut explorer);
                if pid == explorer && pid != 0 {
                    DIALOG.store(now(), Relaxed)
                }
            }
            _ => {}
        }
    }
}
pub fn hooks(hw: HWND) {
    unsafe {
        let module = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(null());
        SetWindowsHookExW(WH_KEYBOARD_LL, Some(key), module, 0);
        SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), module, 0);
        for (a, b) in [
            (EVENT_SYSTEM_DRAGDROPSTART, EVENT_SYSTEM_DRAGDROPEND),
            (EVENT_SYSTEM_MENUSTART, EVENT_SYSTEM_MENUPOPUPEND),
            (EVENT_SYSTEM_DIALOGSTART, EVENT_SYSTEM_DIALOGEND),
        ] {
            SetWinEventHook(
                a,
                b,
                null_mut(),
                Some(event),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            );
        }
        AddClipboardFormatListener(hw);
    }
}
pub fn clipboard() {
    unsafe {
        if OpenClipboard(null_mut()) == 0 {
            return;
        }
        // Keep a brief grace period when Explorer clears the clipboard after a move.
        if let Some((t, _)) = CUT.lock().unwrap().as_mut() {
            *t = Instant::now() + Duration::from_secs(2);
        }
        let h = GetClipboardData(RegisterClipboardFormatW(w!("Preferred DropEffect")));
        let files = GetClipboardData(15);
        if !h.is_null() && !files.is_null() && GlobalSize(h) >= 4 {
            let p = GlobalLock(h).cast::<u32>();
            if !p.is_null() {
                let moving = *p == 2;
                GlobalUnlock(h);
                if moving {
                    let mut paths = HashSet::new();
                    for i in 0..DragQueryFileW(files, u32::MAX, null_mut(), 0) {
                        let count = DragQueryFileW(files, i, null_mut(), 0);
                        let mut buf = vec![0u16; count as usize + 1];
                        let len = DragQueryFileW(files, i, buf.as_mut_ptr(), count + 1);
                        paths.insert(String::from_utf16_lossy(&buf[..len as usize]).to_lowercase());
                    }
                    *CUT.lock().unwrap() = Some((Instant::now() + Duration::from_secs(300), paths));
                }
            }
        }
        CloseClipboard();
    }
}
fn sid() -> Option<String> {
    unsafe {
        let mut token = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return None;
        }
        let mut buf = [0usize; 128];
        let ok = GetTokenInformation(
            token,
            TokenUser,
            buf.as_mut_ptr().cast(),
            size_of_val(&buf) as _,
            &mut 0,
        );
        CloseHandle(token);
        let mut s = null_mut();
        if ok == 0
            || ConvertSidToStringSidW((*(buf.as_ptr().cast::<TOKEN_USER>())).User.Sid, &mut s) == 0
        {
            return None;
        }
        let mut n = 0;
        while *s.add(n) != 0 {
            n += 1
        }
        let id = String::from_utf16_lossy(std::slice::from_raw_parts(s, n));
        LocalFree(s.cast());
        Some(id)
    }
}
fn original(b: &[u8]) -> Option<String> {
    let v = u64::from_le_bytes(b.get(..8)?.try_into().ok()?);
    let data = match v {
        1 => b.get(24..)?,
        2 => {
            let n = u32::from_le_bytes(b.get(24..28)?.try_into().ok()?) as usize;
            b.get(28..28 + n * 2)?
        }
        _ => return None,
    };
    let u: Vec<_> = data
        .chunks_exact(2)
        .map(|s| u16::from_le_bytes([s[0], s[1]]))
        .take_while(|&c| c != 0)
        .collect();
    if u.is_empty() {
        None
    } else {
        String::from_utf16(&u).ok()
    }
}
enum Change {
    Gone(String, bool, bool),
    Proof(String),
}
fn watch(dir: PathBuf, bin: bool, tx: mpsc::Sender<Change>) {
    thread::spawn(move || unsafe {
        loop {
            let h = CreateFileW(
                wide(&dir.to_string_lossy()).as_ptr(),
                FILE_LIST_DIRECTORY,
                7,
                null(),
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS,
                null_mut(),
            );
            if h != INVALID_HANDLE_VALUE {
                let mut buf = [0u32; 16384];
                let mut len = 0;
                while ReadDirectoryChangesW(
                    h,
                    buf.as_mut_ptr().cast(),
                    65536,
                    0,
                    FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME,
                    &mut len,
                    null_mut(),
                    None,
                ) != 0
                {
                    let mut offset = 0;
                    while offset + 12 <= len as usize {
                        let f = &*buf
                            .as_ptr()
                            .cast::<u8>()
                            .add(offset)
                            .cast::<FILE_NOTIFY_INFORMATION>();
                        let name = String::from_utf16_lossy(std::slice::from_raw_parts(
                            f.FileName.as_ptr(),
                            f.FileNameLength as usize / 2,
                        ));
                        let path = dir.join(&name);
                        if bin
                            && name.starts_with("$I")
                            && matches!(f.Action, FILE_ACTION_ADDED | FILE_ACTION_RENAMED_NEW_NAME)
                        {
                            for _ in 0..8 {
                                if let Some(p) =
                                    std::fs::read(&path).ok().and_then(|b| original(&b))
                                {
                                    let _ = tx.send(Change::Proof(p.to_lowercase()));
                                    break;
                                }
                                thread::sleep(Duration::from_millis(15));
                            }
                        } else if !bin && f.Action == FILE_ACTION_REMOVED {
                            let key = path.to_string_lossy().to_lowercase();
                            let cut = CUT
                                .lock()
                                .unwrap()
                                .as_ref()
                                .is_some_and(|(t, s)| Instant::now() < *t && s.contains(&key));
                            let _ = tx.send(Change::Gone(
                                key,
                                cut || recent(&DRAG, 800),
                                recent(&SHIFT_DEL, 4000)
                                    || recent(&MENU, 4000)
                                    || recent(&DIALOG, 5000),
                            ));
                        }
                        if f.NextEntryOffset == 0 {
                            break;
                        }
                        offset += f.NextEntryOffset as usize;
                    }
                }
                CloseHandle(h);
            }
            thread::sleep(Duration::from_secs(3))
        }
    });
}
pub type Shared = Arc<Mutex<Snapshot>>;
pub fn start(hw: usize, out: mpsc::Sender<Vec<Item>>) -> Shared {
    let cache = Shared::default();
    let _ = CACHE.set(cache.clone());
    let copy = cache.clone();
    thread::spawn(move || {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(
                None,
                windows::Win32::System::Com::COINIT_APARTMENTTHREADED,
            );
        }
        let mut last = HashMap::new();
        loop {
            let old = copy.lock().unwrap().clone();
            if let Some(mut s) = desktop::scan(&old) {
                for k in s.files.keys() {
                    last.insert(k.clone(), Instant::now());
                }
                last.retain(|_, t| t.elapsed().as_secs() < 5);
                for (k, item) in old.files {
                    if last.contains_key(&k) {
                        s.files.entry(k).or_insert(item);
                    }
                }
                *copy.lock().unwrap() = s;
            }
            thread::sleep(Duration::from_millis(450));
        }
    });
    let (tx, rx) = mpsc::channel();
    let mut bins = HashSet::new();
    for root in desktop::roots() {
        if let Some(id) = sid() {
            if let Some(drive) = root.ancestors().last() {
                bins.insert(drive.join("$Recycle.Bin").join(id));
            }
        }
        watch(root, false, tx.clone());
    }
    for b in bins {
        watch(b, true, tx.clone());
    }
    let copy = cache.clone();
    thread::spawn(move || aggregate(hw, copy, rx, out));
    cache
}
fn aggregate(hw: usize, copy: Shared, rx: mpsc::Receiver<Change>, out: mpsc::Sender<Vec<Item>>) {
    // Keep unmatched notifications across batches. Once paired, a proof cannot expire.
    let mut late: HashMap<String, (Instant, Item)> = HashMap::new();
    let mut proofs: HashMap<String, Instant> = HashMap::new();
    while let Ok(first) = rx.recv() {
        let start = Instant::now();
        late.retain(|_, (t, _)| t.elapsed() < Duration::from_secs(3));
        proofs.retain(|_, t| t.elapsed() < Duration::from_secs(4));
        let mut batch: Vec<(String, Item, bool)> = Vec::new();
        let mut pending = HashMap::<String, usize>::new();
        let mut change = first;
        loop {
            match change {
                Change::Proof(k) => {
                    if let Some(index) = pending.remove(&k) {
                        batch[index].2 = true;
                    } else if let Some((t, item)) = late.remove(&k) {
                        if t.elapsed() < Duration::from_secs(3) {
                            batch.push((k, item, true));
                        }
                    } else {
                        proofs.insert(k, Instant::now());
                    }
                }
                Change::Gone(k, ignore, permanent) => {
                    late.remove(&k);
                    let proof = proofs
                        .remove(&k)
                        .is_some_and(|t| t.elapsed() < Duration::from_secs(4));
                    let hit = take_hit(&mut HIT.lock().unwrap(), &k);
                    if !ignore {
                        if let Some(i) = copy.lock().unwrap().files.get(&k).cloned() {
                            if !proof {
                                pending.insert(k.clone(), batch.len());
                            }
                            let ok = confirmed(proof, permanent, i.selected || hit);
                            batch.push((k, i, ok))
                        }
                    }
                }
            }
            let remaining = Duration::from_secs(1).saturating_sub(start.elapsed());
            if batch.is_empty() || remaining.is_zero() {
                break;
            }
            match rx.recv_timeout(remaining.min(Duration::from_millis(220))) {
                Ok(c) => change = c,
                Err(_) => break,
            }
        }
        let items: Vec<_> = batch
            .into_iter()
            .filter_map(|(k, i, ok)| {
                if !ok {
                    late.insert(k, (Instant::now(), i));
                    return None;
                }
                (!std::path::Path::new(&i.path).exists()).then_some(i)
            })
            .collect();
        if !items.is_empty() {
            let _ = out.send(items);
            if hw != 0 {
                unsafe {
                    PostMessageW(hw as HWND, WM_APP + 3, 0, 0);
                }
            }
        }
    }
}
fn confirmed(proof: bool, permanent: bool, selected: bool) -> bool {
    proof || permanent && selected
}
#[test]
fn metadata() {
    let mut b = vec![0; 28];
    b[0] = 2;
    let u = wide("C:\\桌面\\猫.txt");
    b[24] = u.len() as u8;
    for c in u {
        b.extend(c.to_le_bytes())
    }
    assert_eq!(original(&b).unwrap(), "C:\\桌面\\猫.txt");
    assert_eq!(original(&b[..30]), None);
    assert!(!confirmed(false, false, true));
    assert!(confirmed(false, true, true));
    assert!(confirmed(true, false, false));
}

#[test]
fn batch_guards_and_reordering() {
    let cache = Shared::default();
    let (tx, rx) = mpsc::channel();
    let (out, result) = mpsc::channel();
    for k in ["cut", "drag", "permanent", "unconfirmed", "early", "late"] {
        cache.lock().unwrap().files.insert(
            k.into(),
            Item {
                path: format!("missing-test-{k}"),
                name: k.into(),
                selected: true,
                ..Default::default()
            },
        );
    }
    let worker = thread::spawn(move || aggregate(0, cache, rx, out));
    for k in ["cut", "drag", "early"] {
        tx.send(Change::Proof(k.into())).unwrap();
    }
    for k in ["cut", "drag", "permanent", "unconfirmed", "early", "late"] {
        tx.send(Change::Gone(
            k.into(),
            matches!(k, "cut" | "drag"),
            k == "permanent",
        ))
        .unwrap();
    }
    let names = || {
        result
            .recv_timeout(Duration::from_secs(2))
            .unwrap()
            .into_iter()
            .map(|i| i.name)
            .collect::<Vec<_>>()
    };
    assert_eq!(names(), ["permanent", "early"]);
    tx.send(Change::Proof("late".into())).unwrap();
    drop(tx);
    assert_eq!(names(), ["late"]);
    worker.join().unwrap();
}

#[test]
fn click_expires_and_is_consumed_once() {
    let mut hit = Some((Instant::now() - Duration::from_secs(6), "old".into()));
    assert!(!take_hit(&mut hit, "old"));
    assert!(hit.is_none());
    hit = Some((Instant::now(), "fresh".into()));
    assert!(!take_hit(&mut hit, "other"));
    assert!(take_hit(&mut hit, "fresh"));
    assert!(!take_hit(&mut hit, "fresh"));
}

#[test]
fn sustained_notifications_flush_before_silence() {
    let cache = Shared::default();
    let (tx, rx) = mpsc::channel();
    let (out, result) = mpsc::channel();
    let copy = cache.clone();
    let worker = thread::spawn(move || aggregate(0, copy, rx, out));
    let mut received = Vec::new();
    let mut flushed = false;
    // Keep the stream active past the original four-second evidence lifetime.
    for n in 0..45 {
        let key = format!("missing-test-{n}");
        cache.lock().unwrap().files.insert(
            key.clone(),
            Item {
                path: key.clone(),
                name: n.to_string(),
                ..Default::default()
            },
        );
        if n % 2 == 0 {
            tx.send(Change::Proof(key.clone())).unwrap();
        }
        tx.send(Change::Gone(key.clone(), false, false)).unwrap();
        if n % 2 != 0 {
            tx.send(Change::Proof(key)).unwrap();
        }
        thread::sleep(Duration::from_millis(100));
        for batch in result.try_iter() {
            flushed = true;
            received.extend(batch.into_iter().map(|i| i.name));
        }
    }
    drop(tx);
    worker.join().unwrap();
    received.extend(result.into_iter().flatten().map(|i| i.name));
    assert!(flushed);
    assert_eq!(received, (0..45).map(|n| n.to_string()).collect::<Vec<_>>());
}
