#![windows_subsystem = "windows"]

use std::cell::RefCell;
use std::ffi::OsStr;
use std::num::NonZeroIsize;
use std::os::windows::ffi::OsStrExt;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicIsize, Ordering};

use raw_window_handle::{HasWindowHandle, RawWindowHandle, Win32WindowHandle, WindowHandle};
use windows_sys::Win32::Foundation::{
    GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, WPARAM,
};
use windows_sys::Win32::Graphics::Gdi::{
    CreateSolidBrush, ScreenToClient, InvalidateRect,
};
use windows_sys::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CallNextHookEx, CreateIconFromResourceEx, CreatePopupMenu, CreateWindowExW,
    DefWindowProcW, DestroyMenu,
    DestroyWindow, DispatchMessageW, EnumWindows, FindWindowExW, FindWindowW, GetAncestor,
    GetClassNameW, GetCursorPos, GetMessageW, GetSystemMetrics, LoadCursorW,
    MessageBoxW, PostMessageW, PostQuitMessage, RegisterClassExW, SendMessageTimeoutW,
    SetForegroundWindow, SetParent, SetWindowPos, SetWindowsHookExW, ShowWindow,
    TrackPopupMenu, TranslateMessage, UnhookWindowsHookEx, WindowFromPoint,
    CS_HREDRAW, CS_VREDRAW, GA_ROOT, HHOOK, HICON, IDC_ARROW,
    MB_ICONERROR, MB_OK, MF_CHECKED, MF_POPUP, MF_SEPARATOR, MF_STRING, MF_UNCHECKED,
    MSG, MSLLHOOKSTRUCT, SM_CXICON, SM_CXSCREEN, SM_CXSMICON, SM_CYSCREEN,
    SWP_NOACTIVATE, SWP_NOZORDER, SWP_SHOWWINDOW, SW_SHOW, TPM_BOTTOMALIGN,
    TPM_LEFTALIGN, TPM_RIGHTBUTTON, WH_MOUSE_LL, WM_APP, WM_COMMAND, WM_DESTROY, WM_LBUTTONDBLCLK,
    WM_LBUTTONDOWN, WM_RBUTTONUP, WM_SIZE, WNDCLASSEXW, WS_CLIPCHILDREN, WS_EX_TOOLWINDOW,
    WS_POPUP, WS_VISIBLE,
};
use wry::dpi::{PhysicalPosition, PhysicalSize};
use wry::{Rect, WebContext, WebView, WebViewBuilder};

const HTML_CONTENT: &str = include_str!("../../index.html");
const GALLERY_JS: &str = include_str!("../../gallery.js");
const PHOTOS: &[&[u8]] = &[
    include_bytes!("../../gallery/beautiful-snowman-winter-landscape.jpg"),
    include_bytes!("../../gallery/christmas-celebration-with-decorated-tree.jpg"),
    include_bytes!("../../gallery/gift-boxes-still-life.jpg"),
    include_bytes!("../../gallery/bethlehem.webp"),
];

// WebView2 limits NavigateToString to 2 MiB. Send a single requested
// asset at a time, without unpacking the pictures onto the desktop.
fn deliver_photo(id: usize) {
    if id == 0 || id > PHOTOS.len() { return; }
    eval_js(&format!("window.receiveScene({id},'{}')", photo_url(PHOTOS[id - 1])));
}

fn photo_url(bytes: &[u8]) -> String {
    let mime = if bytes.starts_with(b"RIFF") { "webp" } else { "jpeg" };
    let mut js = format!("data:image/{mime};base64,");
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    js.reserve(bytes.len().div_ceil(3) * 4 + 3);
    for block in bytes.chunks(3) {
        let bits = ((block[0] as usize) << 16)
            | ((block.get(1).copied().unwrap_or(0) as usize) << 8)
            | block.get(2).copied().unwrap_or(0) as usize;
        for i in 0..4 {
            js.push(if i > block.len() { '=' } else {
                ALPHABET[(bits >> (18 - i * 6)) & 63] as char
            });
        }
    }
    js
}
const WEBVIEW2_LOADER_DLL: &[u8] = include_bytes!("../WebView2Loader.dll");

