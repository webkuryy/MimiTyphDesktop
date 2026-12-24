#![cfg_attr(not(test), windows_subsystem = "windows")]
mod taskbar;
mod theming;
mod win;

use std::sync::atomic::{AtomicIsize, Ordering};
use std::process::Command;
use theming::{Settings, THEMES};
use win::*;

static STATUS: AtomicIsize = AtomicIsize::new(0);
static PROGRESS: AtomicIsize = AtomicIsize::new(0);
static SLIDER: AtomicIsize = AtomicIsize::new(0);
static BRUSH: AtomicIsize = AtomicIsize::new(0);
static CHECKS: [AtomicIsize; 3] = [AtomicIsize::new(0), AtomicIsize::new(0), AtomicIsize::new(0)];

const BG: u32 = 0x00DF_E8F4; // кремовый, формат 0x00BBGGRR
const TEXT: u32 = 0x0022_2540;

fn get(a: &AtomicIsize) -> H {
    a.load(Ordering::Relaxed)
}

fn status(text: &str) {
    unsafe {
        SetWindowTextW(get(&STATUS), wide(text).as_ptr());
        UpdateWindow(get(&STATUS));
    }
}

fn message(hwnd: H, text: &str, flags: u32) -> i32 {
    unsafe { MessageBoxW(hwnd, wide(text).as_ptr(), wide("Mimi Typh Desktop").as_ptr(), flags) }
}

fn read_controls() -> Settings {
    unsafe {
        let checked = |i: usize| SendMessageW(get(&CHECKS[i]), 0xF0, 0, 0) == 1;
        Settings {
            opacity: SendMessageW(get(&SLIDER), 0x400, 0, 0) as u32,
            taskbar: checked(0),
            explorer: checked(1),
            autostart: checked(2),
        }
    }
}

fn load_controls() {
    let s = theming::load_settings();
    unsafe {
        for (i, on) in [s.taskbar, s.explorer, s.autostart].into_iter().enumerate() {
            SendMessageW(get(&CHECKS[i]), 0xF1, on as usize, 0);
        }
        SendMessageW(get(&SLIDER), 0x405, 1, s.opacity as isize);
    }
}

fn on_command(hwnd: H, id: usize) {
    let result = match id {
        100..=103 => theming::apply_theme(id - 100, read_controls(), &|percent, text| {
            unsafe {
                SendMessageW(get(&PROGRESS), 0x402, percent as usize, 0);
                UpdateWindow(get(&PROGRESS));
            }
            status(text);
        }),
        200 => theming::apply_settings(read_controls()).map(|_| status("Настройки применены.")),
        203 | 204 => {
            let mode = if id == 203 { "apply" } else { "restore" };
            let script = theming::data_dir().join("assets").join("mimi_apps.ps1");
            match Command::new("powershell.exe")
                .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
                .arg(script)
                .arg(mode)
                .status()
            {
                Ok(result) if result.success() => {
                    status(if id == 203 { "Mimi-иконки ярлыков обновлены. Обновите рабочий стол." } else { "Исходные иконки ярлыков восстановлены." });
                    Ok(())
                }
                Ok(result) => Err(format!("Не удалось выполнить обработку ярлыков (код {}).", result.code().unwrap_or(-1))),
                Err(error) => Err(format!("Не удалось запустить PowerShell: {error}")),
            }
        },
        201 | 202 => {
            let question = if id == 201 { "Вернуть настройки до последней темы?" } else { "Вернуть оформление, которое было до Mimi Typh?" };
            if message(hwnd, question, 4) != 6 {
                return;
            }
            let done = if id == 201 { theming::undo_last() } else { theming::restore_all() };
            done.map(|text| {
                load_controls();
                status(text);
            })
        }
        _ => return,
    };
    if let Err(error) = result {
        status("Ошибка. Подробности в окне сообщения.");
        message(hwnd, &error, 0x10);
    }
}

unsafe extern "system" fn window_proc(hwnd: H, msg: u32, wparam: usize, lparam: isize) -> isize {
    match msg {
        0x111 => on_command(hwnd, wparam & 0xFFFF),
        0x138 => {
            SetBkColor(wparam as H, BG);
            SetTextColor(wparam as H, TEXT);
            return get(&BRUSH);
        }
        0x2 => PostQuitMessage(0),
        _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
    }
    0
}

