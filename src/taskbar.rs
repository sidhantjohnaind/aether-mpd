#[cfg(target_os = "windows")]
mod windows_impl {
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskbarCommand {
    Previous,
    TogglePlay,
    Next,
    VolumeUp,
    VolumeDown,
    ToggleMini,
}

#[repr(C)]
struct GUID {
    data1: u32,
    data2: u16,
    data3: u16,
    data4: [u8; 8],
}

const CLSID_TASKBAR_LIST: GUID = GUID {
    data1: 0x56FDF344,
    data2: 0xFD6D,
    data3: 0x11d0,
    data4: [0x95, 0x8A, 0x00, 0x60, 0x97, 0xC9, 0xA0, 0x90],
};

const IID_ITASKBAR_LIST3: GUID = GUID {
    data1: 0xea1afb91,
    data2: 0x9e28,
    data3: 0x4b86,
    data4: [0x90, 0xe9, 0x9e, 0x9f, 0x8a, 0x5e, 0xef, 0xaf],
};

#[repr(C)]
#[allow(non_snake_case)]
struct THUMBBUTTON {
    dwMask: u32,
    iId: u32,
    iBitmap: u32,
    hIcon: *mut c_void,
    szTip: [u16; 260],
    dwFlags: u32,
}

#[repr(C)]
struct ICONINFO {
    f_icon: i32,
    x_hotspot: u32,
    y_hotspot: u32,
    hbm_mask: *mut c_void,
    hbm_color: *mut c_void,
}

#[repr(C)]
struct BITMAPINFOHEADER {
    bi_size: u32,
    bi_width: i32,
    bi_height: i32,
    bi_planes: u16,
    bi_bit_count: u16,
    bi_compression: u32,
    bi_size_image: u32,
    bi_xpels_per_meter: i32,
    bi_ypels_per_meter: i32,
    bi_clr_used: u32,
    bi_clr_important: u32,
}

#[link(name = "ole32")]
extern "system" {
    fn CoInitialize(pv_reserved: *mut c_void) -> i32;
    fn CoCreateInstance(
        rclsid: *const GUID,
        p_unk_outer: *mut c_void,
        dw_cls_context: u32,
        riid: *const GUID,
        ppv: *mut *mut c_void,
    ) -> i32;
}

#[link(name = "user32")]
#[allow(dead_code)]
extern "system" {
    fn EnumWindows(lp_enum_func: unsafe extern "system" fn(*mut c_void, isize) -> i32, l_param: isize) -> i32;
    fn GetWindowThreadProcessId(h_wnd: *mut c_void, lpdw_process_id: *mut u32) -> u32;
    fn GetCurrentProcessId() -> u32;
    fn IsWindowVisible(h_wnd: *mut c_void) -> i32;
    fn GetWindowTextW(h_wnd: *mut c_void, lp_string: *mut u16, n_max_count: i32) -> i32;
    fn GetClassNameW(h_wnd: *mut c_void, lp_class_name: *mut u16, n_max_count: i32) -> i32;
    fn IsWindow(h_wnd: *mut c_void) -> i32;
    fn GetWindowLongPtrW(h_wnd: *mut c_void, n_index: i32) -> isize;
    fn SetWindowLongPtrW(h_wnd: *mut c_void, n_index: i32, new_long: isize) -> isize;
    fn GetWindowRect(h_wnd: *mut c_void, lp_rect: *mut RECT) -> i32;
    fn GetSystemMetrics(n_index: i32) -> i32;
    fn IsZoomed(h_wnd: *mut c_void) -> i32;
    fn CreateIconIndirect(piconinfo: *const ICONINFO) -> *mut c_void;
    fn DestroyIcon(hicon: *mut c_void) -> i32;
    fn CreatePopupMenu() -> *mut c_void;
    fn AppendMenuW(hmenu: *mut c_void, u_flags: u32, u_id_new_item: usize, lp_new_item: *const u16) -> i32;
    fn TrackPopupMenuEx(hmenu: *mut c_void, u_flags: u32, x: i32, y: i32, hwnd: *mut c_void, lptpm: *mut c_void) -> i32;
    fn DestroyMenu(hmenu: *mut c_void) -> i32;
    fn GetCursorPos(lp_point: *mut POINT) -> i32;
    fn SetForegroundWindow(hwnd: *mut c_void) -> i32;
    fn PostMessageW(h_wnd: *mut c_void, msg: u32, w_param: usize, l_param: isize) -> i32;
    fn ScreenToClient(h_wnd: *mut c_void, lp_point: *mut POINT) -> i32;
    fn GetActiveWindow() -> *mut c_void;
    fn GetForegroundWindow() -> *mut c_void;
    fn SetWindowPos(hwnd: *mut c_void, hwnd_insert_after: *mut c_void, x: i32, y: i32, cx: i32, cy: i32, u_flags: u32) -> i32;
    fn RegisterHotKey(h_wnd: *mut c_void, id: i32, fs_modifiers: u32, vk: u32) -> i32;
    fn UnregisterHotKey(h_wnd: *mut c_void, id: i32) -> i32;
}

pub fn ensure_window_topmost(hwnd: *mut c_void) {
    if !hwnd.is_null() {
        unsafe {
            // HWND_TOPMOST = -1, SWP_NOSIZE = 0x0001, SWP_NOMOVE = 0x0002, SWP_NOACTIVATE = 0x0010
            SetWindowPos(hwnd, (-1isize) as *mut c_void, 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0010);
        }
    }
}

pub fn set_window_topmost(hwnd: *mut c_void, topmost: bool) {
    if !hwnd.is_null() {
        unsafe {
            // HWND_TOPMOST = -1, HWND_NOTOPMOST = -2
            let insert_after = if topmost { -1isize } else { -2isize } as *mut c_void;
            SetWindowPos(hwnd, insert_after, 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0010);
        }
    }
}

const MF_STRING: u32 = 0x0000;
const MF_POPUP: u32 = 0x0010;
const MF_CHECKED: u32 = 0x0008;
const MF_UNCHECKED: u32 = 0x0000;
const MF_SEPARATOR: u32 = 0x0800;
const MF_DISABLED: u32 = 0x0002;
const TPM_RETURNCMD: u32 = 0x0100;
const TPM_RIGHTBUTTON: u32 = 0x0002;
const TPM_BOTTOMALIGN: u32 = 0x0020;
const WM_NCRBUTTONUP: u32 = 0x00A5;
const WM_RBUTTONUP: u32 = 0x0205;

fn append_menu_item(hmenu: *mut c_void, flags: u32, id: usize, text: &str) {
    let mut utf16: Vec<u16> = text.encode_utf16().collect();
    utf16.push(0);
    unsafe {
        AppendMenuW(hmenu, flags, id, utf16.as_ptr());
    }
}

fn append_sub_menu(hmenu: *mut c_void, h_sub: *mut c_void, text: &str) {
    let mut utf16: Vec<u16> = text.encode_utf16().collect();
    utf16.push(0);
    unsafe {
        AppendMenuW(hmenu, MF_POPUP | MF_STRING, h_sub as usize, utf16.as_ptr());
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct RECT {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateBitmap(n_width: i32, n_height: i32, n_planes: u32, n_bit_count: u32, lp_bits: *const c_void) -> *mut c_void;
    fn CreateDIBSection(
        hdc: *mut c_void,
        pbmi: *const BITMAPINFOHEADER,
        usage: u32,
        ppv_bits: *mut *mut c_void,
        h_section: *mut c_void,
        offset: u32,
    ) -> *mut c_void;
    fn DeleteObject(ho: *mut c_void) -> i32;
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(hwnd: *mut c_void, dw_attribute: u32, pv_attribute: *const c_void, cb_attribute: u32) -> i32;
    fn DwmSetIconicThumbnail(hwnd: *mut c_void, hbmp: *mut c_void, dw_sit_flags: u32) -> i32;
    fn DwmInvalidateIconicBitmaps(hwnd: *mut c_void) -> i32;
}

#[link(name = "comctl32")]
extern "system" {
    fn SetWindowSubclass(
        hwnd: *mut c_void,
        pfn_subclass: unsafe extern "system" fn(*mut c_void, u32, usize, isize, usize, usize) -> isize,
        u_id_subclass: usize,
        dw_ref_data: usize,
    ) -> i32;
    fn DefSubclassProc(hwnd: *mut c_void, u_msg: u32, w_param: usize, l_param: isize) -> isize;
}

const WM_COMMAND: u32 = 0x0111;
const THBN_CLICKED: u16 = 0x1800;
const WM_GETMINMAXINFO: u32 = 0x0024;
const WM_NCHITTEST: u32 = 0x0084;
const WM_DWMSENDICONICTHUMBNAIL: u32 = 0x0323;
const WM_DWMSENDICONICLIVEPREVIEWBITMAP: u32 = 0x0326;

const HTCLIENT: isize = 1;
const HTLEFT: isize = 10;
const HTRIGHT: isize = 11;
const HTTOP: isize = 12;
const HTTOPLEFT: isize = 13;
const HTTOPRIGHT: isize = 14;
const HTBOTTOM: isize = 15;
const HTBOTTOMLEFT: isize = 16;
const HTBOTTOMRIGHT: isize = 17;

const DWMWA_FORCE_ICONIC_REPRESENTATION: u32 = 7;
const DWMWA_HAS_ICONIC_BITMAP: u32 = 10;

const BTN_ID_PREV: u32 = 101;
const BTN_ID_PLAY_PAUSE: u32 = 102;
const BTN_ID_NEXT: u32 = 103;

const WM_HOTKEY: u32 = 0x0312;
const MOD_ALT: u32 = 0x0001;
const MOD_CONTROL: u32 = 0x0002;
const MOD_NOREPEAT: u32 = 0x4000;

const VK_SPACE: u32 = 0x20;
const VK_LEFT: u32 = 0x25;
const VK_UP: u32 = 0x26;
const VK_RIGHT: u32 = 0x27;
const VK_DOWN: u32 = 0x28;
const VK_KEY_M: u32 = 0x4D;
const VK_MEDIA_NEXT_TRACK: u32 = 0xB0;
const VK_MEDIA_PREV_TRACK: u32 = 0xB1;
const VK_MEDIA_PLAY_PAUSE: u32 = 0xB3;

const HOTKEY_PLAY_PAUSE: i32 = 9001;
const HOTKEY_NEXT: i32 = 9002;
const HOTKEY_PREV: i32 = 9003;
const HOTKEY_VOL_UP: i32 = 9004;
const HOTKEY_VOL_DOWN: i32 = 9005;
const HOTKEY_TOGGLE_MINI: i32 = 9006;
const HOTKEY_MEDIA_PLAY_PAUSE: i32 = 9011;
const HOTKEY_MEDIA_NEXT: i32 = 9012;
const HOTKEY_MEDIA_PREV: i32 = 9013;

#[repr(C)]
struct POINT {
    x: i32,
    y: i32,
}

#[repr(C)]
struct MINMAXINFO {
    pt_reserved: POINT,
    pt_max_size: POINT,
    pt_max_position: POINT,
    pt_min_track_size: POINT,
    pt_max_track_size: POINT,
}

struct SubclassData {
    tx_cmd: Sender<TaskbarCommand>,
    current_cover: Arc<Mutex<Option<PathBuf>>>,
    layout_mode: Arc<AtomicU8>,
}

unsafe extern "system" fn taskbar_subclass_proc(
    hwnd: *mut c_void,
    u_msg: u32,
    w_param: usize,
    l_param: isize,
    _u_id_subclass: usize,
    dw_ref_data: usize,
) -> isize {
    let data_ptr = dw_ref_data as *mut SubclassData;
    if data_ptr.is_null() {
        return DefSubclassProc(hwnd, u_msg, w_param, l_param);
    }
    let data = &*data_ptr;

    match u_msg {
        WM_COMMAND => {
            let notification = ((w_param >> 16) & 0xFFFF) as u16;
            if notification == THBN_CLICKED {
                let btn_id = (w_param & 0xFFFF) as u32;
                match btn_id {
                    BTN_ID_PREV => {
                        let _ = data.tx_cmd.send(TaskbarCommand::Previous);
                        return 0;
                    }
                    BTN_ID_PLAY_PAUSE => {
                        let _ = data.tx_cmd.send(TaskbarCommand::TogglePlay);
                        return 0;
                    }
                    BTN_ID_NEXT => {
                        let _ = data.tx_cmd.send(TaskbarCommand::Next);
                        return 0;
                    }
                    _ => {}
                }
            }
        }
        WM_HOTKEY => {
            let id = w_param as i32;
            match id {
                HOTKEY_PLAY_PAUSE | HOTKEY_MEDIA_PLAY_PAUSE => {
                    let _ = data.tx_cmd.send(TaskbarCommand::TogglePlay);
                    return 0;
                }
                HOTKEY_NEXT | HOTKEY_MEDIA_NEXT => {
                    let _ = data.tx_cmd.send(TaskbarCommand::Next);
                    return 0;
                }
                HOTKEY_PREV | HOTKEY_MEDIA_PREV => {
                    let _ = data.tx_cmd.send(TaskbarCommand::Previous);
                    return 0;
                }
                HOTKEY_VOL_UP => {
                    let _ = data.tx_cmd.send(TaskbarCommand::VolumeUp);
                    return 0;
                }
                HOTKEY_VOL_DOWN => {
                    let _ = data.tx_cmd.send(TaskbarCommand::VolumeDown);
                    return 0;
                }
                HOTKEY_TOGGLE_MINI => {
                    let _ = data.tx_cmd.send(TaskbarCommand::ToggleMini);
                    return 0;
                }
                _ => {}
            }
        }
        WM_GETMINMAXINFO => {
            let mut rect = RECT::default();
            if GetWindowRect(hwnd, &mut rect) != 0 {
                let mode = data.layout_mode.load(Ordering::SeqCst);
                let mmi = &mut *(l_param as *mut MINMAXINFO);
                if mode == 1 {
                    // LineBar mode: freely resizable horizontally (min 420px, max screen width)
                    // and vertically (min 36px, max 120px)!
                    let screen_w = GetSystemMetrics(0);
                    mmi.pt_min_track_size.x = 420;
                    if screen_w > 0 {
                        mmi.pt_max_track_size.x = screen_w;
                    }
                    mmi.pt_min_track_size.y = 36;
                    mmi.pt_max_track_size.y = 120;
                    return 0;
                } else if mode == 2 {
                    // Compact Widget mode: STRICTLY lock to 520x136
                    mmi.pt_min_track_size.x = 520;
                    mmi.pt_max_track_size.x = 520;
                    mmi.pt_min_track_size.y = 136;
                    mmi.pt_max_track_size.y = 136;
                    return 0;
                } else {
                    // Full player mode: minimum 680x480
                    mmi.pt_min_track_size.x = 680;
                    mmi.pt_min_track_size.y = 480;
                    return 0;
                }
            }
            return DefSubclassProc(hwnd, u_msg, w_param, l_param);
        }
        WM_NCRBUTTONUP => {
            let mut pt = POINT {
                x: (l_param & 0xFFFF) as i16 as i32,
                y: ((l_param >> 16) & 0xFFFF) as i16 as i32,
            };
            unsafe {
                ScreenToClient(hwnd, &mut pt);
                let client_lparam = ((pt.y as isize & 0xFFFF) << 16) | (pt.x as isize & 0xFFFF);
                PostMessageW(hwnd, WM_RBUTTONUP, 0, client_lparam);
            }
            return 0;
        }
        WM_NCHITTEST => {
            let mut rect = RECT::default();
            if GetWindowRect(hwnd, &mut rect) != 0 {
                let mode = data.layout_mode.load(Ordering::SeqCst);
                let x = (l_param & 0xFFFF) as i16 as i32;
                let y = ((l_param >> 16) & 0xFFFF) as i16 as i32;

                if mode == 0 && IsZoomed(hwnd) == 0 {
                    let border = 8;
                    // Full player mode: all edges resizable
                    let on_left = x >= rect.left && x < rect.left + border;
                    let on_right = x <= rect.right && x > rect.right - border;
                    let on_top = y >= rect.top && y < rect.top + border;
                    let on_bottom = y <= rect.bottom && y > rect.bottom - border;

                    if on_top && on_left {
                        return HTTOPLEFT;
                    }
                    if on_top && on_right {
                        return HTTOPRIGHT;
                    }
                    if on_bottom && on_left {
                        return HTBOTTOMLEFT;
                    }
                    if on_bottom && on_right {
                        return HTBOTTOMRIGHT;
                    }
                    if on_left {
                        return HTLEFT;
                    }
                    if on_right {
                        return HTRIGHT;
                    }
                    if on_top {
                        return HTTOP;
                    }
                    if on_bottom {
                        return HTBOTTOM;
                    }
                } else if mode == 1 {
                    // Line Bar mode: generous 12px for horizontal resize, 5px for vertical resize
                    let border_lr = 12;
                    let border_tb = 5;
                    let on_left = x >= rect.left && x < rect.left + border_lr;
                    let on_right = x <= rect.right && x > rect.right - border_lr;
                    let on_top = y >= rect.top && y < rect.top + border_tb;
                    let on_bottom = y <= rect.bottom && y > rect.bottom - border_tb;

                    if on_top && on_left {
                        return HTTOPLEFT;
                    }
                    if on_top && on_right {
                        return HTTOPRIGHT;
                    }
                    if on_bottom && on_left {
                        return HTBOTTOMLEFT;
                    }
                    if on_bottom && on_right {
                        return HTBOTTOMRIGHT;
                    }
                    if on_left {
                        return HTLEFT;
                    }
                    if on_right {
                        return HTRIGHT;
                    }
                    if on_top {
                        return HTTOP;
                    }
                    if on_bottom {
                        return HTBOTTOM;
                    }
                    return HTCLIENT;
                } else {
                    // Compact Widget mode (mode == 2): strictly non-resizable
                    return HTCLIENT;
                }
            }
            return HTCLIENT;
        }
        WM_DWMSENDICONICTHUMBNAIL => {
            let max_w = ((l_param >> 16) & 0xFFFF) as u32; // HIWORD = max width
            let max_h = (l_param & 0xFFFF) as u32;         // LOWORD = max height

            if max_w > 0 && max_h > 0 {
                let cover_path = data.current_cover.lock().unwrap().clone();
                if let Some(hbmp) = render_thumbnail_hbitmap(cover_path.as_deref(), max_w, max_h) {
                    let _ = DwmSetIconicThumbnail(hwnd, hbmp, 0);
                    DeleteObject(hbmp);
                }
            }
            return 0;
        }
        WM_DWMSENDICONICLIVEPREVIEWBITMAP => {
            return DefSubclassProc(hwnd, u_msg, w_param, l_param);
        }
        _ => {}
    }

    DefSubclassProc(hwnd, u_msg, w_param, l_param)
}

fn to_utf16_buf(text: &str) -> [u16; 260] {
    let mut buf = [0u16; 260];
    let utf16: Vec<u16> = text.encode_utf16().collect();
    let len = utf16.len().min(259);
    buf[..len].copy_from_slice(&utf16[..len]);
    buf
}

fn create_rgba_icon(w: i32, h: i32, pixels: &[u8]) -> *mut c_void {
    let bih = BITMAPINFOHEADER {
        bi_size: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        bi_width: w,
        bi_height: -h, // top-down
        bi_planes: 1,
        bi_bit_count: 32,
        bi_compression: 0,
        bi_size_image: (w * h * 4) as u32,
        bi_xpels_per_meter: 0,
        bi_ypels_per_meter: 0,
        bi_clr_used: 0,
        bi_clr_important: 0,
    };

    let mut bits: *mut c_void = std::ptr::null_mut();
    let hbm_color = unsafe { CreateDIBSection(std::ptr::null_mut(), &bih, 0, &mut bits, std::ptr::null_mut(), 0) };
    if hbm_color.is_null() || bits.is_null() {
        return std::ptr::null_mut();
    }

    unsafe {
        std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits as *mut u8, (w * h * 4) as usize);
    }

    let mask_bytes = vec![0u8; ((w + 15) / 16 * 2 * h) as usize];
    let hbm_mask = unsafe { CreateBitmap(w, h, 1, 1, mask_bytes.as_ptr() as *const c_void) };

    let icon_info = ICONINFO {
        f_icon: 1,
        x_hotspot: 0,
        y_hotspot: 0,
        hbm_mask,
        hbm_color,
    };

    let hicon = unsafe { CreateIconIndirect(&icon_info) };
    unsafe {
        DeleteObject(hbm_color);
        DeleteObject(hbm_mask);
    }
    hicon
}

fn generate_nav_icons() -> (*mut c_void, *mut c_void, *mut c_void, *mut c_void) {
    let w = 24i32;
    let h = 24i32;

    // 1. Previous Track (|◀)
    let mut prev_pix = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let idx = ((y * w + x) * 4) as usize;
            let in_bar = x >= 5 && x <= 7 && y >= 5 && y <= 19;
            let in_tri = x >= 8 && x <= 18 && (y >= 12 - (x - 8) * 7 / 10) && (y <= 12 + (x - 8) * 7 / 10);
            if in_bar || in_tri {
                prev_pix[idx] = 255;     // B
                prev_pix[idx + 1] = 255; // G
                prev_pix[idx + 2] = 255; // R
                prev_pix[idx + 3] = 255; // A
            }
        }
    }