type CreateEnvFn = unsafe extern "system" fn(
    *const u16,
    *const u16,
    *mut core::ffi::c_void,
    *mut core::ffi::c_void,
) -> i32;

/// Self-extracting loader shim for `CreateCoreWebView2EnvironmentWithOptions`.
/// Satisfies the symbol at link time so `ChristmasWallpaper.exe` has ZERO external
/// `WebView2Loader.dll` import table dependency and runs as a true single-file .exe.
#[no_mangle]
pub unsafe extern "system" fn CreateCoreWebView2EnvironmentWithOptions(
    browser_executable_folder: *const u16,
    user_data_folder: *const u16,
    environment_options: *mut core::ffi::c_void,
    environment_created_handler: *mut core::ffi::c_void,
) -> i32 {
    static REAL_FN: std::sync::OnceLock<Option<CreateEnvFn>> = std::sync::OnceLock::new();
    let func = *REAL_FN.get_or_init(|| {
        let dir = std::env::var_os("LOCALAPPDATA")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("ChristmasWallpaper");
        let _ = std::fs::create_dir_all(&dir);
        let dll_path = dir.join("WebView2Loader.dll");
        let need_write = std::fs::metadata(&dll_path)
            .map(|m| m.len() != WEBVIEW2_LOADER_DLL.len() as u64)
            .unwrap_or(true);
        if need_write {
            let _ = std::fs::write(&dll_path, WEBVIEW2_LOADER_DLL);
        }
        let dll_w = wide(&dll_path.to_string_lossy());
        let hmod = LoadLibraryW(dll_w.as_ptr());
        if hmod.is_null() {
            return None;
        }
        let proc = GetProcAddress(hmod, b"CreateCoreWebView2EnvironmentWithOptions\0".as_ptr());
        proc.map(|p| std::mem::transmute::<_, CreateEnvFn>(p))
    });

    match func {
        Some(f) => f(
            browser_executable_folder,
            user_data_folder,
            environment_options,
            environment_created_handler,
        ),
        None => -2147024770, // HRESULT_FROM_WIN32(ERROR_MOD_NOT_FOUND)
    }
}

#[no_mangle]
pub static __imp_CreateCoreWebView2EnvironmentWithOptions: CreateEnvFn =
    CreateCoreWebView2EnvironmentWithOptions;

const WM_TRAY: u32 = WM_APP + 1;
const WM_DESKTOP_CLICK: u32 = WM_APP + 2;

const CMD_TOGGLE_NIGHT: usize = 1001;
const CMD_MODE_WALLPAPER: usize = 1002;
const CMD_MODE_WINDOW: usize = 1003;
const CMD_EXIT: usize = 1004;
const CMD_VOL_BASE: usize = 1100; // + 0, 25, 50, 75, 100

static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);
static MOUSE_HOOK: AtomicIsize = AtomicIsize::new(0);
static WALLPAPER_MODE: AtomicIsize = AtomicIsize::new(1);

struct AppState {
    _hwnd: HWND,
    webview: Option<WebView>,
    _web_context: Option<WebContext>,
    wallpaper_mode: bool,
    is_night: bool,
    volume: i32,
}

thread_local! {
    static APP: RefCell<Option<AppState>> = const { RefCell::new(None) };
}

struct HwndWrapper(HWND);

impl HasWindowHandle for HwndWrapper {
    fn window_handle(&self) -> Result<WindowHandle<'_>, raw_window_handle::HandleError> {
        let nz = NonZeroIsize::new(self.0 as isize).unwrap();
        let handle = Win32WindowHandle::new(nz);
        Ok(unsafe { WindowHandle::borrow_raw(RawWindowHandle::Win32(handle)) })
    }
}

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

fn enable_win11_dark_menus() {
    unsafe {
        let dll = wide("uxtheme.dll");
        let hmod = LoadLibraryW(dll.as_ptr());
        if hmod.is_null() {
            return;
        }
        // Ordinal 135: SetPreferredAppMode(AllowDark = 1)
        if let Some(proc) = GetProcAddress(hmod, 135usize as *const u8) {
            let f: extern "system" fn(i32) -> i32 = std::mem::transmute(proc);
            f(1);
        }
        // Ordinal 136: FlushMenuThemes()
        if let Some(proc) = GetProcAddress(hmod, 136usize as *const u8) {
            let f: extern "system" fn() = std::mem::transmute(proc);
            f();
        }
    }
}

