//! Объявления Win32 и маленькие безопасные обёртки.
use std::ffi::c_void;

pub type H = isize;
pub const HKCU: H = 0x8000_0001u32 as i32 as isize;

#[repr(C)]
pub struct WndClass {
    pub style: u32,
    pub proc_: Option<unsafe extern "system" fn(H, u32, usize, isize) -> isize>,
    pub cls_extra: i32,
    pub wnd_extra: i32,
    pub instance: H,
    pub icon: H,
    pub cursor: H,
    pub background: H,
    pub menu: *const u16,
    pub class: *const u16,
}

#[repr(C)]
pub struct Msg {
    pub hwnd: H,
    pub message: u32,
    pub wparam: usize,
    pub lparam: isize,
    pub time: u32,
    pub x: i32,
    pub y: i32,
}

#[repr(C)]
pub struct IccEx {
    pub size: u32,
    pub classes: u32,
}

#[link(name = "user32")]
extern "system" {
    pub fn RegisterClassW(c: *const WndClass) -> u16;
    pub fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: H, menu: H, inst: H, param: *const c_void) -> H;
    pub fn DefWindowProcW(h: H, m: u32, w: usize, l: isize) -> isize;
    pub fn GetMessageW(msg: *mut Msg, h: H, min: u32, max: u32) -> i32;
    pub fn TranslateMessage(msg: *const Msg) -> i32;
    pub fn DispatchMessageW(msg: *const Msg) -> isize;
    pub fn IsDialogMessageW(h: H, msg: *mut Msg) -> i32;
    pub fn PostQuitMessage(code: i32);
    pub fn SendMessageW(h: H, m: u32, w: usize, l: isize) -> isize;
    pub fn SendMessageTimeoutW(h: H, m: u32, w: usize, l: isize, flags: u32, timeout: u32, result: *mut usize) -> isize;
    pub fn SetWindowTextW(h: H, text: *const u16) -> i32;
    pub fn UpdateWindow(h: H) -> i32;
    pub fn MessageBoxW(h: H, text: *const u16, title: *const u16, flags: u32) -> i32;
    pub fn LoadImageW(inst: H, name: *const u16, kind: u32, w: i32, h: i32, flags: u32) -> H;
    pub fn LoadCursorW(inst: H, name: usize) -> H;
    pub fn SetProcessDPIAware() -> i32;
    pub fn SystemParametersInfoW(action: u32, param: u32, data: *mut c_void, flags: u32) -> i32;
    pub fn FindWindowExW(parent: H, after: H, class: *const u16, title: *const u16) -> H;
}

#[link(name = "gdi32")]
extern "system" {
    pub fn CreateSolidBrush(color: u32) -> H;
    pub fn SetBkColor(dc: H, color: u32) -> u32;
    pub fn SetTextColor(dc: H, color: u32) -> u32;
    pub fn CreateFontW(h: i32, w: i32, esc: i32, orient: i32, weight: i32, italic: u32, underline: u32, strike: u32, charset: u32, out: u32, clip: u32, quality: u32, pitch: u32, face: *const u16) -> H;
}

#[link(name = "comctl32")]
extern "system" {
    pub fn InitCommonControlsEx(icc: *const IccEx) -> i32;
}

