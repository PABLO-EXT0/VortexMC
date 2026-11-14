//! tray_win.py: Windows notification-area icon with a small menu, written against the Win32 API directly (no dependency).
//! An icon, left click = open, right click = menu. Windows only; elsewhere `supported()` is false and the launcher simply
//! has no tray. Any failure to create the icon is reported as `false`, never raised. Like Python's, the Win32 part has
//! NOT been run on a real Windows machine (written from the Win32 documentation and compiled only where the Windows
//! target is installed); the label logic is tested everywhere.

pub const WM_APP_TRAY: u32 = 0x8000 + 1;

pub fn supported() -> bool {
    cfg!(windows)
}

#[cfg(windows)]
pub use win::WinTray;

#[cfg(windows)]
mod win {
    use super::WM_APP_TRAY;
    use crate::window_ctl::{Tray, TrayItems as Items, TrayOpen as OnOpen, TraySelect as OnSelect};
    use std::ffi::c_void;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
    use std::sync::{mpsc, Arc, Mutex};

    type Hwnd = *mut c_void;

    const WM_CLOSE: u32 = 0x10;
    const WM_DESTROY: u32 = 0x2;
    const WM_LBUTTONUP: isize = 0x202;
    const WM_RBUTTONUP: isize = 0x205;
    const NIM_ADD: u32 = 0;
    const NIM_DELETE: u32 = 2;
    const NIF_MESSAGE: u32 = 1;
    const NIF_ICON: u32 = 2;
    const NIF_TIP: u32 = 4;
    const MF_STRING: u32 = 0;
    const MF_SEPARATOR: u32 = 0x800;
    const TPM_BOTTOMALIGN: u32 = 0x20;
    const TPM_RIGHTBUTTON: u32 = 2;
    const TPM_RETURNCMD: u32 = 0x100;

    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }
    #[repr(C)]
    struct Msg {
        hwnd: Hwnd,
        message: u32,
        wparam: usize,
        lparam: isize,
        time: u32,
        pt: Point,
    }
    #[repr(C)]
    struct WndClassW {
        style: u32,
        proc_: unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize,
        cls_extra: i32,
        wnd_extra: i32,
        instance: *mut c_void,
        icon: *mut c_void,
        cursor: *mut c_void,
        brush: *mut c_void,
        menu: *const u16,
        class: *const u16,
    }
    #[repr(C)]
    struct NotifyIconDataW {
        size: u32,
        hwnd: Hwnd,
        id: u32,
        flags: u32,
        callback: u32,
        icon: *mut c_void,
        tip: [u16; 128],
        state: u32,
        state_mask: u32,
        info: [u16; 256],
        version: u32,
        info_title: [u16; 64],
        info_flags: u32,
        guid: [u8; 16],
        balloon_icon: *mut c_void,
    }

    #[link(name = "user32")]
    extern "system" {
        fn RegisterClassW(c: *const WndClassW) -> u16;
        fn CreateWindowExW(
            ex: u32,
            class: *const u16,
            name: *const u16,
            style: u32,
            x: i32,
            y: i32,
            w: i32,
            h: i32,
            parent: Hwnd,
            menu: *mut c_void,
            inst: *mut c_void,
            p: *mut c_void,
        ) -> Hwnd;
        fn DefWindowProcW(h: Hwnd, m: u32, w: usize, l: isize) -> isize;
        fn GetMessageW(m: *mut Msg, h: Hwnd, min: u32, max: u32) -> i32;
        fn TranslateMessage(m: *const Msg) -> i32;
        fn DispatchMessageW(m: *const Msg) -> isize;
        fn PostMessageW(h: Hwnd, m: u32, w: usize, l: isize) -> i32;
        fn PostQuitMessage(code: i32);
        fn LoadImageW(
            inst: *mut c_void,
            name: *const u16,
            kind: u32,
            cx: i32,
            cy: i32,
            flags: u32,
        ) -> *mut c_void;
        fn LoadIconW(inst: *mut c_void, name: *const u16) -> *mut c_void;
        fn GetSystemMetrics(i: i32) -> i32;
        fn RegisterWindowMessageW(s: *const u16) -> u32;
        fn CreatePopupMenu() -> *mut c_void;
        fn AppendMenuW(menu: *mut c_void, flags: u32, id: usize, text: *const u16) -> i32;
        fn TrackPopupMenu(
            menu: *mut c_void,
            flags: u32,
            x: i32,
            y: i32,
            res: i32,
            h: Hwnd,
            rect: *const c_void,
        ) -> i32;
        fn DestroyMenu(menu: *mut c_void) -> i32;
        fn GetCursorPos(p: *mut Point) -> i32;
        fn SetForegroundWindow(h: Hwnd) -> i32;
    }
    #[link(name = "shell32")]
    extern "system" {
        fn Shell_NotifyIconW(msg: u32, data: *mut NotifyIconDataW) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    struct Ctx {
        items: Items,
        on_open: OnOpen,
        on_select: OnSelect,
        icon: *mut c_void,
        tip: String,
        created_msg: u32,
        nid: Mutex<Box<NotifyIconDataW>>,
    }
    // SAFETY: the context is only touched from the tray thread's window procedure
    unsafe impl Send for Ctx {}
    unsafe impl Sync for Ctx {}
    static CTX: Mutex<Option<Arc<Ctx>>> = Mutex::new(None);

    unsafe fn add_icon(c: &Ctx, hwnd: Hwnd) {
        let mut n = c.nid.lock().unwrap();
        n.size = std::mem::size_of::<NotifyIconDataW>() as u32;
        n.hwnd = hwnd;
        n.id = 1;
        n.flags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        n.callback = WM_APP_TRAY;
        n.icon = c.icon;
        for (i, u) in c.tip.encode_utf16().take(127).enumerate() {
            n.tip[i] = u
        }
        Shell_NotifyIconW(NIM_ADD, &mut **n);
    }

    unsafe fn popup(c: &Ctx, hwnd: Hwnd) {
        let menu = CreatePopupMenu();
        let mut ids: Vec<(usize, String)> = vec![];
        for (n, (key, label)) in (c.items)().into_iter().enumerate() {
            if key == "-" {
                AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            } else {
                ids.push((n + 1, key));
                AppendMenuW(menu, MF_STRING, n + 1, wide(&label).as_ptr());
            }
        }
        let mut pt = Point { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd); // without this the menu does not close when you click elsewhere
        let chosen = TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_BOTTOMALIGN,
            pt.x,
            pt.y,
            0,
            hwnd,
            std::ptr::null(),
        );
        DestroyMenu(menu);
        PostMessageW(hwnd, 0, 0, 0);
        if let Some((_, key)) = ids.iter().find(|(n, _)| *n as i32 == chosen) {
            (c.on_select)(key);
        }
    }

    unsafe extern "system" fn proc_(hwnd: Hwnd, msg: u32, wparam: usize, lparam: isize) -> isize {
        let ctx = CTX.lock().unwrap().clone();
        if let Some(c) = ctx {
            if msg == WM_APP_TRAY {
                if lparam == WM_LBUTTONUP {
                    (c.on_open)()
                } else if lparam == WM_RBUTTONUP {
                    popup(&c, hwnd)
                }
                return 0;
            }
            if msg == c.created_msg {
                add_icon(&c, hwnd); // Explorer restarted: the icon is gone, add it again
                return 0;
            }
            if msg == WM_DESTROY {
                Shell_NotifyIconW(NIM_DELETE, &mut **c.nid.lock().unwrap());
                PostQuitMessage(0);
                return 0;
            }
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    pub struct WinTray {
        icon_path: PathBuf,
        tip: String,
        ok: Arc<AtomicBool>,
        hwnd: Arc<AtomicIsize>,
        thread: Mutex<Option<std::thread::JoinHandle<()>>>,
    }

    impl WinTray {
        pub fn new(icon_path: PathBuf, tip: &str) -> Self {
            Self {
                icon_path,
                tip: tip.chars().take(120).collect(),
                ok: Arc::default(),
                hwnd: Arc::default(),
                thread: Mutex::new(None),
            }
        }

        pub fn start(&self, items: Items, on_open: OnOpen, on_select: OnSelect) -> bool {
            if self.thread.lock().unwrap().is_some() {
                return self.ok.load(Ordering::SeqCst);
            }
            let (tx, rx) = mpsc::channel::<bool>();
            let (icon_path, tip, ok, hwnd_cell) = (
                self.icon_path.clone(),
                self.tip.clone(),
                self.ok.clone(),
                self.hwnd.clone(),
            );
            let t = std::thread::Builder::new()
                .name("tray".into())
                .spawn(move || {
                    // SAFETY: plain Win32 calls on this thread; every handle is created and used here
                    unsafe {
                        let small = GetSystemMetrics(49); // SM_CXSMICON
                        let mut icon = LoadImageW(
                            std::ptr::null_mut(),
                            wide(&icon_path.to_string_lossy()).as_ptr(),
                            1,
                            small,
                            small,
                            0x10,
                        ); // IMAGE_ICON, LR_LOADFROMFILE
                        if icon.is_null() {
                            icon = LoadIconW(std::ptr::null_mut(), 32512 as *const u16)
                        } // IDI_APPLICATION
                        let created_msg = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
                        let nid: Box<NotifyIconDataW> = Box::new(std::mem::zeroed());
                        let ctx = Arc::new(Ctx {
                            items,
                            on_open,
                            on_select,
                            icon,
                            tip,
                            created_msg,
                            nid: Mutex::new(nid),
                        });
                        *CTX.lock().unwrap() = Some(ctx.clone());
                        let inst = GetModuleHandleW(std::ptr::null());
                        let class = wide("VortexMCTray");
                        let wc = WndClassW {
                            style: 0,
                            proc_,
                            cls_extra: 0,
                            wnd_extra: 0,
                            instance: inst,
                            icon: std::ptr::null_mut(),
                            cursor: std::ptr::null_mut(),
                            brush: std::ptr::null_mut(),
                            menu: std::ptr::null(),
                            class: class.as_ptr(),
                        };
                        RegisterClassW(&wc);
                        let hwnd = CreateWindowExW(
                            0,
                            class.as_ptr(),
                            wide("VortexMC").as_ptr(),
                            0,
                            0,
                            0,
                            0,
                            0,
                            std::ptr::null_mut(),
                            std::ptr::null_mut(),
                            inst,
                            std::ptr::null_mut(),
                        );
                        if hwnd.is_null() {
                            tracing::warn!(
                                "The tray icon could not be created: CreateWindowExW failed"
                            );
                            let _ = tx.send(false);
                            return;
                        }
                        hwnd_cell.store(hwnd as isize, Ordering::SeqCst);
                        add_icon(&ctx, hwnd);
                        ok.store(true, Ordering::SeqCst);
                        let _ = tx.send(true);
                        let mut m: Msg = std::mem::zeroed();
                        while GetMessageW(&mut m, std::ptr::null_mut(), 0, 0) > 0 {
                            TranslateMessage(&m);
                            DispatchMessageW(&m);
                        }
                        ok.store(false, Ordering::SeqCst);
                    }
                });
            match t {
                Ok(h) => *self.thread.lock().unwrap() = Some(h),
                Err(_) => return false,
            }
            let up = rx
                .recv_timeout(std::time::Duration::from_secs(5))
                .unwrap_or(false);
            if !up {
                *self.thread.lock().unwrap() = None;
            }
            up
        }

        pub fn stop(&self) {
            let h = self.hwnd.load(Ordering::SeqCst);
            if self.ok.load(Ordering::SeqCst) && h != 0 {
                // SAFETY: posting a message to a window this struct created
                unsafe { PostMessageW(h as Hwnd, WM_CLOSE, 0, 0) };
            }
            if let Some(t) = self.thread.lock().unwrap().take() {
                let _ = t.join();
            }
            self.ok.store(false, Ordering::SeqCst);
        }
    }

    impl Tray for WinTray {
        fn active(&self) -> bool {
            self.ok.load(Ordering::SeqCst)
        }
        fn start(&self, items: Items, on_open: OnOpen, on_select: OnSelect) -> bool {
            WinTray::start(self, items, on_open, on_select)
        }
        fn stop(&self) {
            WinTray::stop(self)
        }
    }
}
