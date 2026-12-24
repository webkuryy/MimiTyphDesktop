//! Темы, резервные копии и восстановление. Только HKEY_CURRENT_USER.
use crate::{taskbar, win::*};
use std::{fs, path::{Path, PathBuf}};

pub struct Theme {
    pub name: &'static str,
    file: &'static str,
    accent: u32, // 0xRRGGBB
    inactive: u32,
    dark: bool,
}

pub const THEMES: [Theme; 4] = [
    Theme { name: "01 Mimi Eyes", file: "01_Eyes.jpg", accent: 0x5B8FBF, inactive: 0xE9C3A6, dark: false },
    Theme { name: "02 Mimi Forest", file: "02_Forest.jpg", accent: 0x5A4038, inactive: 0x2B2A27, dark: true },
    Theme { name: "03 Mimi Sunset", file: "03_Sunset.jpg", accent: 0xB8662F, inactive: 0x4A3426, dark: true },
    Theme { name: "04 Mimi Portrait", file: "04_Portrait.jpg", accent: 0x7A4E48, inactive: 0xEBD9CC, dark: true },
];

macro_rules! assets {
    ($($n:literal),*) => { &[$(($n, include_bytes!(concat!("../assets/", $n)) as &[u8])),*] };
}
const ASSETS: &[(&str, &[u8])] = assets!(
    "01_Eyes.jpg", "02_Forest.jpg", "03_Sunset.jpg", "04_Portrait.jpg",
    "thumb1.bmp", "thumb2.bmp", "thumb3.bmp", "thumb4.bmp",
    "desktop.ico", "documents.ico", "downloads.ico", "music.ico", "network.ico",
    "pictures.ico", "quick_access.ico", "recycle_bin.ico", "this_pc.ico", "videos.ico",
    "app_browser.ico", "app_messenger.ico", "app_games.ico", "app_media.ico", "mimi_apps.ps1"
);

const CV: &str = r"Software\Microsoft\Windows\CurrentVersion";
const DWM: &str = r"Software\Microsoft\Windows\DWM";
const DESKTOP: &str = r"Control Panel\Desktop";
const RUN_NAME: &str = "MimiTyphTaskbar";

#[derive(Clone, Copy)]
pub struct Settings {
    pub opacity: u32,
    pub taskbar: bool,
    pub explorer: bool,
    pub autostart: bool,
}

/// Папка MimiData рядом с exe.
pub fn data_dir() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    exe.parent().unwrap_or(Path::new(".")).join("MimiData")
}

fn io<T>(r: std::io::Result<T>) -> Result<T, String> {
    r.map_err(|e| e.to_string())
}

pub fn unpack_assets() -> Result<(), String> {
    let dir = data_dir().join("assets");
    io(fs::create_dir_all(&dir))?;
    for (name, bytes) in ASSETS {
        let path = dir.join(name);
        if !path.exists() {
            io(fs::write(path, bytes))?;
        }
    }
    Ok(())
}

fn write_file(name: &str, text: &str) -> Result<(), String> {
    io(fs::create_dir_all(data_dir()))?;
    let tmp = data_dir().join(format!("{name}.tmp"));
    io(fs::write(&tmp, text))?;
    io(fs::rename(tmp, data_dir().join(name)))
}

fn read_file(name: &str) -> Option<String> {
    fs::read_to_string(data_dir().join(name)).ok()
}

pub fn parse_settings(text: &str) -> Settings {
    let mut s = Settings { opacity: 0, taskbar: true, explorer: true, autostart: false };
    for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
        match key {
            "opacity" => s.opacity = value.parse().unwrap_or(0).min(100),
            "taskbar" => s.taskbar = value == "1",
            "explorer" => s.explorer = value == "1",
            "autostart" => s.autostart = value == "1",
            _ => {}
        }
    }
    s
}

pub fn load_settings() -> Settings {
    parse_settings(&read_file("settings.txt").unwrap_or_default())
}

fn settings_text(s: Settings) -> String {
    format!("opacity={}\ntaskbar={}\nexplorer={}\nautostart={}\n", s.opacity, s.taskbar as u8, s.explorer as u8, s.autostart as u8)
}

pub fn hex(data: &[u8]) -> String {
    data.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn unhex(s: &str) -> Vec<u8> {
    (0..s.len() / 2).filter_map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()).collect()
}

/// 0xRRGGBB -> формат DWM AABBGGRR
pub fn abgr(c: u32) -> u32 {
    0xFF00_0000 | (c & 0xFF) << 16 | (c & 0xFF00) | (c >> 16) & 0xFF
}