    // 2. Play Track (▶)
    let mut play_pix = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let idx = ((y * w + x) * 4) as usize;
            let in_tri = x >= 7 && x <= 18 && (y >= 12 - (18 - x) * 7 / 11) && (y <= 12 + (18 - x) * 7 / 11);
            if in_tri {
                play_pix[idx] = 255;
                play_pix[idx + 1] = 255;
                play_pix[idx + 2] = 255;
                play_pix[idx + 3] = 255;
            }
        }
    }

    // 3. Pause Track (⏸)
    let mut pause_pix = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let idx = ((y * w + x) * 4) as usize;
            let in_bar1 = x >= 7 && x <= 9 && y >= 5 && y <= 19;
            let in_bar2 = x >= 14 && x <= 16 && y >= 5 && y <= 19;
            if in_bar1 || in_bar2 {
                pause_pix[idx] = 255;
                pause_pix[idx + 1] = 255;
                pause_pix[idx + 2] = 255;
                pause_pix[idx + 3] = 255;
            }
        }
    }

    // 4. Next Track (▶|)
    let mut next_pix = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let idx = ((y * w + x) * 4) as usize;
            let in_tri = x >= 6 && x <= 16 && (y >= 12 - (16 - x) * 7 / 10) && (y <= 12 + (16 - x) * 7 / 10);
            let in_bar = x >= 17 && x <= 19 && y >= 5 && y <= 19;
            if in_tri || in_bar {
                next_pix[idx] = 255;
                next_pix[idx + 1] = 255;
                next_pix[idx + 2] = 255;
                next_pix[idx + 3] = 255;
            }
        }
    }

    (
        create_rgba_icon(w, h, &prev_pix),
        create_rgba_icon(w, h, &play_pix),
        create_rgba_icon(w, h, &pause_pix),
        create_rgba_icon(w, h, &next_pix),
    )
}

