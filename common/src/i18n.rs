use crate::{launch, style};
use std::{
    path::PathBuf,
    sync::atomic::{AtomicU8, AtomicU64, Ordering::Relaxed},
};

/// The UI languages. Russian by default (English if untranslated); the choice lives in %ProgramData%\WinRust\lang.txt.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    En,
    Ru,
    Ja,
    Pt,
    Zh,
    /// Czech: texts without `cs:` show the English one (#259).
    Cs,
    Es,
    De,
    Fr,
    Tr,
    ZhTw,
    Ko,
    Uk,
    /// Arabic: texts without `ar:` show the English one. The UI layout is still left-to-right;
    /// full RTL mirroring is a separate change.
    Ar,
    Pl,
    /// Indonesian: a text without an Indonesian catalog entry shows the English one.
    Id,
    /// Dutch: a text without a Dutch catalog entry shows the English one.
    Nl,
    /// Italian: a text without an Italian catalog entry shows the English one.
    It,
    /// Lao: a text without a Lao catalog entry shows the English one.
    Lo,
}

impl Lang {
    /// The name of the language in itself (for the switch button).
    pub fn name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Ru => "Русский",
            Lang::Ja => "日本語",
            Lang::Pt => "Português",
            Lang::Zh => "简体中文",
            Lang::Cs => "Čeština",
            Lang::ZhTw => "繁體中文（台灣）",
            Lang::Tr => "Türkçe",
            Lang::Fr => "Français",
            Lang::De => "Deutsch",
            Lang::Es => "Español",
            Lang::Ko => "한국어",
            Lang::Uk => "Українська",
            Lang::Ar => "العربية",
            Lang::Pl => "Polski",
            Lang::Id => "Bahasa Indonesia",
            Lang::Nl => "Nederlands",
            Lang::It => "Italiano",
            Lang::Lo => "ພາສາລາວ",
        }
    }
    /// The language after this one: the switch button goes round them.
    pub fn next(self) -> Lang {
        match self {
            Lang::En => Lang::Ru,
            Lang::Ru => Lang::Ja,
            Lang::Ja => Lang::Pt,
            Lang::Pt => Lang::Zh,
            Lang::Zh => Lang::Cs,
            Lang::Cs => Lang::Es,
            Lang::Es => Lang::De,
            Lang::De => Lang::Fr,
            Lang::Fr => Lang::Tr,
            Lang::Tr => Lang::ZhTw,
            Lang::ZhTw => Lang::Ko,
            Lang::Ko => Lang::Uk,
            Lang::Uk => Lang::Ar,
            Lang::Ar => Lang::Pl,
            Lang::Pl => Lang::Id,
            Lang::Id => Lang::Nl,
            Lang::Nl => Lang::It,
            Lang::It => Lang::Lo,
            Lang::Lo => Lang::En,
        }
    }
    fn code(self) -> &'static str {
        ["en", "ru", "ja", "pt", "zh", "cs", "es", "de", "fr", "tr", "zh-TW", "ko", "uk", "ar", "pl", "id", "nl", "it", "lo"][self as usize]
    }
    /// The language of a code or a lang.txt line (`en`, `ru`, `ja`, `pt`, `zh`, `uk`, `ar`, `pl`, `id`, `nl`, `it`, `lo`; `zh-CN`, `zh_CN`, `ar-SA`, `ar_SA`, `lo-LA`, and `lo_LA` work too).
    pub fn parse(s: &str) -> Lang {
        let s = s.strip_prefix('\u{feff}').unwrap_or(s).trim().to_ascii_lowercase().replace('_', "-");
        if ["zh-tw", "zh-hk", "zh-mo", "zh-hant"].iter().any(|p| s.starts_with(p)) {
            return Lang::ZhTw;
        }
        match s.get(..2) {
            Some("ru") => Lang::Ru,
            Some("ja") => Lang::Ja,
            Some("pt") => Lang::Pt,
            Some("zh") => Lang::Zh,
            Some("cs") => Lang::Cs,
            Some("tr") => Lang::Tr,
            Some("fr") => Lang::Fr,
            Some("de") => Lang::De,
            Some("es") => Lang::Es,
            Some("ko") => Lang::Ko,
            Some("uk") => Lang::Uk,
            Some("ar") => Lang::Ar,
            Some("pl") => Lang::Pl,
            Some("id") => Lang::Id,
            Some("nl") => Lang::Nl,
            Some("it") => Lang::It,
            Some("lo") => Lang::Lo,
            _ => Lang::En,
        }
    }
}

static LANG: AtomicU8 = AtomicU8::new(u8::MAX); // MAX = not read yet, else a `Lang`
static LANG_AT: AtomicU64 = AtomicU64::new(0); // when lang.txt was last read, ms since 1970

pub(crate) fn file() -> Option<PathBuf> {
    // Debug builds and tests can isolate the file under WINRUST_TEST_ROOT; release builds always use Windows' ProgramData.
    if cfg!(debug_assertions)
        && let Some(root) = std::env::var_os("WINRUST_TEST_ROOT") {
            return Some(PathBuf::from(root).join("WinRust").join("lang.txt"));
        }
    Some(PathBuf::from(launch::program_data_dir()).join("WinRust").join("lang.txt"))
}