fn theme_values() -> Vec<(String, &'static str)> {
    let personalize = format!(r"{CV}\Themes\Personalize");
    let mut v = vec![];
    for n in ["AppsUseLightTheme", "SystemUsesLightTheme", "EnableTransparency", "ColorPrevalence"] {
        v.push((personalize.clone(), n));
    }
    for n in ["AccentColor", "AccentColorInactive", "ColorPrevalence", "ColorizationColor", "ColorizationAfterglow"] {
        v.push((DWM.to_string(), n));
    }
    v.push((format!(r"{CV}\Explorer\Accent"), "AccentColorMenu"));
    for n in ["WallpaperStyle", "TileWallpaper", "Wallpaper"] {
        v.push((DESKTOP.to_string(), n));
    }
    v.push((format!(r"{CV}\Run"), RUN_NAME));
    v
}

fn icon_values() -> Vec<(String, &'static str, &'static str)> {
    let mut v = vec![];
    for (guid, icon) in [
        ("{20D04FE0-3AEA-1069-A2D8-08002B30309D}", "this_pc"),
        ("{F02C1A0D-BE21-4350-88B0-7367FC96EF3C}", "network"),
        ("{679F85CB-0220-4080-B29B-5540CC05AAB6}", "quick_access"),
    ] {
        v.push((format!(r"Software\Classes\CLSID\{guid}\DefaultIcon"), "", icon));
    }
    for name in ["", "empty", "full"] {
        v.push((format!(r"{CV}\Explorer\CLSID\{{645FF040-5081-101B-9F08-00AA002F954E}}\DefaultIcon"), name, "recycle_bin"));
    }
    v
}

fn snapshot(values: Vec<(String, &str)>) -> Result<String, String> {
    let mut out = String::new();
    for (path, name) in values {
        let value = match reg_read(&path, name)? {
            Some((kind, data)) => format!("{kind}\t{}", hex(&data)),
            None => "-\t".to_string(),
        };
        out += &format!("R\t{path}\t{name}\t{value}\n");
    }
    Ok(out)
}

fn restore_values(text: &str) -> Result<(), String> {
    for line in text.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() == 5 && f[0] == "R" {
            match f[3].parse::<u32>() {
                Ok(kind) => reg_write(f[1], f[2], kind, &unhex(f[4]))?,
                Err(_) => reg_delete(f[1], f[2])?,
            }
        }
    }
    Ok(())
}

// ---------- значки Проводника ----------

fn personal_folders() -> Vec<(&'static str, PathBuf)> {
    let mut found = vec![];
    for (key, csidl) in [("desktop", 0x10), ("documents", 5), ("pictures", 39), ("music", 13), ("videos", 14)] {
        let mut buf = [0u16; 260];
        if unsafe { SHGetFolderPathW(0, csidl, 0, 0, buf.as_mut_ptr()) } == 0 {
            found.push((key, PathBuf::from(from_wide(&buf))));
        }
    }
    let shell = format!(r"{CV}\Explorer\User Shell Folders");
    if let Ok(Some((_, data))) = reg_read(&shell, "{374DE290-123F-4565-9164-39C4925E467B}") {
        let raw: Vec<u16> = data.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        let source = wide(&from_wide(&raw));
        let mut buf = [0u16; 1024];
        if unsafe { ExpandEnvironmentStringsW(source.as_ptr(), buf.as_mut_ptr(), 1024) } > 0 {
            found.push(("downloads", PathBuf::from(from_wide(&buf))));
        }
    }
    let home = std::env::var("USERPROFILE").unwrap_or_default().to_lowercase();
    found.retain(|(_, p)| p.is_dir() && p.to_string_lossy().to_lowercase().trim_end_matches('\\') != home);
    found
}

fn attributes(path: &Path) -> Option<u32> {
    let a = unsafe { GetFileAttributesW(wide(&path.to_string_lossy()).as_ptr()) };
    (a != u32::MAX).then_some(a)
}

fn set_attributes(path: &Path, attr: u32) -> Result<(), String> {
    if unsafe { SetFileAttributesW(wide(&path.to_string_lossy()).as_ptr(), attr) } == 0 {
        return Err(format!("Нет доступа: {}", path.display()));
    }
    Ok(())
}

fn decode_ini(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xFF, 0xFE]) {
        let w: Vec<u16> = bytes[2..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        return String::from_utf16_lossy(&w);
    }
    if bytes.is_empty() {
        return String::new();
    }
    // кодировка Windows по умолчанию
    let mut w = vec![0u16; bytes.len()];
    let n = unsafe { MultiByteToWideChar(0, 0, bytes.as_ptr(), bytes.len() as i32, w.as_mut_ptr(), w.len() as i32) };
    String::from_utf16_lossy(&w[..n.max(0) as usize])
}