unsafe extern "system" fn enum_workerw_proc(top: HWND, lparam: LPARAM) -> i32 {
    let shell_cls = wide("SHELLDLL_DefView");
    let def_view = FindWindowExW(top, null_mut(), shell_cls.as_ptr(), null());
    if !def_view.is_null() {
        let worker_cls = wide("WorkerW");
        let w = FindWindowExW(null_mut(), top, worker_cls.as_ptr(), null());
        if !w.is_null() {
            *(lparam as *mut HWND) = w;
        }
    }
    1
}

/// Spawns and locates the WorkerW host behind Desktop icons (Windows 10 & Windows 11 24H2+).
fn find_wallpaper_host() -> HWND {
    unsafe {
        let progman_cls = wide("Progman");
        let progman = FindWindowW(progman_cls.as_ptr(), null());
        if progman.is_null() {
            return null_mut();
        }
        let mut res = 0usize;
        SendMessageTimeoutW(progman, 0x052C, 0, 0, 0, 1000, &mut res);
        SendMessageTimeoutW(progman, 0x052C, 0xD, 1, 0, 1000, &mut res);

        let mut workerw: HWND = null_mut();
        EnumWindows(Some(enum_workerw_proc), &mut workerw as *mut HWND as LPARAM);

        // Windows 11 24H2+: WorkerW is a direct child of Progman
        if workerw.is_null() {
            let worker_cls = wide("WorkerW");
            workerw = FindWindowExW(progman, null_mut(), worker_cls.as_ptr(), null());
        }
        workerw
    }
}

fn refresh_desktop_wallpaper() {
    // The original wallpaper remains under our overlay. Repaint its host
    // without changing the user's picture, theme or slideshow settings.
    unsafe {
        let hwnd = MAIN_HWND.load(Ordering::Relaxed) as HWND;
        let parent = windows_sys::Win32::UI::WindowsAndMessaging::GetParent(hwnd);
        if !parent.is_null() { InvalidateRect(parent, null(), 1); }
    }
}

fn class_of(hwnd: HWND) -> String {
    unsafe {
        let mut buf = [0u16; 128];
        let len = GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
        if len <= 0 {
            return String::new();
        }
        String::from_utf16_lossy(&buf[..len as usize])
    }
}

unsafe extern "system" fn mouse_hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 && wparam as u32 == WM_LBUTTONDOWN && WALLPAPER_MODE.load(Ordering::Relaxed) != 0 {
        let info = &*(lparam as *const MSLLHOOKSTRUCT);
        let under = WindowFromPoint(info.pt);
        let main_hwnd = MAIN_HWND.load(Ordering::Relaxed) as HWND;
        let cls = class_of(under);
        let is_desktop = matches!(
            cls.as_str(),
            "SysListView32" | "SHELLDLL_DefView" | "WorkerW" | "Progman"
        ) || under == main_hwnd
            || GetAncestor(under, GA_ROOT) == main_hwnd;

        if is_desktop && !main_hwnd.is_null() {
            let mut pt = info.pt;
            ScreenToClient(main_hwnd, &mut pt);
            let packed = ((pt.x as i16 as u16 as usize) | ((pt.y as i16 as u16 as usize) << 16)) as LPARAM;
            PostMessageW(main_hwnd, WM_DESKTOP_CLICK, 0, packed);
        }
    }
    CallNextHookEx(MOUSE_HOOK.load(Ordering::Relaxed) as HHOOK, code, wparam, lparam)
}

fn install_mouse_hook() {
    if MOUSE_HOOK.load(Ordering::Relaxed) != 0 {
        return;
    }
    unsafe {
        let hmod = GetModuleHandleW(null());
        let hook = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook_proc), hmod, 0);
        if !hook.is_null() {
            MOUSE_HOOK.store(hook as isize, Ordering::Relaxed);
        }
    }
}

fn remove_mouse_hook() {
    let hook = MOUSE_HOOK.swap(0, Ordering::Relaxed) as HHOOK;
    if !hook.is_null() {
        unsafe {
            UnhookWindowsHookEx(hook);
        }
    }
}