/// The current language at run time. In code that has unit tests use `lang!()` instead: it is always Russian under `cargo test`.
pub fn lang() -> Lang {
    if now_ms().saturating_sub(LANG_AT.load(Relaxed)) > 1000 {
        reload_lang(); // another WinRust program may have switched it
    }
    match LANG.load(Relaxed) {
        0 => Lang::En,
        1 => Lang::Ru,
        2 => Lang::Ja,
        3 => Lang::Pt,
        4 => Lang::Zh,
        5 => Lang::Cs,
        6 => Lang::Es,
        7 => Lang::De,
        8 => Lang::Fr,
        9 => Lang::Tr,
        10 => Lang::ZhTw,
        11 => Lang::Ko,
        12 => Lang::Uk,
        13 => Lang::Ar,
        14 => Lang::Pl,
        15 => Lang::Id,
        16 => Lang::Nl,
        17 => Lang::It,
        18 => Lang::Lo,
        _ => {
            let l = preferred_language(file().and_then(|f| std::fs::read_to_string(f).ok()).as_deref());
            LANG.store(l as u8, Relaxed);
            LANG_AT.store(now_ms(), Relaxed);
            l
        }
    }
}

/// Until a language is picked (no lang.txt yet), the fork defaults to Russian.
fn preferred_language(saved: Option<&str>) -> Lang {
    saved.map_or(Lang::Ru, Lang::parse)
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// Forgets the cached language: the next `lang()` reads lang.txt (on the broadcast, see `style::reload`).
pub fn reload_lang() {
    LANG.store(u8::MAX, Relaxed);
}

/// Switches this process, writes the choice and tells every WinRust window to repaint in it.
/// False: the file could not be written (an unelevated installer, a user without rights on %ProgramData%), so the
/// other programs keep their language; the caller can say so instead of promising a restart that changes nothing.
pub fn set_lang(l: Lang) -> bool {
    LANG.store(l as u8, Relaxed);
    LANG_AT.store(now_ms(), Relaxed);
    let ok = match file() {
        Some(f) => {
            let _ = std::fs::create_dir_all(f.parent().unwrap());
            std::fs::write(&f, l.code()).is_ok()
        }
        None => false,
    };
    if ok {
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(windows_sys::Win32::UI::WindowsAndMessaging::HWND_BROADCAST, style::msg(), 0, 0) };
    }
    ok
}

/// The bytes a console child (reg.exe, sc.exe, taskkill, PowerShell) writes to a pipe carry its console's code page —
/// the OEM one — not UTF-8, whatever `utf8_console` set for a window: `from_utf8_lossy` turns a Chinese or Russian
/// error into noise (#1285). Decode with the code page the child actually used.
pub fn oem_to_utf8(bytes: &[u8]) -> String {
    codepage_to_utf8(bytes, windows_sys::Win32::Globalization::CP_OEMCP)
}

fn codepage_to_utf8(bytes: &[u8], page: u32) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    let mut wide = vec![0u16; bytes.len()]; // one unit per byte at most
    let n = unsafe { windows_sys::Win32::Globalization::MultiByteToWideChar(page, 0, bytes.as_ptr(), bytes.len() as i32, wide.as_mut_ptr(), wide.len() as i32) };
    String::from_utf16_lossy(&wide[..n.max(0) as usize])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_file_accepts_utf8_bom_without_losing_chinese() {
        assert_eq!(Lang::parse(std::str::from_utf8(b"\xef\xbb\xbfzh").unwrap()), Lang::Zh);
        assert_eq!(Lang::parse(std::str::from_utf8(b"\xef\xbb\xbfzh-TW\r\n").unwrap()), Lang::ZhTw);
        assert_eq!(Lang::parse(" zh_CN\r\n"), Lang::Zh);
        assert_eq!(Lang::parse("zh-Hant"), Lang::ZhTw);
    }

    #[test]
    fn new_install_is_russian_and_saved_languages_remain_selected() {
        assert_eq!(preferred_language(None), Lang::Ru);
        assert_eq!(preferred_language(Some("en")), Lang::En);
        assert_eq!(preferred_language(Some("ru")), Lang::Ru);
        assert_eq!(preferred_language(Some("ja")), Lang::Ja);
        assert_eq!(preferred_language(Some("zh-TW")), Lang::ZhTw);
        assert_eq!(preferred_language(Some("de")), Lang::De);
    }

    #[test]
    fn oem_decode_keeps_ascii_and_empty_intact() {
        assert_eq!(oem_to_utf8(b""), "");
        assert_eq!(oem_to_utf8(b"reg add HKLM\\SOFTWARE\\X OK"), "reg add HKLM\\SOFTWARE\\X OK");
    }

    #[test]
    fn codepage_decode_reads_the_errors_a_console_child_writes() {
        // "错误: 拒绝访问。" in GBK: what reg.exe pipes on a Chinese Windows when an IFEO write is refused (#1285)
        let gbk: [u8; 16] = [180, 237, 206, 243, 58, 32, 190, 220, 190, 248, 183, 195, 206, 202, 161, 163];
        assert_eq!(codepage_to_utf8(&gbk, 936), "错误: 拒绝访问。");
        // "Отказано в доступе" in windows-1251: the same refusal on a Russian system
        let ru: [u8; 18] = [206, 242, 234, 224, 231, 224, 237, 238, 32, 226, 32, 228, 238, 241, 242, 243, 239, 229];
        assert_eq!(codepage_to_utf8(&ru, 1251), "Отказано в доступе");
    }
}
