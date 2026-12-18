use crate::*;
use std::{collections::HashMap, path::PathBuf, sync::Arc};
use windows::{
    Win32::{
        System::{Com::*, Variant::VARIANT},
        UI::Shell::*,
    },
    core::{HSTRING, Interface},
};
use windows_sys::Win32::{
    Graphics::Gdi::ClientToScreen,
    System::{Diagnostics::Debug::*, Memory::*, Threading::*},
    UI::{
        Controls::*,
        Shell::{SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGetFileInfoW},
    },
};
pub const LINK: &str = "文件搬运姬.lnk";
pub type Point = [f32; 2];
#[derive(Clone, Default)]
pub struct Item {
    pub name: String,
    pub path: String,
    pub icon: RECT,
    pub bounds: RECT,
    pub label: RECT,
    pub caption: Option<Arc<tiny_skia::Pixmap>>,
    pub image: Option<Arc<tiny_skia::Pixmap>>,
    pub selected: bool,
    pub(crate) link_match: Option<bool>,
    pub(crate) stamp: Option<FileStamp>,
}
impl Item {
    pub fn pos(&self) -> Point {
        let r = self.icon;
        [
            (r.left + r.right) as f32 / 2.,
            (r.top + r.bottom) as f32 / 2.,
        ]
    }
    pub fn size(&self) -> f32 {
        (self.icon.bottom - self.icon.top).max(1) as f32
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct FileStamp(std::time::SystemTime, std::time::SystemTime, u64);
fn refresh_item(item: &mut Item, old: Option<&Item>, exe: &std::path::Path) {
    let path = std::path::Path::new(&item.path);
    item.stamp = std::fs::metadata(path)
        .ok()
        .and_then(|m| Some(FileStamp(m.created().ok()?, m.modified().ok()?, m.len())));
    let cached = old.filter(|o| item.stamp.is_some() && o.stamp == item.stamp);
    item.image = cached
        .and_then(|o| o.image.clone())
        .or_else(|| extract(&item.path));
    if is_link(path) {
        item.link_match = cached
            .and_then(|o| o.link_match)
            .or_else(|| link_matches(path, exe));
    }
}
pub fn roots() -> Vec<PathBuf> {
    unsafe {
        [FOLDERID_Desktop, FOLDERID_PublicDesktop]
            .iter()
            .filter_map(|id| {
                let p = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
                let path = p.to_string().ok().map(PathBuf::from);
                CoTaskMemFree(Some(p.0.cast()));
                path
            })
            .collect()
    }
}
// Read the saved target without resolving, running, or rewriting desktop links.
fn link_matches(path: &std::path::Path, exe: &std::path::Path) -> Option<bool> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let file: IPersistFile = link.cast().ok()?;
        file.Load(&HSTRING::from(path.as_os_str()), STGM_READ)
            .ok()?;
        matches_target(&link, exe)
    }
}
fn matches_target(link: &IShellLinkW, exe: &std::path::Path) -> Option<bool> {
    unsafe {
        let mut buf = [0u16; 32768];
        link.GetPath(&mut buf, null_mut(), SLGP_RAWPATH.0 as u32)
            .ok()?;
        let end = buf.iter().position(|&v| v == 0)?;
        let target = String::from_utf16_lossy(&buf[..end]);
        Some(!target.is_empty() && target.to_lowercase() == exe.to_string_lossy().to_lowercase())
    }
}
fn is_link(p: &std::path::Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
}
fn existing_link(root: &std::path::Path, exe: &std::path::Path) -> Option<PathBuf> {
    std::fs::read_dir(root)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| is_link(p) && link_matches(p, exe) == Some(true))
        .min_by_key(|p| p.file_name() != Some(LINK.as_ref()))
}
pub fn shortcut() -> windows::core::Result<()> {
    unsafe {
        let raw = SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None)?;
        let root =
            <std::ffi::OsString as std::os::windows::ffi::OsStringExt>::from_wide(raw.as_wide());
        CoTaskMemFree(Some(raw.0.cast()));
        shortcut_in(&PathBuf::from(root), &std::env::current_exe()?)
    }
}
fn shortcut_in(root: &std::path::Path, exe: &std::path::Path) -> windows::core::Result<()> {
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let file: IPersistFile = link.cast()?;
        let icon = HSTRING::from(assets::ico()?.as_os_str());
        if let Some(dest) = existing_link(root, exe) {
            let name = HSTRING::from(dest.as_os_str());
            file.Load(&name, STGM_READWRITE)?;
            if matches_target(&link, exe) != Some(true) {
                return Err(windows::core::Error::from_hresult(
                    windows::core::HRESULT::from_win32(ERROR_FILE_EXISTS),
                ));
            }
            link.SetIconLocation(&icon, 0)?;
            return file.Save(&name, true);
        }
        link.SetPath(&HSTRING::from(exe.as_os_str()))?;
        link.SetIconLocation(&icon, 0)?;
        // Reserve a free name atomically, including when another creator races us.
        for n in 1u32.. {
            let dest = if n == 1 {
                root.join(LINK)
            } else {
                root.join(format!("{} ({n}).lnk", LINK.trim_end_matches(".lnk")))
            };
            match std::fs::File::create_new(&dest) {
                Ok(_) => return file.Save(&HSTRING::from(dest.as_os_str()), true),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e.into()),
            }
        }
        unreachable!()
    }
}
unsafe fn view() -> windows::core::Result<IFolderView> {
    unsafe {
        let sw: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
        let v = VARIANT::default();
        let sp: IServiceProvider = sw
            .FindWindowSW(&v, &v, SWC_DESKTOP, &mut 0, SWFO_NEEDDISPATCH)?
            .cast()?;
        let browser: IShellBrowser = sp.QueryService(&SID_STopLevelBrowser)?;
        browser.QueryActiveShellView()?.cast()
    }
}
unsafe fn path(v: &IFolderView, i: i32) -> Option<String> {
    unsafe {
        let pidl = v.Item(i).ok()?;
        let p = SHGetNameFromIDList(pidl, SIGDN_DESKTOPABSOLUTEPARSING);
        CoTaskMemFree(Some(pidl.cast()));
        let p = p.ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0.cast()));
        s
    }
}
pub unsafe fn list() -> HWND {
    unsafe {
        for class in [w!("Progman"), w!("WorkerW")] {
            let mut h = null_mut();
            loop {
                h = FindWindowExW(null_mut(), h, class, null());
                if h.is_null() {
                    break;
                }
                let def = FindWindowExW(h, null_mut(), w!("SHELLDLL_DefView"), null());
                if !def.is_null() {
                    let l = FindWindowExW(def, null_mut(), w!("SysListView32"), null());
                    if !l.is_null() {
                        return l;
                    }
                }
            }
        }
        null_mut()
    }
}
struct Remote(HANDLE, *mut std::ffi::c_void);
impl Drop for Remote {
    fn drop(&mut self) {
        unsafe {
            if !self.1.is_null() {
                VirtualFreeEx(self.0, self.1, 0, MEM_RELEASE);
            }
            CloseHandle(self.0);
        }
    }
}
impl Remote {
    unsafe fn new(l: HWND) -> Option<Self> {
        unsafe {
            let mut pid = 0;
            GetWindowThreadProcessId(l, &mut pid);
            let h = OpenProcess(
                PROCESS_VM_OPERATION | PROCESS_VM_READ | PROCESS_VM_WRITE,
                0,
                pid,
            );
            if h.is_null() {
                return None;
            }
            let r = Self(
                h,
                VirtualAllocEx(h, null(), 2048, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE),
            );
            if r.1.is_null() {
                return None;
            }
            Some(r)
        }
    }
    unsafe fn query<T: Copy>(&self, l: HWND, msg: u32, i: usize, mut data: T) -> Option<T> {
        unsafe {
            if WriteProcessMemory(
                self.0,
                self.1,
                (&data as *const T).cast(),
                size_of::<T>(),
                null_mut(),
            ) == 0
            {
                return None;
            }
            if SendMessageW(l, msg, i, self.1 as isize) == 0 {
                return None;
            }
            (ReadProcessMemory(
                self.0,
                self.1,
                (&mut data as *mut T).cast(),
                size_of::<T>(),
                null_mut(),
            ) != 0)
                .then_some(data)
        }
    }
}
fn extract(path: &str) -> Option<Arc<tiny_skia::Pixmap>> {
    unsafe {
        let mut info = SHFILEINFOW::default();
        if SHGetFileInfoW(
            wide(path).as_ptr(),
            0,
            &mut info,
            size_of::<SHFILEINFOW>() as _,
            SHGFI_ICON | SHGFI_LARGEICON,
        ) == 0
        {
            return None;
        }
        let p = overlay::Dib::icon(info.hIcon);
        DestroyIcon(info.hIcon);
        p.map(Arc::new)
    }
}
#[derive(Default, Clone)]
pub struct Snapshot {
    pub home: Option<Item>,
    pub bin: Option<Item>,
    pub files: HashMap<String, Item>,
}
pub fn scan(prev: &Snapshot) -> Option<Snapshot> {
    unsafe {
        let l = list();
        if l.is_null() {
            return None;
        }
        let remote = Remote::new(l)?;
        let v = view().ok();
        let mut result = Snapshot::default();
        let exe = std::env::current_exe().ok()?;
        let mut origin = POINT::default();
        ClientToScreen(l, &mut origin);
        let mut fallback = HashMap::new();
        for root in roots() {
            if let Ok(entries) = std::fs::read_dir(root) {
                for e in entries.flatten() {
                    let p = e.path();
                    for n in [p.file_name(), p.file_stem()].into_iter().flatten() {
                        fallback
                            .entry(n.to_string_lossy().to_lowercase())
                            .or_insert_with(|| p.to_string_lossy().into_owned());
                    }
                }
            }
        }
        for i in 0..SendMessageW(l, LVM_GETITEMCOUNT, 0, 0) as usize {
            let rect = |kind: u32| {
                let mut r = remote.query(
                    l,
                    LVM_GETITEMRECT,
                    i,
                    RECT {
                        left: kind as _,
                        ..Default::default()
                    },
                )?;
                r.left += origin.x;
                r.right += origin.x;
                r.top += origin.y;
                r.bottom += origin.y;
                Some(r)
            };
            let Some(icon) = rect(LVIR_ICON) else {
                continue;
            };
            let bounds = rect(LVIR_BOUNDS).unwrap_or(icon);
            let label = rect(LVIR_LABEL).unwrap_or(RECT {
                top: icon.bottom,
                ..bounds
            });
            let _pos = remote.query(l, LVM_GETITEMPOSITION, i, POINT::default());
            let mut buf = [0u16; 512];
            let ptr = remote.1.byte_add(512);
            let lv = LVITEMW {
                pszText: ptr.cast(),
                cchTextMax: 512,
                ..Default::default()
            };
            if remote.query(l, LVM_GETITEMTEXTW, i, lv).is_none()
                || ReadProcessMemory(remote.0, ptr, buf.as_mut_ptr().cast(), 1024, null_mut()) == 0
            {
                continue;
            }
            let name =
                String::from_utf16_lossy(&buf[..buf.iter().position(|&b| b == 0).unwrap_or(512)]);
            let path = v
                .as_ref()
                .and_then(|v| path(v, i as i32))
                .or_else(|| fallback.get(&name.to_lowercase()).cloned())
                .unwrap_or_default();
            let key = path.to_lowercase();
            let selected = SendMessageW(l, LVM_GETITEMSTATE, i, LVIS_SELECTED as _) != 0;
            let mut item = Item {
                name,
                path,
                icon,
                bounds,
                label,
                selected,
                ..Default::default()
            };
            if key.contains("645ff040-5081-101b-9f08-00aa002f954e")
                || (!key.contains(":\\")
                    && matches!(item.name.to_lowercase().as_str(), "回收站" | "recycle bin"))
            {
                result.bin = Some(item);
                continue;
            }
            if !PathBuf::from(&item.path).is_absolute() {
                continue;
            }
            refresh_item(&mut item, prev.files.get(&key), &exe);
            if item.link_match == Some(true)
                && (result.home.is_none()
                    || std::path::Path::new(&item.path).file_name() == Some(LINK.as_ref()))
            {
                result.home = Some(item.clone());
            }
            result.files.insert(key, item);
        }
        Some(result)
    }
}
#[test]
fn renamed_shortcut_uses_target() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(format!("link-check-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let exe = std::env::current_exe().unwrap();
    let renamed = dir.join("自定义桌宠名称.lnk");
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        for (path, target) in [
            (&renamed, exe.clone()),
            (&dir.join(LINK), dir.join("another.exe")),
        ] {
            let link: IShellLinkW =
                CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
            link.SetPath(&HSTRING::from(target.as_os_str())).unwrap();
            link.SetIconLocation(&HSTRING::from(assets::ico().unwrap().as_os_str()), 0)
                .unwrap();
            let file: IPersistFile = link.cast().unwrap();
            file.Save(&HSTRING::from(path.as_os_str()), true).unwrap();
        }
    }
    assert_eq!(existing_link(&dir, &exe), Some(renamed.clone()));
    assert!(AwayIcon::hide(dir.join(LINK).to_str().unwrap()).is_none());
    for _ in 0..2 {
        let _active = AwayIcon::hide(renamed.to_str().unwrap()).unwrap();
        assert!(AwayIcon::hide(renamed.to_str().unwrap()).is_none());
        assert_eq!(link_matches(&renamed, &exe), Some(true));
    }
    std::fs::remove_file(renamed).unwrap();
    std::fs::remove_file(dir.join(LINK)).unwrap();
    std::fs::remove_dir(dir).unwrap();
}
// Switch only the icon field of our own generated shortcut. Never follow
// a changed target or replace a user-selected icon.
fn switch_icon(path: &std::path::Path, away: bool) -> Option<()> {
    if !is_link(path) || link_matches(path, &std::env::current_exe().ok()?) != Some(true) {
        return None;
    }
    let face = assets::ico().ok()?;
    let blank = assets::away_ico().ok()?;
    let (from, to) = if away { (face, blank) } else { (blank, face) };
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        let file: IPersistFile = link.cast().ok()?;
        let name = HSTRING::from(path.as_os_str());
        file.Load(&name, STGM_READWRITE).ok()?;
        let mut buf = [0u16; 32768];
        let mut index = 0;
        link.GetIconLocation(&mut buf, &mut index).ok()?;
        let end = buf.iter().position(|&v| v == 0)?;
        let current = String::from_utf16_lossy(&buf[..end]);
        let legacy = away
            && current.to_lowercase()
                == assets::dir()
                    .join("pet.ico")
                    .to_string_lossy()
                    .to_lowercase();
        if index != 0
            || (!legacy && current.to_lowercase() != from.to_string_lossy().to_lowercase())
        {
            return None;
        }
        link.SetIconLocation(&HSTRING::from(to.as_os_str()), 0)
            .ok()?;
        file.Save(&name, true).ok()?;
        SHChangeNotify(
            SHCNE_UPDATEITEM,
            SHCNF_PATHW | SHCNF_FLUSHNOWAIT,
            Some(name.as_ptr().cast()),
            None,
        );
    }
    Some(())
}
pub struct AwayIcon(PathBuf);
impl AwayIcon {
    pub fn hide(path: &str) -> Option<Self> {
        let p = PathBuf::from(path);
        switch_icon(&p, true)?;
        Some(Self(p))
    }
}
impl Drop for AwayIcon {
    fn drop(&mut self) {
        if switch_icon(&self.0, false).is_none() && !self.0.exists() {
            recover_icon();
        }
    }
}
pub fn recover_icon() {
    if let Ok(exe) = std::env::current_exe() {
        for root in roots() {
            if let Some(p) = existing_link(&root, &exe) {
                switch_icon(&p, false);
            }
        }
    }
}
#[test]
#[ignore = "read the installed desktop shortcut through Explorer"]
fn installed_cover_alpha() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
    let path = roots()[0].join(LINK);
    if !path.exists() {
        return;
    }
    let icon = extract(path.to_str().unwrap()).unwrap();
    crate::assets::bgra((*icon).clone())
        .save_png("target/desktop-cover.png")
        .unwrap();
    let count = icon.pixels().iter().filter(|p| p.alpha() == 0).count();
    eprintln!("transparent pixels: {count}/4096");
    assert!(count > 350);
    assert!(icon.pixels()[32 * 64 + 32].alpha() > 200);
}