fn primary_screen_rect() -> (i32, i32, i32, i32) {
    unsafe {
        let w = GetSystemMetrics(SM_CXSCREEN);
        let h = GetSystemMetrics(SM_CYSCREEN);
        (0, 0, w, h)
    }
}

fn apply_mode(hwnd: HWND, wallpaper_mode: bool) -> bool {
    let (sx, sy, sw, sh) = primary_screen_rect();
    if wallpaper_mode {
        let host = find_wallpaper_host();
        if !host.is_null() {
            unsafe {
                SetParent(hwnd, host);
                let mut pt = POINT { x: sx, y: sy };
                ScreenToClient(host, &mut pt);
                SetWindowPos(
                    hwnd,
                    null_mut(),
                    pt.x,
                    pt.y,
                    sw,
                    sh,
                    SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }
            WALLPAPER_MODE.store(1, Ordering::Relaxed);
            install_mouse_hook();
            return true;
        }
    }

    // Fallback or explicit Borderless Fullscreen Window mode
    remove_mouse_hook();
    WALLPAPER_MODE.store(0, Ordering::Relaxed);
    unsafe {
        SetParent(hwnd, null_mut());
        SetWindowPos(hwnd, null_mut(), sx, sy, sw, sh, SWP_NOZORDER | SWP_SHOWWINDOW);
        ShowWindow(hwnd, SW_SHOW);
        SetForegroundWindow(hwnd);
    }
    refresh_desktop_wallpaper();
    false
}

const ICO_BYTES: &[u8] = include_bytes!("../../app/christmas_tree.ico");

/// Builds an HICON of the requested size from the embedded multi-size .ico (PNG frames).
fn load_app_icon_sized(size: i32) -> HICON {
    unsafe {
        let data = ICO_BYTES;
        if data.len() < 6 {
            return null_mut();
        }
        let count = u16::from_le_bytes([data[4], data[5]]) as usize;
        let mut best: Option<(usize, usize, i32)> = None; // (offset, len, dim)
        for i in 0..count {
            let e = 6 + i * 16;
            if e + 16 > data.len() {
                break;
            }
            let dim = if data[e] == 0 { 256 } else { data[e] as i32 };
            let len = u32::from_le_bytes([data[e + 8], data[e + 9], data[e + 10], data[e + 11]]) as usize;
            let off = u32::from_le_bytes([data[e + 12], data[e + 13], data[e + 14], data[e + 15]]) as usize;
            let better = match best {
                None => true,
                Some((_, _, bd)) => {
                    let cur_ok = dim >= size;
                    let best_ok = bd >= size;
                    (cur_ok && (!best_ok || dim < bd)) || (!cur_ok && !best_ok && dim > bd)
                }
            };
            if better && off + len <= data.len() {
                best = Some((off, len, dim));
            }
        }
        match best {
            Some((off, len, _)) => CreateIconFromResourceEx(
                data[off..].as_ptr(),
                len as u32,
                1,
                0x0003_0000,
                size,
                size,
                0,
            ),
            None => null_mut(),
        }
    }
}

fn load_app_icon() -> HICON {
    let dpi_scale = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);
    load_app_icon_sized(dpi_scale)
}

fn add_tray_icon(hwnd: HWND, icon: HICON) {
    unsafe {
        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY;
        nid.hIcon = icon;
        let tip = wide("Christmas Live Wallpaper");
        let len = tip.len().min(nid.szTip.len());
        nid.szTip[..len].copy_from_slice(&tip[..len]);
        Shell_NotifyIconW(NIM_ADD, &nid);
    }
}