fn render_thumbnail_hbitmap(cover_path: Option<&Path>, max_w: u32, max_h: u32) -> Option<*mut c_void> {
    let side = max_w.min(max_h).min(300);
    if side < 16 {
        return None;
    }

    let img_rgba = if let Some(path) = cover_path {
        if path.exists() {
            if let Ok(bytes) = std::fs::read(path) {
                if let Ok(img) = image::load_from_memory(&bytes) {
                    let resized = img.thumbnail_exact(side, side);
                    Some(resized.to_rgba8())
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        }
    } else {
        None
    };

    let w = side as i32;
    let h = side as i32;
    let bih = BITMAPINFOHEADER {
        bi_size: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        bi_width: w,
        bi_height: -h, // top-down
        bi_planes: 1,
        bi_bit_count: 32,
        bi_compression: 0,
        bi_size_image: (w * h * 4) as u32,
        bi_xpels_per_meter: 0,
        bi_ypels_per_meter: 0,
        bi_clr_used: 0,
        bi_clr_important: 0,
    };

    let mut bits: *mut c_void = std::ptr::null_mut();
    let hbm = unsafe { CreateDIBSection(std::ptr::null_mut(), &bih, 0, &mut bits, std::ptr::null_mut(), 0) };
    if hbm.is_null() || bits.is_null() {
        return None;
    }

    let slice = unsafe { std::slice::from_raw_parts_mut(bits as *mut u8, (w * h * 4) as usize) };

    if let Some(rgba) = img_rgba {
        // Copy RGBA image to BGRA DIB section
        let raw = rgba.as_raw();
        for i in 0..(w * h) as usize {
            let src = i * 4;
            let dst = i * 4;
            slice[dst] = raw[src + 2];     // B
            slice[dst + 1] = raw[src + 1]; // G
            slice[dst + 2] = raw[src];     // R
            slice[dst + 3] = raw[src + 3]; // A
        }
    } else {
        // Draw sleek Aether emerald disc placeholder
        let cx = (w / 2) as f32;
        let cy = (h / 2) as f32;
        let r_max = (w as f32 * 0.44).min(h as f32 * 0.44);
        for y in 0..h {
            for x in 0..w {
                let dst = ((y * w + x) * 4) as usize;
                let dx = x as f32 - cx;
                let dy = y as f32 - cy;
                let dist = (dx * dx + dy * dy).sqrt();

                if dist <= r_max {
                    // Disc rings
                    let ring = (dist * 0.8).fract();
                    let val = if ring < 0.2 { 22 } else { 16 };
                    if dist <= r_max * 0.35 {
                        // Emerald label center
                        slice[dst] = 129;     // B
                        slice[dst + 1] = 185; // G (emerald)
                        slice[dst + 2] = 16;  // R
                        slice[dst + 3] = 255;
                    } else {
                        slice[dst] = val;
                        slice[dst + 1] = val;
                        slice[dst + 2] = val;
                        slice[dst + 3] = 255;
                    }
                } else {
                    // Dark background #0e0e12
                    slice[dst] = 18;
                    slice[dst + 1] = 14;
                    slice[dst + 2] = 14;
                    slice[dst + 3] = 255;
                }
            }
        }
    }

    Some(hbm)
}

pub struct TaskbarManager {
    hwnd: *mut c_void,
    taskbar_list: *mut c_void,
    icon_prev: *mut c_void,
    icon_play: *mut c_void,
    icon_pause: *mut c_void,
    icon_next: *mut c_void,
    current_cover: Arc<Mutex<Option<PathBuf>>>,
    layout_mode: Arc<AtomicU8>,
    rx_cmd: Receiver<TaskbarCommand>,
    buttons_added: bool,
    last_is_playing: Option<bool>,
    last_cover_path: Option<PathBuf>,
}

unsafe extern "system" fn enum_windows_proc(hwnd: *mut c_void, lparam: isize) -> i32 {
    let mut pid: u32 = 0;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if pid == GetCurrentProcessId() {
        let mut cls_buf = [0u16; 256];
        let cls_len = GetClassNameW(hwnd, cls_buf.as_mut_ptr(), 256);
        let cls = String::from_utf16_lossy(&cls_buf[..cls_len.max(0) as usize]);
        let vis = IsWindowVisible(hwnd);
        if vis != 0 && cls == "Window Class" {
            let out_ptr = lparam as *mut *mut c_void;
            *out_ptr = hwnd;
            return 0; // Stop enumeration: found real visible application window!
        }
    }
    1 // Continue
}

impl TaskbarManager {
    pub fn new() -> Option<Self> {
        unsafe {
            CoInitialize(std::ptr::null_mut());
        }

        let mut hwnd: *mut c_void = std::ptr::null_mut();
        unsafe {
            EnumWindows(enum_windows_proc, &mut hwnd as *mut _ as isize);
        }

        if hwnd.is_null() {
            // Window might not be created or visible yet on frame 0
            return None;
        }

        // Enable DWM Iconic Thumbnail representation for this window
        unsafe {
            let val: i32 = 1;
            DwmSetWindowAttribute(hwnd, DWMWA_FORCE_ICONIC_REPRESENTATION, &val as *const _ as *const c_void, 4);
            DwmSetWindowAttribute(hwnd, DWMWA_HAS_ICONIC_BITMAP, &val as *const _ as *const c_void, 4);
            DwmInvalidateIconicBitmaps(hwnd);

            // Enable DWM rounded corners (DWMWA_WINDOW_CORNER_PREFERENCE=33, DWMWCP_ROUND=2)
            // and subtle dark border (DWMWA_BORDER_COLOR=34) with native drop shadow
            let round_val: i32 = 2; // DWMWCP_ROUND
            DwmSetWindowAttribute(hwnd, 33, &round_val as *const _ as *const c_void, 4);
            let border_color: u32 = 0x0032323E; // Dark graphite border
            DwmSetWindowAttribute(hwnd, 34, &border_color as *const _ as *const c_void, 4);

            // Enable DWM Immersive Dark Mode (DWMWA_USE_IMMERSIVE_DARK_MODE = 20)
            let dark_mode_val: i32 = 1;
            DwmSetWindowAttribute(hwnd, 20, &dark_mode_val as *const _ as *const c_void, 4);

            // Enable Windows 11 System Backdrop (DWMWA_SYSTEMBACKDROP_TYPE = 38)
            // 3 = DWMSBT_TRANSIENTWINDOW (Acrylic frosted glass blur)
            let backdrop_acrylic: i32 = 3;
            let _ = DwmSetWindowAttribute(hwnd, 38, &backdrop_acrylic as *const _ as *const c_void, 4);

            // Ensure WS_THICKFRAME (0x00040000) is enabled in window style for native resize borders
            let style = GetWindowLongPtrW(hwnd, -16); // GWL_STYLE = -16
            SetWindowLongPtrW(hwnd, -16, style | 0x00040000);
        }

        // Register Global System Hotkeys:
        // Ctrl+Alt+Space: Play / Pause
        // Ctrl+Alt+Right: Next Track
        // Ctrl+Alt+Left: Previous Track
        // Ctrl+Alt+Up: Volume Up (+5%)
        // Ctrl+Alt+Down: Volume Down (-5%)
        // Ctrl+Alt+M: Toggle Mini Line Bar
        unsafe {
            let ctrl_alt = MOD_CONTROL | MOD_ALT | MOD_NOREPEAT;
            RegisterHotKey(hwnd, HOTKEY_PLAY_PAUSE, ctrl_alt, VK_SPACE);
            RegisterHotKey(hwnd, HOTKEY_NEXT, ctrl_alt, VK_RIGHT);
            RegisterHotKey(hwnd, HOTKEY_PREV, ctrl_alt, VK_LEFT);
            RegisterHotKey(hwnd, HOTKEY_VOL_UP, ctrl_alt, VK_UP);
            RegisterHotKey(hwnd, HOTKEY_VOL_DOWN, ctrl_alt, VK_DOWN);
            RegisterHotKey(hwnd, HOTKEY_TOGGLE_MINI, ctrl_alt, VK_KEY_M);

            RegisterHotKey(hwnd, HOTKEY_MEDIA_PLAY_PAUSE, MOD_NOREPEAT, VK_MEDIA_PLAY_PAUSE);
            RegisterHotKey(hwnd, HOTKEY_MEDIA_NEXT, MOD_NOREPEAT, VK_MEDIA_NEXT_TRACK);
            RegisterHotKey(hwnd, HOTKEY_MEDIA_PREV, MOD_NOREPEAT, VK_MEDIA_PREV_TRACK);
        }

        let (tx_cmd, rx_cmd) = channel();
        let current_cover = Arc::new(Mutex::new(None));
        let layout_mode = Arc::new(AtomicU8::new(0));

        let sub_data = Box::new(SubclassData {
            tx_cmd,
            current_cover: current_cover.clone(),
            layout_mode: layout_mode.clone(),
        });
        let sub_ptr = Box::into_raw(sub_data);

        unsafe {
            SetWindowSubclass(hwnd, taskbar_subclass_proc, 1001, sub_ptr as usize);
        }

        // Create TaskbarList3 instance
        let mut taskbar_list: *mut c_void = std::ptr::null_mut();
        let hr = unsafe {
            CoCreateInstance(
                &CLSID_TASKBAR_LIST,
                std::ptr::null_mut(),
                1, // CLSCTX_INPROC_SERVER
                &IID_ITASKBAR_LIST3,
                &mut taskbar_list,
            )
        };

        if !taskbar_list.is_null() {
            unsafe {
                let vtable = *(taskbar_list as *mut *mut usize);
                // HrInit is slot 3
                let hr_init: extern "system" fn(*mut c_void) -> i32 = std::mem::transmute(*vtable.add(3));
                let _ = hr_init(taskbar_list);
            }
        }

        let (icon_prev, icon_play, icon_pause, icon_next) = generate_nav_icons();

        Some(Self {
            hwnd,
            taskbar_list: if hr == 0 { taskbar_list } else { std::ptr::null_mut() },
            icon_prev,
            icon_play,
            icon_pause,
            icon_next,
            current_cover,
            layout_mode,
            rx_cmd,
            buttons_added: false,
            last_is_playing: None,
            last_cover_path: None,
        })
    }

    pub fn set_layout_mode(&self, mode: u8) {
        self.layout_mode.store(mode, Ordering::SeqCst);
    }

    #[allow(dead_code)]
    pub fn show_native_context_menu(
        &self,
        title: &str,
        artist: &str,
        album: &str,
        is_random: bool,
        is_repeat: bool,
        is_muted: bool,
        is_aot: bool,
        mode: u8,
        theme_idx: u8,
        dock_mode: u8,
    ) -> Option<u32> {
        show_native_context_menu(
            Some(self.hwnd),
            title,
            artist,
            album,
            is_random,
            is_repeat,
            is_muted,
            is_aot,
            mode,
            theme_idx,
            dock_mode,
        )
    }

    pub fn hwnd(&self) -> *mut c_void {
        self.hwnd
    }

    pub fn poll_commands(&self) -> Vec<TaskbarCommand> {
        let mut cmds = Vec::new();
        while let Ok(cmd) = self.rx_cmd.try_recv() {
            cmds.push(cmd);
        }
        cmds
    }

    pub fn update_progress(&mut self, is_playing: bool, is_paused: bool, elapsed_secs: u64, total_secs: u64) {
        if self.taskbar_list.is_null() {
            return;
        }
        unsafe {
            let vtable = *(self.taskbar_list as *mut *mut usize);
            // SetProgressValue is slot 9
            let set_progress_value: extern "system" fn(*mut c_void, *mut c_void, u64, u64) -> i32 =
                std::mem::transmute(*vtable.add(9));
            // SetProgressState is slot 10
            let set_progress_state: extern "system" fn(*mut c_void, *mut c_void, u32) -> i32 =
                std::mem::transmute(*vtable.add(10));

            if total_secs > 0 {
                if is_playing {
                    let _ = set_progress_state(self.taskbar_list, self.hwnd, 0x2); // TBPF_NORMAL (green)
                    let _ = set_progress_value(self.taskbar_list, self.hwnd, elapsed_secs, total_secs);
                } else if is_paused {
                    let _ = set_progress_state(self.taskbar_list, self.hwnd, 0x8); // TBPF_PAUSED (yellow)
                    let _ = set_progress_value(self.taskbar_list, self.hwnd, elapsed_secs, total_secs);
                } else {
                    let _ = set_progress_state(self.taskbar_list, self.hwnd, 0x0); // TBPF_NOPROGRESS
                }
            } else {
                let _ = set_progress_state(self.taskbar_list, self.hwnd, 0x0); // TBPF_NOPROGRESS
            }
        }
    }

    pub fn sync(&mut self, is_playing: bool, cover_path: Option<&Path>) {
        // 1. Update thumbnail cache and notify DWM if cover path changed
        let path_changed = self.last_cover_path.as_deref() != cover_path;
        if path_changed {
            self.last_cover_path = cover_path.map(|p| p.to_path_buf());
            *self.current_cover.lock().unwrap() = self.last_cover_path.clone();
            unsafe {
                DwmInvalidateIconicBitmaps(self.hwnd);
            }
        }

        // 2. Add or update thumbnail buttons
        if self.taskbar_list.is_null() {
            return;
        }

        if !self.buttons_added {
            let mut buttons = [
                THUMBBUTTON {
                    dwMask: 0x2 | 0x4 | 0x8, // THB_ICON | THB_TOOLTIP | THB_FLAGS
                    iId: BTN_ID_PREV,
                    iBitmap: 0,
                    hIcon: self.icon_prev,
                    szTip: to_utf16_buf("Previous Track"),
                    dwFlags: 0,
                },
                THUMBBUTTON {
                    dwMask: 0x2 | 0x4 | 0x8,
                    iId: BTN_ID_PLAY_PAUSE,
                    iBitmap: 0,
                    hIcon: if is_playing { self.icon_pause } else { self.icon_play },
                    szTip: to_utf16_buf(if is_playing { "Pause" } else { "Play" }),
                    dwFlags: 0,
                },
                THUMBBUTTON {
                    dwMask: 0x2 | 0x4 | 0x8,
                    iId: BTN_ID_NEXT,
                    iBitmap: 0,
                    hIcon: self.icon_next,
                    szTip: to_utf16_buf("Next Track"),
                    dwFlags: 0,
                },
            ];

            unsafe {
                let ex_style = GetWindowLongPtrW(self.hwnd, -20);
                if (ex_style & 0x00040000) == 0 {
                    SetWindowLongPtrW(self.hwnd, -20, ex_style | 0x00040000);
                }

                let vtable = *(self.taskbar_list as *mut *mut usize);
                // ThumbBarAddButtons is slot 15 (0-indexed)
                let thumb_bar_add: extern "system" fn(*mut c_void, *mut c_void, u32, *mut THUMBBUTTON) -> i32 =
                    std::mem::transmute(*vtable.add(15));
                let res = thumb_bar_add(self.taskbar_list, self.hwnd, 3, buttons.as_mut_ptr());
                if res == 0 {
                    self.buttons_added = true;
                    self.last_is_playing = Some(is_playing);
                }
            }
        } else if self.last_is_playing != Some(is_playing) {
            self.last_is_playing = Some(is_playing);
            let mut update_btn = THUMBBUTTON {
                dwMask: 0x2 | 0x4 | 0x8,
                iId: BTN_ID_PLAY_PAUSE,
                iBitmap: 0,
                hIcon: if is_playing { self.icon_pause } else { self.icon_play },
                szTip: to_utf16_buf(if is_playing { "Pause" } else { "Play" }),
                dwFlags: 0,
            };

            unsafe {
                let vtable = *(self.taskbar_list as *mut *mut usize);
                // ThumbBarUpdateButtons is slot 16 (0-indexed)
                let thumb_bar_update: extern "system" fn(*mut c_void, *mut c_void, u32, *mut THUMBBUTTON) -> i32 =
                    std::mem::transmute(*vtable.add(16));
                let _ = thumb_bar_update(self.taskbar_list, self.hwnd, 1, &mut update_btn);
            }
        }
    }
}

pub fn show_native_context_menu(
    hwnd_opt: Option<*mut c_void>,
    title: &str,
    artist: &str,
    album: &str,
    is_random: bool,
    is_repeat: bool,
    is_muted: bool,
    is_aot: bool,
    mode: u8,
    theme_idx: u8,
    dock_mode: u8,
) -> Option<u32> {
    unsafe {
        let hwnd = hwnd_opt.unwrap_or_else(|| {
            let active = GetActiveWindow();
            if !active.is_null() {
                active
            } else {
                GetForegroundWindow()
            }
        });

        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);

        let hmenu = CreatePopupMenu();
        if hmenu.is_null() {
            return None;
        }

        // Header: Track title, artist and album (read-only/disabled, truncated cleanly)
        let raw_header = if !album.is_empty() && album != "Unknown Album" {
            format!("{}  •  {}  ({})", title, artist, album)
        } else {
            format!("{}  •  {}", title, artist)
        };
        let header: String = if raw_header.chars().count() > 52 {
            let mut s: String = raw_header.chars().take(51).collect();
            s.push('…');
            s
        } else {
            raw_header
        };
        append_menu_item(hmenu, MF_STRING | MF_DISABLED, 0, &header);
        append_menu_item(hmenu, MF_SEPARATOR, 0, "");

        // Playback
        let shuf_flag = if is_random { MF_CHECKED } else { MF_UNCHECKED };
        append_menu_item(hmenu, MF_STRING | shuf_flag, 1, "Shuffle\t(R)");

        let rep_flag = if is_repeat { MF_CHECKED } else { MF_UNCHECKED };
        append_menu_item(hmenu, MF_STRING | rep_flag, 2, "Repeat\t(L)");

        append_menu_item(hmenu, MF_STRING, 3, "Previous Track\t(P)");
        append_menu_item(hmenu, MF_STRING, 4, "Play / Pause\t(Space)");
        append_menu_item(hmenu, MF_STRING, 5, "Next Track\t(N)");
        append_menu_item(hmenu, MF_SEPARATOR, 0, "");

        // Audio
        let mute_text = if is_muted { "Unmute Audio\t(M)" } else { "Mute Audio\t(M)" };
        append_menu_item(hmenu, MF_STRING, 6, mute_text);
        append_menu_item(hmenu, MF_SEPARATOR, 0, "");

        // Window & Layout
        let aot_flag = if is_aot { MF_CHECKED } else { MF_UNCHECKED };
        append_menu_item(hmenu, MF_STRING | aot_flag, 7, "Always on Top");

        match mode {
            0 => {
                // Full player mode
                append_menu_item(hmenu, MF_STRING, 8, "Switch to Ultra-Thin Line Bar\t(F12)");
                let above_taskbar_flag = if dock_mode != 0 { MF_CHECKED } else { MF_UNCHECKED };
                append_menu_item(hmenu, MF_STRING | above_taskbar_flag, 18, "Dock on Top of Taskbar (Above Taskbar)");
                let top_flag = if dock_mode == 0 { MF_CHECKED } else { MF_UNCHECKED };
                append_menu_item(hmenu, MF_STRING | top_flag, 19, "Dock Line Bar at Screen Top");
                append_menu_item(hmenu, MF_STRING, 11, "Switch to Compact Widget");
            }
            1 => {
                // Line bar mode
                append_menu_item(hmenu, MF_STRING, 11, "Switch to Compact Widget\t(Tab)");
                append_menu_item(hmenu, MF_STRING, 9, "Restore Full Player\t(Esc / F12)");
                append_menu_item(hmenu, MF_SEPARATOR, 0, "");

                // Bar Placement & Sizing Submenu
                let h_sub = CreatePopupMenu();
                if !h_sub.is_null() {
                    let above_taskbar_flag = if dock_mode != 0 { MF_CHECKED } else { MF_UNCHECKED };
                    append_menu_item(h_sub, MF_STRING | above_taskbar_flag, 18, "Dock on Top of Taskbar (Resting on Taskbar — Always Visible)");
                    let top_flag = if dock_mode == 0 { MF_CHECKED } else { MF_UNCHECKED };
                    append_menu_item(h_sub, MF_STRING | top_flag, 19, "Dock at Screen Top");
                    append_menu_item(h_sub, MF_SEPARATOR, 0, "");
                    append_menu_item(h_sub, MF_STRING, 12, "Full Screen Width (100%)");
                    append_menu_item(h_sub, MF_STRING, 13, "Wide Width (1200 px)");
                    append_menu_item(h_sub, MF_STRING, 14, "Medium Width (850 px)");
                    append_menu_item(h_sub, MF_STRING, 15, "Compact Width (580 px)");
                    append_menu_item(h_sub, MF_SEPARATOR, 0, "");
                    append_menu_item(h_sub, MF_STRING, 16, "Center Bar Horizontally");
                    append_sub_menu(hmenu, h_sub, "Bar Placement & Width");
                }
            }
            _ => {
                // Compact widget mode
                append_menu_item(hmenu, MF_STRING, 8, "Switch to Ultra-Thin Line Bar\t(Tab)");
                append_menu_item(hmenu, MF_STRING, 9, "Restore Full Player\t(Esc / F12)");
            }
        }
        append_menu_item(hmenu, MF_SEPARATOR, 0, "");

        // Themes Submenu
        let h_theme_sub = CreatePopupMenu();
        if !h_theme_sub.is_null() {
            let t_flag = |id: u8| if theme_idx == id { MF_CHECKED } else { MF_UNCHECKED };
            append_menu_item(h_theme_sub, MF_STRING | t_flag(0), 20, "Emerald Dark (Default)");
            append_menu_item(h_theme_sub, MF_STRING | t_flag(1), 21, "Cyber Neon");
            append_menu_item(h_theme_sub, MF_STRING | t_flag(2), 22, "Nordic Frost");
            append_menu_item(h_theme_sub, MF_STRING | t_flag(3), 23, "Rosé Pine");
            append_menu_item(h_theme_sub, MF_STRING | t_flag(4), 24, "OLED Pure Black");
            append_menu_item(h_theme_sub, MF_STRING | t_flag(5), 25, "Synthwave Sunset");
            append_menu_item(h_theme_sub, MF_STRING | t_flag(6), 26, "Warm Gruvbox");
            append_menu_item(h_theme_sub, MF_SEPARATOR, 0, "");
            append_menu_item(h_theme_sub, MF_STRING | t_flag(7), 27, "Custom Accent Theme");

            let h_cust_sub = CreatePopupMenu();
            if !h_cust_sub.is_null() {
                append_menu_item(h_cust_sub, MF_STRING, 30, "Electric Violet (Purple)");
                append_menu_item(h_cust_sub, MF_STRING, 31, "Sunset Coral (Orange)");
                append_menu_item(h_cust_sub, MF_STRING, 32, "Golden Amber (Gold)");
                append_menu_item(h_cust_sub, MF_STRING, 33, "Crimson Ruby (Red)");
                append_menu_item(h_cust_sub, MF_STRING, 34, "Mint Emerald (Green)");
                append_menu_item(h_cust_sub, MF_STRING, 35, "Sky Cyan (Blue)");
                append_menu_item(h_cust_sub, MF_STRING, 36, "Hot Pink (Magenta)");
                append_sub_menu(h_theme_sub, h_cust_sub, "Choose Custom Accent");
            }
            append_sub_menu(hmenu, h_theme_sub, "Themes");
        }
        append_menu_item(hmenu, MF_SEPARATOR, 0, "");

        // Exit
        append_menu_item(hmenu, MF_STRING, 10, "Close Application");

        if !hwnd.is_null() {
            SetForegroundWindow(hwnd);
        }
        let screen_h = GetSystemMetrics(1);
        let align_flag = if screen_h > 0 && pt.y > screen_h / 2 { TPM_BOTTOMALIGN } else { 0 };
        let cmd = TrackPopupMenuEx(
            hmenu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON | align_flag,
            pt.x,
            pt.y,
            if !hwnd.is_null() { hwnd } else { std::ptr::null_mut() },
            std::ptr::null_mut(),
        );
        if !hwnd.is_null() {
            PostMessageW(hwnd, 0, 0, 0); // WM_NULL to release menu capture
        }
        DestroyMenu(hmenu);

        if cmd > 0 {
            Some(cmd as u32)
        } else {
            None
        }
    }
}

impl Drop for TaskbarManager {
    fn drop(&mut self) {
        unsafe {
            for id in [
                HOTKEY_PLAY_PAUSE,
                HOTKEY_NEXT,
                HOTKEY_PREV,
                HOTKEY_VOL_UP,
                HOTKEY_VOL_DOWN,
                HOTKEY_TOGGLE_MINI,
                HOTKEY_MEDIA_PLAY_PAUSE,
                HOTKEY_MEDIA_NEXT,
                HOTKEY_MEDIA_PREV,
            ] {
                UnregisterHotKey(self.hwnd, id);
            }
            if !self.icon_prev.is_null() {
                DestroyIcon(self.icon_prev);
            }
            if !self.icon_play.is_null() {
                DestroyIcon(self.icon_play);
            }
            if !self.icon_pause.is_null() {
                DestroyIcon(self.icon_pause);
            }
            if !self.icon_next.is_null() {
                DestroyIcon(self.icon_next);
            }
            if !self.taskbar_list.is_null() {
                let vtable = *(self.taskbar_list as *mut *mut usize);
                // Release is slot 2
                let release: extern "system" fn(*mut c_void) -> u32 = std::mem::transmute(*vtable.add(2));
                release(self.taskbar_list);
            }
        }
    }
}
}