#[test]
fn shortcut_collision_update_and_icon_refresh() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(format!(
            "shortcut-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
    std::fs::create_dir(&root).unwrap();
    let exe = std::env::current_exe().unwrap();
    let original = root.join(LINK);
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).unwrap();
        let file: IPersistFile = link.cast().unwrap();
        link.SetPath(&HSTRING::from(root.join("other.exe").as_os_str()))
            .unwrap();
        file.Save(&HSTRING::from(original.as_os_str()), true)
            .unwrap();
        let bytes = std::fs::read(&original).unwrap();
        shortcut_in(&root, &exe).unwrap();
        let dest = existing_link(&root, &exe).unwrap();
        assert_ne!(dest, original);
        let mut old = Item {
            path: dest.to_string_lossy().into_owned(),
            ..Default::default()
        };
        refresh_item(&mut old, None, &exe);
        let mut item = old.clone();
        refresh_item(&mut item, Some(&old), &exe);
        assert!(Arc::ptr_eq(
            old.image.as_ref().unwrap(),
            item.image.as_ref().unwrap()
        ));
        let name = HSTRING::from(dest.as_os_str());
        file.Load(&name, STGM_READWRITE).unwrap();
        link.SetArguments(&HSTRING::from("--keep-this-argument"))
            .unwrap();
        link.SetWorkingDirectory(&HSTRING::from(root.as_os_str()))
            .unwrap();
        link.SetIconLocation(&HSTRING::from(assets::away_ico().unwrap().as_os_str()), 0)
            .unwrap();
        file.Save(&name, true).unwrap();
        refresh_item(&mut item, Some(&old), &exe);
        assert!(!Arc::ptr_eq(
            old.image.as_ref().unwrap(),
            item.image.as_ref().unwrap()
        ));
        shortcut_in(&root, &exe).unwrap();
        file.Load(&name, STGM_READ).unwrap();
        let mut buf = [0u16; 1024];
        link.GetArguments(&mut buf).unwrap();
        let string =
            |b: &[u16]| String::from_utf16_lossy(&b[..b.iter().position(|&x| x == 0).unwrap()]);
        assert_eq!(string(&buf), "--keep-this-argument");
        link.GetWorkingDirectory(&mut buf).unwrap();
        assert_eq!(PathBuf::from(string(&buf)), root);
        link.GetIconLocation(&mut buf, &mut 0).unwrap();
        assert_eq!(PathBuf::from(string(&buf)), assets::ico().unwrap());
        assert_eq!(std::fs::read(&original).unwrap(), bytes);
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 2);
        std::fs::remove_file(dest).unwrap();
        std::fs::remove_file(original).unwrap();
    }
    std::fs::remove_dir(root).unwrap();
}