pub fn edit_ini(old: &str, icon: &str) -> String {
    let mut lines: Vec<String> = old.lines().filter(|l| {
        let low = l.to_ascii_lowercase();
        !["iconresource=", "iconfile=", "iconindex="].iter().any(|k| low.starts_with(k))
    }).map(String::from).collect();
    let at = match lines.iter().position(|l| l.eq_ignore_ascii_case("[.ShellClassInfo]")) {
        Some(i) => i,
        None => {
            lines.insert(0, "[.ShellClassInfo]".into());
            0
        }
    };
    lines.insert(at + 1, format!("IconResource={icon},0"));
    lines.join("\r\n") + "\r\n"
}

fn apply_icons() -> Result<(), String> {
    let assets = data_dir().join("assets");
    if read_file("icons_registry.txt").is_none() {
        let values = icon_values().into_iter().map(|(p, n, _)| (p, n)).collect();
        write_file("icons_registry.txt", &snapshot(values)?)?;
    }
    let mut backup = read_file("icons_folders.txt").unwrap_or_default();
    for (key, folder) in personal_folders() {
        let ini = folder.join("desktop.ini");
        let name = folder.to_string_lossy().into_owned();
        let folder_attr = attributes(&folder).ok_or(format!("Нет доступа: {name}"))?;
        let old = if ini.exists() { Some(io(fs::read(&ini))?) } else { None };
        if !backup.lines().any(|l| l.split('\t').next() == Some(name.as_str())) {
            let ini_part = match (&old, attributes(&ini)) {
                (Some(b), Some(a)) => format!("{a}\t{}", hex(b)),
                _ => "-\t".to_string(),
            };
            backup += &format!("{name}\t{folder_attr}\t{ini_part}\n");
            write_file("icons_folders.txt", &backup)?;
        }
        let text = edit_ini(&decode_ini(old.as_deref().unwrap_or(&[])), &assets.join(format!("{key}.ico")).to_string_lossy());
        if ini.exists() {
            set_attributes(&ini, 0x80)?;
        }
        let mut bytes = vec![0xFF, 0xFE];
        bytes.extend(text.encode_utf16().flat_map(|c| c.to_le_bytes()));
        io(fs::write(&ini, bytes))?;
        set_attributes(&ini, 0x06)?;
        set_attributes(&folder, folder_attr | 0x01)?;
    }
    for (path, name, icon) in icon_values() {
        reg_sz(&path, name, &format!("{},0", assets.join(format!("{icon}.ico")).display()))?;
    }
    unsafe { SHChangeNotify(0x0800_0000, 0, std::ptr::null(), std::ptr::null()) };
    Ok(())
}

fn restore_icons() -> Result<(), String> {
    for line in read_file("icons_folders.txt").unwrap_or_default().lines() {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() != 4 || !Path::new(f[0]).is_dir() {
            continue;
        }
        let folder = Path::new(f[0]);
        let ini = folder.join("desktop.ini");
        if ini.exists() {
            set_attributes(&ini, 0x80)?;
        }
        match f[2].parse::<u32>() {
            Ok(attr) => {
                io(fs::write(&ini, unhex(f[3])))?;
                set_attributes(&ini, attr)?;
            }
            Err(_) if ini.exists() => io(fs::remove_file(&ini))?,
            Err(_) => {}
        }
        set_attributes(folder, f[1].parse().unwrap_or(0x10))?;
    }
    if let Some(text) = read_file("icons_registry.txt") {
        restore_values(&text)?;
        let _ = fs::remove_file(data_dir().join("icons_folders.txt"));
        io(fs::remove_file(data_dir().join("icons_registry.txt")))?;
        unsafe { SHChangeNotify(0x0800_0000, 0, std::ptr::null(), std::ptr::null()) };
    }
    Ok(())
}

// ---------- темы ----------

fn set_wallpaper(path: &str) -> Result<(), String> {
    let mut w = wide(path);
    if unsafe { SystemParametersInfoW(20, 0, w.as_mut_ptr().cast(), 3) } == 0 {
        return Err("Windows не приняла команду смены обоев".into());
    }
    Ok(())
}

fn broadcast() {
    for area in ["ImmersiveColorSet", "WindowsThemeElement"] {
        let w = wide(area);
        let mut result = 0;
        unsafe { SendMessageTimeoutW(0xFFFF, 0x1A, 0, w.as_ptr() as isize, 2, 200, &mut result) };
    }
}

fn current_state() -> Result<String, String> {
    Ok(format!(
        "{}icons={}\nhelper={}\n{}",
        settings_text(load_settings()),
        read_file("icons_registry.txt").is_some() as u8,
        taskbar::is_running() as u8,
        snapshot(theme_values())?
    ))
}

fn save_original() -> Result<(), String> {
    if read_file("original.txt").is_some() {
        return Ok(());
    }
    let state = current_state()?;
    if let Some((_, data)) = reg_read(DESKTOP, "Wallpaper")? {
        let raw: Vec<u16> = data.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        let source = PathBuf::from(from_wide(&raw));
        if source.is_file() {
            io(fs::create_dir_all(data_dir()))?;
            io(fs::copy(source, data_dir().join("original_wallpaper.img")))?;
        }
    }
    write_file("original.txt", &state)
}

