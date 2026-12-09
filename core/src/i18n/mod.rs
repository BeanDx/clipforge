//! UI language. Strings in code are written in English and double as lookup keys;
//! `ru.rs` holds the Russian translations. A missing translation just falls back to English.
//!
//! `t!("Save")` translates a literal, `t!("{n} kills", n)` or `t!("{n} kills", n = list.len())`
//! fills `{name}` placeholders after translating. Number formatting goes in the argument
//! (`v = format!("{v:.1}")`), so translators only ever see plain `{name}` slots.
use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU8, Ordering};

mod ru;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    Ru,
}

static LANG: AtomicU8 = AtomicU8::new(0);

pub fn set(lang: Lang) {
    LANG.store(lang as u8, Ordering::Relaxed);
}

pub fn current() -> Lang {
    if LANG.load(Ordering::Relaxed) == Lang::Ru as u8 { Lang::Ru } else { Lang::En }
}

/// "en" or "ru", for passing the language on to helper processes
pub fn code() -> &'static str {
    match current() {
        Lang::En => "en",
        Lang::Ru => "ru",
    }
}

/// Setting value ("auto", "en", "ru") to a language; "auto" follows the Windows UI language.
pub fn resolve(setting: &str) -> Lang {
    match setting {
        "en" => Lang::En,
        "ru" => Lang::Ru,
        _ => system(),
    }
}

#[cfg(windows)]
pub fn system() -> Lang {
    let id = unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() };
    // primary language id lives in the low 10 bits; 0x19 = Russian, 0x23 = Belarusian
    match id & 0x3ff {
        0x19 | 0x23 => Lang::Ru,
        _ => Lang::En,
    }
}

#[cfg(not(windows))]
pub fn system() -> Lang {
    let v = std::env::var("LANG").unwrap_or_default();
    if v.starts_with("ru") { Lang::Ru } else { Lang::En }
}

pub fn tr(en: &'static str) -> &'static str {
    if current() == Lang::En {
        return en;
    }
    ru_table().get(en).copied().unwrap_or(en)
}

fn ru_table() -> &'static HashMap<&'static str, &'static str> {
    static RU: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    RU.get_or_init(|| ru::RU.iter().copied().collect())
}

/// For text that isn't a literal in our code: history tags, labels coming from the parser scripts.
/// Stored text may be in either language, so this looks it up both ways.
pub fn tr_any(s: &str) -> &str {
    match current() {
        Lang::Ru => ru_table().get(s).copied().unwrap_or(s),
        Lang::En => to_en(s),
    }
}

/// Translated text back to its English key, whatever the current language. Unknown text is returned as is.
pub fn to_en(s: &str) -> &str {
    static BACK: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    BACK.get_or_init(|| ru::RU.iter().map(|&(en, ru)| (ru, en)).collect()).get(s).copied().unwrap_or(s)
}

/// If `s` is a translation of `tpl` (a template with one `{name}` slot), returns `tpl` filled with
/// the same value: the translated "clutch 1v3" gives "clutch 1v3" back.
pub fn untranslate(tpl: &'static str, s: &str) -> Option<String> {
    let split = |x: &'static str| {
        let (a, rest) = x.split_once('{')?;
        Some((a, rest.split_once('}')?.1))
    };
    let (ta, tb) = split(ru_table().get(tpl)?)?;
    let v = s.strip_prefix(ta)?.strip_suffix(tb)?;
    let (ea, eb) = split(tpl)?;
    (!v.is_empty()).then(|| format!("{ea}{v}{eb}"))
}

/// `plural(5, "{n} highlight", "{n} highlights")`. The translated entry for the plural key holds all
/// three forms separated by `|` (one, few, many).
pub fn plural(n: u64, one: &'static str, other: &'static str) -> String {
    let tpl = match current() {
        Lang::En => if n == 1 { one } else { other },
        Lang::Ru => {
            let forms: Vec<&str> = tr(other).split('|').collect();
            let idx = match (n % 10, n % 100) {
                (1, x) if x != 11 => 0,
                (2..=4, x) if !(12..=14).contains(&x) => 1,
                _ => 2,
            };
            forms.get(idx).or(forms.last()).copied().unwrap_or(other)
        }
    };
    fill(tpl, &[("n", n.to_string())])
}

/// Replaces `{name}` in an already translated template. Unknown names are left as is.
pub fn fill(tpl: &str, args: &[(&str, String)]) -> String {
    let mut out = String::with_capacity(tpl.len() + 16);
    let mut rest = tpl;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let hit = after.find('}').and_then(|close| {
            let name = &after[..close];
            args.iter().find(|(k, _)| *k == name).map(|(_, v)| (v, close))
        });
        match hit {
            Some((v, close)) => {
                out.push_str(v);
                rest = &after[close + 1..];
            }
            None => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

#[macro_export]
macro_rules! t {
    ($s:literal) => {
        $crate::i18n::tr($s)
    };
    ($s:literal, $($k:ident $(= $v:expr)?),+ $(,)?) => {
        $crate::i18n::fill($crate::i18n::tr($s), &[$((stringify!($k), $crate::__t_arg!($k $(, $v)?))),+])
    };
}

#[doc(hidden)]
#[macro_export]
macro_rules! __t_arg {
    ($k:ident) => {
        $k.to_string()
    };
    ($k:ident, $v:expr) => {
        $v.to_string()
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn untranslates_templates() {
        let saved = ru_table()["clutch 1v{n}"].replace("{n}", "3");
        assert_eq!(untranslate("clutch 1v{n}", &saved).as_deref(), Some("clutch 1v3"));
        assert_eq!(untranslate("clutch 1v{n}", "clutch 1v3"), None);
        assert_eq!(crate::demo::norm_tag(&saved), "clutch 1v3");
        assert_eq!(crate::demo::norm_tag("wallbang"), "wallbang");
    }

    #[test]
    fn fills_named_slots() {
        let s = fill("{a} of {b}, {missing} {", &[("a", "1".into()), ("b", "2".into())]);
        assert_eq!(s, "1 of 2, {missing} {");
    }
}
