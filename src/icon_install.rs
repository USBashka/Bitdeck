use rusterize::windows::{
    api::{
        core::PCWSTR,
        Win32::{
            Foundation::{LPARAM, WPARAM},
            System::LibraryLoader::GetModuleHandleW,
            UI::{
                HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi},
                WindowsAndMessaging::{
                    DestroyIcon, LoadImageW, SendMessageW, HICON, ICON_BIG, ICON_SMALL, IMAGE_ICON,
                    LR_DEFAULTCOLOR, SM_CXICON, SM_CXSMICON, SM_CYICON, SM_CYSMICON, WM_CREATE,
                    WM_DPICHANGED, WM_SETICON,
                },
            },
        },
    },
    WindowMessage,
};
use std::cell::RefCell;

const GROUP_ICON_ID: usize = 101;

struct Icon(HICON);

impl Drop for Icon {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyIcon(self.0);
        }
    }
}

thread_local! {
    static WINDOW_ICONS: RefCell<[Option<Icon>; 2]> = const { RefCell::new([None, None]) };
}

pub fn on_message(msg: &WindowMessage) {
    let dpi = match msg.message {
        WM_CREATE => unsafe { GetDpiForWindow(msg.hwnd) }.max(96),
        WM_DPICHANGED => (msg.wparam.0 & 0xffff) as u32,
        _ => return,
    };
    unsafe {
        let Ok(module) = GetModuleHandleW(None) else {
            return;
        };
        for (role, width, height) in [
            (ICON_SMALL, SM_CXSMICON, SM_CYSMICON),
            (ICON_BIG, SM_CXICON, SM_CYICON),
        ] {
            let Ok(handle) = LoadImageW(
                Some(module.into()),
                PCWSTR(GROUP_ICON_ID as *const u16),
                IMAGE_ICON,
                GetSystemMetricsForDpi(width, dpi),
                GetSystemMetricsForDpi(height, dpi),
                LR_DEFAULTCOLOR,
            ) else {
                continue;
            };
            SendMessageW(
                msg.hwnd,
                WM_SETICON,
                Some(WPARAM(role as usize)),
                Some(LPARAM(handle.0 as isize)),
            );
            WINDOW_ICONS
                .with(|icons| icons.borrow_mut()[role as usize] = Some(Icon(HICON(handle.0))));
        }
    }
}
