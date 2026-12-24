//! Прозрачный фон панели задач (недокументированная SetWindowCompositionAttribute).
use crate::{theming, win::*};
use std::ffi::c_void;

const STOP: &str = r"Local\MimiTyphTaskbarStop";
const MUTEX: &str = r"Local\MimiTyphTaskbarHelper";

#[repr(C)]
struct AccentPolicy { state: i32, flags: i32, color: u32, animation: i32 }

#[repr(C)]
struct CompositionData { attribute: i32, data: *mut c_void, size: usize }

type SetComposition = unsafe extern "system" fn(H, *mut CompositionData) -> i32;

pub fn is_running() -> bool {
    unsafe {
        let h = OpenMutexW(0x0010_0000, 0, wide(MUTEX).as_ptr());
        if h != 0 {
            CloseHandle(h);
        }
        h != 0
    }
}

pub fn start() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    std::process::Command::new(exe).arg("--taskbar").spawn().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn stop() {
    unsafe {
        let event = CreateEventW(std::ptr::null(), 1, 0, wide(STOP).as_ptr());
        SetEvent(event);
        // ждём, пока помощник вернёт панель в обычный вид
        for _ in 0..20 {
            if !is_running() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        CloseHandle(event);
    }
}

unsafe fn apply(set: SetComposition, state: i32, color: u32) {
    for class in ["Shell_TrayWnd", "Shell_SecondaryTrayWnd"] {
        let class = wide(class);
        let mut hwnd = FindWindowExW(0, 0, class.as_ptr(), std::ptr::null());
        while hwnd != 0 {
            let mut policy = AccentPolicy { state, flags: 2, color, animation: 0 };
            let mut data = CompositionData {
                attribute: 19,
                data: (&mut policy as *mut AccentPolicy).cast(),
                size: std::mem::size_of::<AccentPolicy>(),
            };
            set(hwnd, &mut data);
            hwnd = FindWindowExW(0, hwnd, class.as_ptr(), std::ptr::null());
        }
    }
}

pub fn run() {
    unsafe {
        let mutex = CreateMutexW(std::ptr::null(), 0, wide(MUTEX).as_ptr());
        let wait = WaitForSingleObject(mutex, 2000);
        if wait != 0 && wait != 0x80 {
            return;
        }
        let event = CreateEventW(std::ptr::null(), 1, 0, wide(STOP).as_ptr());
        ResetEvent(event);
        let address = GetProcAddress(LoadLibraryW(wide("user32.dll").as_ptr()), b"SetWindowCompositionAttribute\0".as_ptr());
        if address.is_null() {
            return;
        }
        let set: SetComposition = std::mem::transmute::<*const c_void, SetComposition>(address);
        loop {
            let alpha = theming::load_settings().opacity * 255 / 100;
            apply(set, 2, alpha << 24 | 0x151A1F);
            if WaitForSingleObject(event, 250) == 0 {
                break;
            }
        }
        apply(set, 0, 0);
    }
}