fn main() {
    if std::env::args().any(|a| a == "--taskbar") {
        taskbar::run();
        return;
    }
    if let Err(error) = theming::unpack_assets() {
        message(0, &format!("Не удалось создать папку MimiData рядом с программой: {error}"), 0x10);
        return;
    }
    unsafe {
        SetProcessDPIAware();
        InitCommonControlsEx(&IccEx { size: 8, classes: 0x24 });
        let instance = GetModuleHandleW(std::ptr::null());
        BRUSH.store(CreateSolidBrush(BG), Ordering::Relaxed);
        let class = wide("MimiTyph");
        RegisterClassW(&WndClass {
            style: 0, proc_: Some(window_proc), cls_extra: 0, wnd_extra: 0, instance, icon: 0,
            cursor: LoadCursorW(0, 32512), background: get(&BRUSH), menu: std::ptr::null(), class: class.as_ptr(),
        });
        let window = CreateWindowExW(0, class.as_ptr(), wide("Mimi Typh Desktop").as_ptr(), 0x10CA_0000, 80, 60, 900, 510, 0, 0, instance, std::ptr::null());
        let font = CreateFontW(-15, 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, wide("Segoe UI").as_ptr());
        let child = |class: &str, text: &str, style: u32, x: i32, y: i32, w: i32, h: i32, id: isize| -> H {
            let c = CreateWindowExW(0, wide(class).as_ptr(), wide(text).as_ptr(), 0x5000_0000 | style, x, y, w, h, window, id, instance, std::ptr::null());
            SendMessageW(c, 0x30, font as usize, 1);
            c
        };
        for (i, theme) in THEMES.iter().enumerate() {
            let x = 20 + i as i32 * 215;
            let picture = child("STATIC", "", 0x0E, x, 16, 200, 130, 0);
            let path = theming::data_dir().join("assets").join(format!("thumb{}.bmp", i + 1));
            let bitmap = LoadImageW(0, wide(&path.to_string_lossy()).as_ptr(), 0, 0, 0, 0x10);
            SendMessageW(picture, 0x172, 0, bitmap);
            child("STATIC", theme.name, 1, x, 152, 200, 24, 0);
            child("BUTTON", "Применить", 0x0001_0000, x, 180, 200, 34, 100 + i as isize);
        }
        for (i, label) in ["Прозрачная панель задач", "Значки Mimi в Проводнике", "Сохранять прозрачность после входа в Windows"].iter().enumerate() {
            let c = child("BUTTON", label, 0x0001_0003, 20, 236 + i as i32 * 30, 420, 26, 0);
            CHECKS[i].store(c, Ordering::Relaxed);
        }
        child("STATIC", "Плотность фона панели (0 — прозрачная)", 0, 480, 236, 390, 24, 0);
        let slider = child("msctls_trackbar32", "", 0x0001_0000, 475, 264, 390, 34, 0);
        SendMessageW(slider, 0x406, 1, 100 << 16);
        SLIDER.store(slider, Ordering::Relaxed);
        child("BUTTON", "Применить настройки", 0x0001_0000, 20, 340, 220, 34, 200);
        child("BUTTON", "Назад", 0x0001_0000, 250, 340, 140, 34, 201);
        child("BUTTON", "Восстановить всё", 0x0001_0000, 400, 340, 180, 34, 202);
        child("BUTTON", "Mimi-иконки ярлыков", 0x0001_0000, 600, 340, 145, 34, 203);
        child("BUTTON", "Вернуть иконки", 0x0001_0000, 750, 340, 120, 34, 204);
        PROGRESS.store(child("msctls_progress32", "", 0, 20, 392, 845, 14, 0), Ordering::Relaxed);
        STATUS.store(child("STATIC", "Основная тема: 02 Mimi Forest.", 0, 20, 418, 845, 40, 0), Ordering::Relaxed);
        load_controls();

        let mut msg: Msg = std::mem::zeroed();
        while GetMessageW(&mut msg, 0, 0, 0) > 0 {
            if IsDialogMessageW(window, &mut msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}
