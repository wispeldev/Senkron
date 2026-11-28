use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppLang {
    Tr,
    En,
}

impl AppLang {
    pub fn code(self) -> &'static str {
        match self {
            Self::Tr => "tr",
            Self::En => "en",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Tr => "TR",
            Self::En => "EN",
        }
    }

    pub fn from_code(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "tr" | "tr-tr" | "turkish" => Some(Self::Tr),
            "en" | "en-us" | "en-gb" | "english" => Some(Self::En),
            _ => None,
        }
    }

    pub fn toggled(self) -> Self {
        match self {
            Self::Tr => Self::En,
            Self::En => Self::Tr,
        }
    }
}

const LANG_UNSET: u8 = 0;
const LANG_TR: u8 = 1;
const LANG_EN: u8 = 2;

static CURRENT_LANG: AtomicU8 = AtomicU8::new(LANG_UNSET);

pub fn detect_system_lang() -> AppLang {
    if let Ok(env_lang) = std::env::var("SENKRON_LANG") {
        if let Some(parsed) = AppLang::from_code(&env_lang) {
            return parsed;
        }
    }
    #[cfg(windows)]
    {
        extern "system" {
            fn GetUserDefaultUILanguage() -> u16;
        }
        let lang_id = unsafe { GetUserDefaultUILanguage() };
        // Primary language ID 0x1F = LANG_TURKISH
        if (lang_id & 0x03FF) == 0x1F {
            return AppLang::Tr;
        }
        AppLang::En
    }
    #[cfg(not(windows))]
    {
        if let Ok(v) = std::env::var("LANG") {
            if v.to_ascii_lowercase().starts_with("tr") {
                return AppLang::Tr;
            }
        }
        AppLang::En
    }
}

pub fn init_lang(saved_code: Option<&str>) -> AppLang {
    // Explicit SENKRON_LANG environment override always wins (useful for testing/automation)
    if let Ok(env_lang) = std::env::var("SENKRON_LANG") {
        if let Some(parsed) = AppLang::from_code(&env_lang) {
            set_lang(parsed);
            return parsed;
        }
    }
    let resolved = saved_code
        .and_then(AppLang::from_code)
        .unwrap_or_else(detect_system_lang);
    set_lang(resolved);
    resolved
}

pub fn lang() -> AppLang {
    match CURRENT_LANG.load(Ordering::Relaxed) {
        LANG_TR => AppLang::Tr,
        LANG_EN => AppLang::En,
        _ => {
            let detected = detect_system_lang();
            set_lang(detected);
            detected
        }
    }
}

pub fn set_lang(new_lang: AppLang) {
    let val = match new_lang {
        AppLang::Tr => LANG_TR,
        AppLang::En => LANG_EN,
    };
    CURRENT_LANG.store(val, Ordering::Relaxed);
}

#[inline]
pub fn is_en() -> bool {
    lang() == AppLang::En
}

#[inline]
pub fn tr<'a>(tr_text: &'a str, en_text: &'a str) -> &'a str {
    if is_en() {
        en_text
    } else {
        tr_text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_lang_parse_and_switch() {
        assert_eq!(AppLang::from_code("en"), Some(AppLang::En));
        assert_eq!(AppLang::from_code("TR"), Some(AppLang::Tr));
        assert_eq!(AppLang::from_code("fr"), None);
        set_lang(AppLang::En);
        assert_eq!(tr("Merhaba", "Hello"), "Hello");
        set_lang(AppLang::Tr);
        assert_eq!(tr("Merhaba", "Hello"), "Merhaba");
    }
}
