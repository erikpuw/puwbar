//! The UI languages and the saved choice, shared by PuwBar and its installer.

use std::ptr::null_mut;
use windows::core::{w, PCWSTR};
use windows_sys::Win32::System::Registry::{RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ};

const APP_KEY: PCWSTR = w!("Software\\PuwBar");
const VALUE: PCWSTR = w!("Language");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Lang {
    Vi,
    En,
    Zh,
    Ja,
    Ko,
    Th,
    Es,
    Pt,
    De,
    Ru,
    Fr,
}

impl Lang {
    /// Every language, in the order the language lists show them.
    pub const ALL: [Lang; 11] = [
        Lang::Vi,
        Lang::En,
        Lang::Zh,
        Lang::Ko,
        Lang::Ja,
        Lang::Th,
        Lang::Es,
        Lang::Pt,
        Lang::De,
        Lang::Ru,
        Lang::Fr,
    ];

    /// Registry code.
    pub fn code(self) -> &'static str {
        match self {
            Lang::Vi => "vi",
            Lang::En => "en",
            Lang::Zh => "zh",
            Lang::Ja => "ja",
            Lang::Ko => "ko",
            Lang::Th => "th",
            Lang::Es => "es",
            Lang::Pt => "pt",
            Lang::De => "de",
            Lang::Ru => "ru",
            Lang::Fr => "fr",
        }
    }

    pub fn parse(code: &str) -> Option<Lang> {
        let code = code.trim();
        Lang::ALL.into_iter().find(|l| l.code().eq_ignore_ascii_case(code))
    }

    /// The language saved in the registry, if there is a valid one.
    pub fn saved() -> Option<Lang> {
        let mut buf = [0u16; 32];
        let mut bytes = size_of_val(&buf) as u32;
        let status = unsafe {
            RegGetValueW(HKEY_CURRENT_USER, APP_KEY.0, VALUE.0, RRF_RT_REG_SZ, null_mut(), buf.as_mut_ptr().cast(), &mut bytes)
        };
        if status != 0 {
            return None;
        }
        let len = buf.iter().position(|&c| c == 0)?;
        Lang::parse(&String::from_utf16_lossy(&buf[..len]))
    }

    pub fn save(self) {
        let value: Vec<u16> = self.code().encode_utf16().chain([0]).collect();
        unsafe {
            RegSetKeyValueW(HKEY_CURRENT_USER, APP_KEY.0, VALUE.0, REG_SZ, value.as_ptr().cast(), size_of_val(&value[..]) as u32);
        }
    }

    /// The language's own name.
    pub fn name(self) -> &'static str {
        match self {
            Lang::Vi => "Tiếng Việt",
            Lang::En => "English",
            Lang::Zh => "简体中文",
            Lang::Ja => "日本語",
            Lang::Ko => "한국어",
            Lang::Th => "ไทย",
            Lang::Es => "Español",
            Lang::Pt => "Português",
            Lang::De => "Deutsch",
            Lang::Ru => "Русский",
            Lang::Fr => "Français",
        }
    }

    /// DirectWrite locale: picks the fallback font, and the right glyph shapes for Han characters.
    pub fn locale(self) -> PCWSTR {
        match self {
            Lang::Vi => w!("vi-VN"),
            Lang::En => w!("en-US"),
            Lang::Zh => w!("zh-CN"),
            Lang::Ja => w!("ja-JP"),
            Lang::Ko => w!("ko-KR"),
            Lang::Th => w!("th-TH"),
            Lang::Es => w!("es-ES"),
            Lang::Pt => w!("pt-BR"),
            Lang::De => w!("de-DE"),
            Lang::Ru => w!("ru-RU"),
            Lang::Fr => w!("fr-FR"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_round_trip_and_unknown_ones_are_rejected() {
        for lang in Lang::ALL {
            assert_eq!(Lang::parse(lang.code()), Some(lang));
            assert_eq!(Lang::parse(&lang.code().to_uppercase()), Some(lang));
        }
        assert_eq!(Lang::parse(""), None);
        assert_eq!(Lang::parse("xx"), None);
    }
}