#[link(name = "advapi32")]
extern "system" {
    fn RegOpenKeyExW(key: H, sub: *const u16, opt: u32, access: u32, out: *mut H) -> i32;
    fn RegQueryValueExW(key: H, name: *const u16, reserved: *mut u32, kind: *mut u32, data: *mut u8, size: *mut u32) -> i32;
    fn RegCreateKeyExW(key: H, sub: *const u16, reserved: u32, class: *const u16, opt: u32, access: u32, sec: *const c_void, out: *mut H, disp: *mut u32) -> i32;
    fn RegSetValueExW(key: H, name: *const u16, reserved: u32, kind: u32, data: *const u8, size: u32) -> i32;
    fn RegDeleteKeyValueW(key: H, sub: *const u16, name: *const u16) -> i32;
    fn RegCloseKey(key: H) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    pub fn GetModuleHandleW(name: *const u16) -> H;
    pub fn LoadLibraryW(name: *const u16) -> H;
    pub fn GetProcAddress(module: H, name: *const u8) -> *const c_void;
    pub fn CreateMutexW(sec: *const c_void, owner: i32, name: *const u16) -> H;
    pub fn OpenMutexW(access: u32, inherit: i32, name: *const u16) -> H;
    pub fn CreateEventW(sec: *const c_void, manual: i32, initial: i32, name: *const u16) -> H;
    pub fn SetEvent(h: H) -> i32;
    pub fn ResetEvent(h: H) -> i32;
    pub fn WaitForSingleObject(h: H, ms: u32) -> u32;
    pub fn CloseHandle(h: H) -> i32;
    pub fn GetFileAttributesW(path: *const u16) -> u32;
    pub fn SetFileAttributesW(path: *const u16, attr: u32) -> i32;
    pub fn ExpandEnvironmentStringsW(src: *const u16, dst: *mut u16, size: u32) -> u32;
    pub fn MultiByteToWideChar(page: u32, flags: u32, src: *const u8, src_len: i32, dst: *mut u16, dst_len: i32) -> i32;
}

#[link(name = "shell32")]
extern "system" {
    pub fn SHGetFolderPathW(h: H, csidl: i32, token: H, flags: u32, path: *mut u16) -> i32;
    pub fn SHChangeNotify(event: i32, flags: u32, a: *const c_void, b: *const c_void);
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

pub fn from_wide(s: &[u16]) -> String {
    let end = s.iter().position(|&c| c == 0).unwrap_or(s.len());
    String::from_utf16_lossy(&s[..end])
}

/// Ok(None), если параметра нет.
pub fn reg_read(path: &str, name: &str) -> Result<Option<(u32, Vec<u8>)>, String> {
    let (p, n) = (wide(path), wide(name));
    unsafe {
        let mut key = 0;
        match RegOpenKeyExW(HKCU, p.as_ptr(), 0, 0x20019, &mut key) {
            0 => {}
            2 => return Ok(None),
            e => return Err(format!("Реестр {path}: ошибка {e}")),
        }
        let (mut kind, mut size) = (0u32, 0u32);
        let mut rc = RegQueryValueExW(key, n.as_ptr(), std::ptr::null_mut(), &mut kind, std::ptr::null_mut(), &mut size);
        let mut data = vec![0u8; size as usize];
        if rc == 0 {
            rc = RegQueryValueExW(key, n.as_ptr(), std::ptr::null_mut(), &mut kind, data.as_mut_ptr(), &mut size);
        }
        RegCloseKey(key);
        match rc {
            0 => Ok(Some((kind, data))),
            2 => Ok(None),
            e => Err(format!("Реестр {path}: ошибка {e}")),
        }
    }
}

pub fn reg_write(path: &str, name: &str, kind: u32, data: &[u8]) -> Result<(), String> {
    let (p, n) = (wide(path), wide(name));
    unsafe {
        let mut key = 0;
        let rc = RegCreateKeyExW(HKCU, p.as_ptr(), 0, std::ptr::null(), 0, 0x20006, std::ptr::null(), &mut key, std::ptr::null_mut());
        if rc != 0 {
            return Err(format!("Реестр {path}: ошибка {rc}"));
        }
        let rc = RegSetValueExW(key, n.as_ptr(), 0, kind, data.as_ptr(), data.len() as u32);
        RegCloseKey(key);
        if rc != 0 {
            return Err(format!("Реестр {path}: ошибка {rc}"));
        }
    }
    Ok(())
}

pub fn reg_dword(path: &str, name: &str, value: u32) -> Result<(), String> {
    reg_write(path, name, 4, &value.to_le_bytes())
}

pub fn reg_sz(path: &str, name: &str, value: &str) -> Result<(), String> {
    let data: Vec<u8> = wide(value).iter().flat_map(|c| c.to_le_bytes()).collect();
    reg_write(path, name, 1, &data)
}

pub fn reg_delete(path: &str, name: &str) -> Result<(), String> {
    match unsafe { RegDeleteKeyValueW(HKCU, wide(path).as_ptr(), wide(name).as_ptr()) } {
        0 | 2 => Ok(()),
        e => Err(format!("Реестр {path}: ошибка {e}")),
    }
}
