//! Languages for names in other languages (`name:fr`): the ones offered
//! first, with their own names (so the list needs no translation), and
//! what counts as a language code after a name key (`name:zh-Hans` yes,
//! `name:etymology` or `name:left` no).

/// Code and the language's own name; the most used in OSM names first,
/// then the rest by code.
pub const LANGUAGES: &[(&str, &str)] = &[
    ("en", "English"),
    ("es", "Español"),
    ("fr", "Français"),
    ("de", "Deutsch"),
    ("ru", "Русский"),
    ("zh", "中文"),
    ("ar", "العربية"),
    ("ja", "日本語"),
    ("pt", "Português"),
    ("it", "Italiano"),
    ("ca", "Català"),
    ("eu", "Euskara"),
    ("gl", "Galego"),
    ("ast", "Asturianu"),
    ("an", "Aragonés"),
    ("oc", "Occitan"),
    ("af", "Afrikaans"),
    ("am", "አማርኛ"),
    ("az", "Azərbaycanca"),
    ("be", "Беларуская"),
    ("bg", "Български"),
    ("bn", "বাংলা"),
    ("br", "Brezhoneg"),
    ("bs", "Bosanski"),
    ("cs", "Čeština"),
    ("cy", "Cymraeg"),
    ("da", "Dansk"),
    ("el", "Ελληνικά"),
    ("eo", "Esperanto"),
    ("et", "Eesti"),
    ("fa", "فارسی"),
    ("fi", "Suomi"),
    ("fy", "Frysk"),
    ("ga", "Gaeilge"),
    ("gd", "Gàidhlig"),
    ("gn", "Avañe'ẽ"),
    ("gu", "ગુજરાતી"),
    ("he", "עברית"),
    ("hi", "हिन्दी"),
    ("hr", "Hrvatski"),
    ("hu", "Magyar"),
    ("hy", "Հայերեն"),
    ("id", "Bahasa Indonesia"),
    ("is", "Íslenska"),
    ("ka", "ქართული"),
    ("kk", "Қазақша"),
    ("km", "ភាសាខ្មែរ"),
    ("kn", "ಕನ್ನಡ"),
    ("ko", "한국어"),
    ("ku", "Kurdî"),
    ("ky", "Кыргызча"),
    ("la", "Latina"),
    ("lb", "Lëtzebuergesch"),
    ("lo", "ລາວ"),
    ("lt", "Lietuvių"),
    ("lv", "Latviešu"),
    ("mk", "Македонски"),
    ("ml", "മലയാളം"),
    ("mn", "Монгол"),
    ("mr", "मराठी"),
    ("ms", "Bahasa Melayu"),
    ("mt", "Malti"),
    ("my", "မြန်မာ"),
    ("nah", "Nāhuatl"),
    ("ne", "नेपाली"),
    ("nl", "Nederlands"),
    ("no", "Norsk"),
    ("pa", "ਪੰਜਾਬੀ"),
    ("pl", "Polski"),
    ("ps", "پښتو"),
    ("qu", "Runa Simi"),
    ("rm", "Rumantsch"),
    ("ro", "Română"),
    ("sk", "Slovenčina"),
    ("sl", "Slovenščina"),
    ("sq", "Shqip"),
    ("sr", "Српски"),
    ("sv", "Svenska"),
    ("sw", "Kiswahili"),
    ("ta", "தமிழ்"),
    ("te", "తెలుగు"),
    ("tg", "Тоҷикӣ"),
    ("th", "ไทย"),
    ("tl", "Tagalog"),
    ("tr", "Türkçe"),
    ("uk", "Українська"),
    ("ur", "اردو"),
    ("uz", "Oʻzbekcha"),
    ("vi", "Tiếng Việt"),
    ("yo", "Yorùbá"),
    ("zu", "isiZulu"),
];

/// The language's own name, if it is in the list (`zh-Hans` as `zh`).
pub fn language_name(code: &str) -> Option<&'static str> {
    let base = code.split('-').next().unwrap_or(code);
    LANGUAGES.iter().find(|(c, _)| *c == code || *c == base).map(|(_, n)| *n)
}

/// Whether what follows a name key is a language code: two or three
/// lower-case letters, then optional subtags (`zh-Hans`, `sr-Latn`,
/// `de-CH`, `ja-Latn`).
pub fn is_language_code(s: &str) -> bool {
    let mut parts = s.split('-');
    let first = parts.next().unwrap_or("");
    (2..=3).contains(&first.len()) && first.chars().all(|c| c.is_ascii_lowercase()) && parts.all(|p| (2..=8).contains(&p.len()) && p.chars().all(|c| c.is_ascii_alphanumeric()))
}

/// The languages a name key has on an object: (language, key) for each
/// `{key}:{language}` among `present`.
pub fn translations<'a>(key: &str, present: impl Iterator<Item = &'a str>) -> Vec<(String, String)> {
    let prefix = format!("{key}:");
    let mut out: Vec<(String, String)> = present.filter_map(|k| k.strip_prefix(prefix.as_str()).filter(|l| is_language_code(l)).map(|l| (l.to_string(), k.to_string()))).collect();
    out.sort();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_suffixes() {
        for ok in ["es", "ast", "zh-Hans", "sr-Latn", "de-CH", "ja-Latn"] {
            assert!(is_language_code(ok), "{ok}");
        }
        for no in ["etymology", "left", "signed", "prefix", "EN", "e", "es-", "es_ES"] {
            assert!(!is_language_code(no), "{no}");
        }
        let t = translations("name", ["name", "name:fr", "name:etymology:wikidata", "name:eu", "old_name:es", "name:zh-Hans"].into_iter());
        assert_eq!(t.iter().map(|(l, _)| l.as_str()).collect::<Vec<_>>(), ["eu", "fr", "zh-Hans"]);
        assert_eq!(language_name("zh-Hans"), Some("中文"));
        assert_eq!(language_name("xx"), None);
    }
}