#[cfg(target_os = "windows")]
pub use windows_impl::*;

#[cfg(not(target_os = "windows"))]
#[allow(dead_code)]
mod non_windows_impl {
    use std::path::Path;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum TaskbarCommand {
        Previous,
        TogglePlay,
        Next,
        VolumeUp,
        VolumeDown,
        ToggleMini,
    }

    pub struct TaskbarManager;

    impl TaskbarManager {
        pub fn new() -> Option<Self> {
            None
        }
        pub fn poll_commands(&self) -> Vec<TaskbarCommand> {
            Vec::new()
        }
        pub fn update_progress(&mut self, _is_playing: bool, _is_paused: bool, _elapsed_secs: u64, _total_secs: u64) {}
        pub fn sync(&mut self, _is_playing: bool, _cover_path: Option<&Path>) {}
        pub fn hwnd(&self) -> *mut std::ffi::c_void {
            std::ptr::null_mut()
        }
        pub fn set_layout_mode(&self, _mode: u8) {}
        pub fn show_native_context_menu(
            &self,
            _title: &str,
            _artist: &str,
            _album: &str,
            _is_random: bool,
            _is_repeat: bool,
            _is_muted: bool,
            _is_aot: bool,
            _mode: u8,
            _theme_idx: u8,
            _dock_mode: u8,
        ) -> Option<u32> {
            None
        }
    }

    pub fn show_native_context_menu(
        _hwnd_opt: Option<*mut std::ffi::c_void>,
        _title: &str,
        _artist: &str,
        _album: &str,
        _is_random: bool,
        _is_repeat: bool,
        _is_muted: bool,
        _is_aot: bool,
        _mode: u8,
        _theme_idx: u8,
        _dock_mode: u8,
    ) -> Option<u32> {
        None
    }

    pub fn ensure_window_topmost(_hwnd: *mut std::ffi::c_void) {}
    pub fn set_window_topmost(_hwnd: *mut std::ffi::c_void, _topmost: bool) {}
}

#[cfg(not(target_os = "windows"))]
pub use non_windows_impl::*;

