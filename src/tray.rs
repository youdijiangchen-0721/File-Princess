use crate::*;
use windows_sys::Win32::UI::Shell::*;
pub unsafe fn notify(h: HWND, add: bool) {
    unsafe {
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as _,
            hWnd: h,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: WM_APP + 1,
            ..Default::default()
        };
        let tip = wide("文件搬运姬 · 右键打开菜单");
        data.szTip[..tip.len()].copy_from_slice(&tip);
        if add {
            if let Ok(p) = assets::ico() {
                data.hIcon = LoadImageW(
                    null_mut(),
                    wide(&p.to_string_lossy()).as_ptr(),
                    IMAGE_ICON,
                    32,
                    32,
                    LR_LOADFROMFILE,
                );
            }
            let own = !data.hIcon.is_null();
            if !own {
                data.hIcon = LoadIconW(null_mut(), IDI_APPLICATION);
            }
            Shell_NotifyIconW(NIM_ADD, &data);
            if own {
                DestroyIcon(data.hIcon);
            }
        } else {
            Shell_NotifyIconW(NIM_DELETE, &data);
        }
    }
}
pub unsafe extern "system" fn proc(h: HWND, m: u32, w: usize, l: isize) -> isize {
    unsafe {
        if m == WM_APP + 1 && matches!(l as u32, WM_RBUTTONUP | WM_LBUTTONUP) {
            let menu = CreatePopupMenu();
            for (i, label) in [
                "创建/更新桌面伪装快捷方式",
                "模拟单文件删除演出    Ctrl+Alt+T",
                "模拟多文件叠叠乐演出（7个文件）",
                "斧头杂技彩蛋",
                "导出角色素材模板",
                "打开素材目录",
                "退出",
            ]
            .iter()
            .enumerate()
            {
                AppendMenuW(menu, MF_STRING, i + 1, wide(label).as_ptr());
            }
            let mut p = POINT::default();
            GetCursorPos(&mut p);
            SetForegroundWindow(h);
            let id = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                p.x,
                p.y,
                0,
                h,
                null(),
            );
            DestroyMenu(menu);
            PostMessageW(h, WM_NULL, 0, 0);
            if id > 0 {
                PostMessageW(h, WM_COMMAND, id as _, 0);
            }
            return 0;
        }
        DefWindowProcW(h, m, w, l)
    }
}
pub fn report(s: &str) {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(s).as_ptr(),
            w!("文件搬运姬"),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}