fn restore_state(state: &str) -> Result<(), String> {
    restore_values(state)?;
    if let Some((_, data)) = reg_read(DESKTOP, "Wallpaper")? {
        let raw: Vec<u16> = data.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        let mut path = from_wide(&raw);
        let copy = data_dir().join("original_wallpaper.img");
        if !path.is_empty() && !Path::new(&path).is_file() && copy.is_file() {
            path = copy.to_string_lossy().into_owned();
        }
        set_wallpaper(&path)?;
    }
    broadcast();
    Ok(())
}

pub fn apply_settings(s: Settings) -> Result<(), String> {
    save_original()?;
    write_file("settings.txt", &settings_text(s))?;
    if s.explorer { apply_icons()? } else { restore_icons()? }
    let run = format!(r"{CV}\Run");
    let exe = io(std::env::current_exe())?;
    if s.taskbar && s.autostart {
        reg_sz(&run, RUN_NAME, &format!("\"{}\" --taskbar", exe.display()))?;
    } else {
        reg_delete(&run, RUN_NAME)?;
    }
    if s.taskbar { taskbar::start()? } else { taskbar::stop() }
    Ok(())
}

pub fn apply_theme(index: usize, s: Settings, progress: &dyn Fn(u32, &str)) -> Result<(), String> {
    let t = &THEMES[index];
    progress(10, "Резервная копия…");
    unpack_assets()?;
    save_original()?;
    write_file("previous.txt", &current_state()?)?;
    progress(35, "Обои…");
    reg_sz(DESKTOP, "WallpaperStyle", "10")?;
    reg_sz(DESKTOP, "TileWallpaper", "0")?;
    set_wallpaper(&data_dir().join("assets").join(t.file).to_string_lossy())?;
    progress(60, "Цвета…");
    let personalize = format!(r"{CV}\Themes\Personalize");
    let light = (!t.dark) as u32;
    for (name, value) in [("AppsUseLightTheme", light), ("SystemUsesLightTheme", light), ("EnableTransparency", 1), ("ColorPrevalence", 0)] {
        reg_dword(&personalize, name, value)?;
    }
    for (name, value) in [("AccentColor", abgr(t.accent)), ("AccentColorInactive", abgr(t.inactive)), ("ColorPrevalence", 1),
        ("ColorizationColor", 0xC400_0000 | t.accent), ("ColorizationAfterglow", 0xC400_0000 | t.accent)] {
        reg_dword(DWM, name, value)?;
    }
    reg_dword(&format!(r"{CV}\Explorer\Accent"), "AccentColorMenu", abgr(t.accent))?;
    broadcast();
    progress(80, "Проводник и панель задач…");
    apply_settings(s)?;
    progress(100, "Тема применена. Заголовки окон могут обновиться после перезахода.");
    Ok(())
}

pub fn undo_last() -> Result<&'static str, String> {
    let Some(state) = read_file("previous.txt") else { return Ok("Предыдущих настроек пока нет.") };
    taskbar::stop();
    if state.lines().any(|l| l == "icons=1") { apply_icons()? } else { restore_icons()? }
    restore_state(&state)?;
    write_file("settings.txt", &settings_text(parse_settings(&state)))?;
    if state.lines().any(|l| l == "helper=1") {
        taskbar::start()?;
    }
    io(fs::remove_file(data_dir().join("previous.txt")))?;
    Ok("Предыдущие настройки возвращены.")
}

pub fn restore_all() -> Result<&'static str, String> {
    taskbar::stop();
    restore_icons()?;
    reg_delete(&format!(r"{CV}\Run"), RUN_NAME)?;
    let Some(state) = read_file("original.txt") else { return Ok("Изменений не было.") };
    restore_state(&state)?;
    io(fs::remove_file(data_dir().join("original.txt")))?;
    let _ = fs::remove_file(data_dir().join("previous.txt"));
    Ok("Исходное оформление восстановлено.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_and_hex() {
        assert_eq!(abgr(0x112233), 0xFF332211);
        assert_eq!(unhex(&hex(&[0, 1, 255])), vec![0, 1, 255]);
    }

    #[test]
    fn ini_keeps_other_lines() {
        let out = edit_ini("[.ShellClassInfo]\r\nIconFile=a\r\nLocalizedResourceName=b\r\n", "x.ico");
        assert_eq!(out, "[.ShellClassInfo]\r\nIconResource=x.ico,0\r\nLocalizedResourceName=b\r\n");
    }

    #[test]
    fn settings_roundtrip() {
        let s = parse_settings("opacity=40\ntaskbar=0\n");
        assert_eq!((s.opacity, s.taskbar, s.explorer), (40, false, true));
    }
}