fn remove_tray_icon(hwnd: HWND) {
    unsafe {
        let mut nid: NOTIFYICONDATAW = std::mem::zeroed();
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

fn show_tray_menu(hwnd: HWND) {
    let (wallpaper_mode, is_night, volume) = APP.with(|cell| {
        let b = cell.borrow();
        let s = b.as_ref().unwrap();
        (s.wallpaper_mode, s.is_night, s.volume)
    });

    unsafe {
        let menu = CreatePopupMenu();
        let vol_menu = CreatePopupMenu();

        let toggle_txt = if is_night {
            wide("Tắt hiệu ứng và nhạc (OFF)")
        } else {
            wide("Bật hiệu ứng và nhạc (ON)")
        };
        AppendMenuW(menu, MF_STRING, CMD_TOGGLE_NIGHT, toggle_txt.as_ptr());

        for &v in &[0, 25, 50, 75, 100] {
            let label = if v == 0 {
                wide("Tắt tiếng")
            } else {
                wide(&format!("{v}%"))
            };
            let flags = MF_STRING | if volume == v { MF_CHECKED } else { MF_UNCHECKED };
            AppendMenuW(vol_menu, flags, CMD_VOL_BASE + v as usize, label.as_ptr());
        }
        let vol_label = wide("Âm lượng");
        AppendMenuW(menu, MF_POPUP, vol_menu as usize, vol_label.as_ptr());

        AppendMenuW(menu, MF_SEPARATOR, 0, null());

        let wp_label = wide("Chế độ hình nền (dưới icon)");
        let wp_flags = MF_STRING | if wallpaper_mode { MF_CHECKED } else { MF_UNCHECKED };
        AppendMenuW(menu, wp_flags, CMD_MODE_WALLPAPER, wp_label.as_ptr());

        let win_label = wide("Cửa sổ toàn màn hình không viền");
        let win_flags = MF_STRING | if !wallpaper_mode { MF_CHECKED } else { MF_UNCHECKED };
        AppendMenuW(menu, win_flags, CMD_MODE_WINDOW, win_label.as_ptr());

        AppendMenuW(menu, MF_SEPARATOR, 0, null());

        let exit_label = wide("Thoát");
        AppendMenuW(menu, MF_STRING, CMD_EXIT, exit_label.as_ptr());

        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        SetForegroundWindow(hwnd);
        TrackPopupMenu(
            menu,
            TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            0,
            hwnd,
            null(),
        );
        DestroyMenu(menu);
    }
}

fn eval_js(script: &str) {
    APP.with(|cell| {
        if let Some(s) = cell.borrow().as_ref() {
            if let Some(wv) = s.webview.as_ref() {
                let _ = wv.evaluate_script(script);
            }
        }
    });
}

fn handle_command(hwnd: HWND, cmd: usize) {
    match cmd {
        CMD_TOGGLE_NIGHT => {
            let next = APP.with(|cell| {
                let mut b = cell.borrow_mut();
                let s = b.as_mut().unwrap();
                s.is_night = !s.is_night;
                s.is_night
            });
            eval_js(&format!("window.setNightMode({next})"));
        }
        CMD_MODE_WALLPAPER => {
            let actual = apply_mode(hwnd, true);
            APP.with(|cell| {
                if let Some(s) = cell.borrow_mut().as_mut() {
                    s.wallpaper_mode = actual;
                }
            });
        }
        CMD_MODE_WINDOW => {
            apply_mode(hwnd, false);
            APP.with(|cell| {
                if let Some(s) = cell.borrow_mut().as_mut() {
                    s.wallpaper_mode = false;
                }
            });
        }
        CMD_EXIT => unsafe {
            DestroyWindow(hwnd);
        },
        c if c >= CMD_VOL_BASE && c <= CMD_VOL_BASE + 100 => {
            let v = (c - CMD_VOL_BASE) as i32;
            APP.with(|cell| {
                if let Some(s) = cell.borrow_mut().as_mut() {
                    s.volume = v;
                }
            });
            eval_js(&format!("window.setMasterVolume({:.2})", v as f32 / 100.0));
        }
        _ => {}
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_SIZE => {
            let w = (lparam & 0xFFFF) as u32;
            let h = ((lparam >> 16) & 0xFFFF) as u32;
            if w > 0 && h > 0 {
                APP.with(|cell| {
                    if let Some(s) = cell.borrow().as_ref() {
                        if let Some(wv) = s.webview.as_ref() {
                            let _ = wv.set_bounds(Rect {
                                position: PhysicalPosition::new(0, 0).into(),
                                size: PhysicalSize::new(w, h).into(),
                            });
                        }
                    }
                });
            }
            0
        }
        WM_DESKTOP_CLICK => {
            let x = (lparam & 0xFFFF) as u16 as i16 as i32;
            let y = ((lparam >> 16) & 0xFFFF) as u16 as i16 as i32;
            eval_js(&format!("window.handleDesktopClick?.({x},{y})"));
            0
        }
        WM_TRAY => {
            match lparam as u32 {
                WM_RBUTTONUP => show_tray_menu(hwnd),
                WM_LBUTTONDBLCLK => handle_command(hwnd, CMD_TOGGLE_NIGHT),
                _ => {}
            }
            0
        }
        WM_COMMAND => {
            handle_command(hwnd, wparam & 0xFFFF);
            0
        }
        WM_DESTROY => {
            remove_mouse_hook();
            remove_tray_icon(hwnd);
            APP.with(|cell| {
                *cell.borrow_mut() = None;
            });
            refresh_desktop_wallpaper();
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn main() {
    unsafe {
        // Single-instance guard
        let mtx_name = wide("ChristmasWallpaper_Rust_SingleInstance");
        let _mutex = CreateMutexW(null(), 1, mtx_name.as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return;
        }

        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32);
        enable_win11_dark_menus();

        let start_window = std::env::args().any(|a| a.eq_ignore_ascii_case("--window"));
        let hinst = GetModuleHandleW(null());
        let icon = load_app_icon();
        let big_icon = load_app_icon_sized(GetSystemMetrics(SM_CXICON).max(32));
        let cls_name = wide("ChristmasWallpaperRustClass");
        let title = wide("Christmas Live Wallpaper");

        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: big_icon,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: CreateSolidBrush(0x001D110B), // #0b111d (BGR)
            lpszMenuName: null(),
            lpszClassName: cls_name.as_ptr(),
            hIconSm: icon,
        };
        RegisterClassExW(&wc);

        let (sx, sy, sw, sh) = primary_screen_rect();
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            cls_name.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_VISIBLE | WS_CLIPCHILDREN,
            sx,
            sy,
            sw,
            sh,
            null_mut(),
            null_mut(),
            hinst,
            null(),
        );
        if hwnd.is_null() {
            return;
        }
        MAIN_HWND.store(hwnd as isize, Ordering::Relaxed);

        let data_dir = std::env::var_os("LOCALAPPDATA")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("ChristmasWallpaper");
        let mut web_ctx = WebContext::new(Some(data_dir));

        let wrapper = HwndWrapper(hwnd);
        let webview_res = WebViewBuilder::new_with_web_context(&mut web_ctx)
            .with_html(HTML_CONTENT.replace("<script src=\"gallery.js\"></script>",
                &format!("<script>{GALLERY_JS}</script>")))
            .with_autoplay(true)
            .with_devtools(false)
            .with_bounds(Rect {
                position: PhysicalPosition::new(0, 0).into(),
                size: PhysicalSize::new(sw as u32, sh as u32).into(),
            })
            .with_ipc_handler(|req| {
                let body = req.body();
                if body == "exit" {
                    let hwnd = MAIN_HWND.load(Ordering::Relaxed) as HWND;
                    PostMessageW(hwnd, WM_COMMAND, CMD_EXIT, 0);
                } else if let Some(id) = body.strip_prefix("photo:") {
                    if let Ok(id) = id.parse::<usize>() { deliver_photo(id); }
                } else if body == "night:1" || body == "night:0" {
                    let is_night = body == "night:1";
                    APP.with(|cell| {
                        if let Some(s) = cell.borrow_mut().as_mut() {
                            s.is_night = is_night;
                        }
                    });
                }
            })
            .build_as_child(&wrapper);

        let webview = match webview_res {
            Ok(wv) => wv,
            Err(e) => {
                let msg = wide(&format!("Không khởi tạo được WebView2 Runtime:\n{e}"));
                MessageBoxW(hwnd, msg.as_ptr(), title.as_ptr(), MB_OK | MB_ICONERROR);
                DestroyWindow(hwnd);
                return;
            }
        };

        let actual_wallpaper = apply_mode(hwnd, !start_window);
        add_tray_icon(hwnd, icon);

        APP.with(|cell| {
            *cell.borrow_mut() = Some(AppState {
                _hwnd: hwnd,
                webview: Some(webview),
                _web_context: Some(web_ctx),
                wallpaper_mode: actual_wallpaper,
                is_night: false,
                volume: 75,
            });
        });

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        CoUninitialize();
    }
}
