//! LocalizationService: JSON dictionaries embedded in the binary (AR / EN / FR / ES / DE).
pub const LANGS: [(&str, &str); 5] = [("ar", "العربية"), ("en", "English"), ("fr", "Français"), ("es", "Español"), ("de", "Deutsch")];

pub fn get(lang: &str) -> &'static str {
    match lang {
        "ar" => include_str!("../locales/ar.json"),
        "fr" => include_str!("../locales/fr.json"),
        "es" => include_str!("../locales/es.json"),
        "de" => include_str!("../locales/de.json"),
        _ => include_str!("../locales/en.json"),
    }
}

pub fn is_rtl(lang: &str) -> bool {
    lang == "ar"
}

/// System language if supported, otherwise English.
pub fn detect() -> String {
    let loc = sys_locale::get_locale().unwrap_or_default().to_lowercase();
    let short: String = loc.chars().take(2).collect();
    if LANGS.iter().any(|(c, _)| *c == short) {
        short
    } else {
        "en".into()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn all_dictionaries_have_same_keys() {
        let keys = |s: &str| {
            let v: serde_json::Value = serde_json::from_str(s).expect("valid json");
            let mut k: Vec<String> = v.as_object().unwrap().keys().cloned().collect();
            k.sort();
            k
        };
        let en = keys(super::get("en"));
        assert_eq!(en, keys(super::get("ar")), "ar keys differ");
        assert_eq!(en, keys(super::get("fr")), "fr keys differ");
        assert_eq!(en, keys(super::get("es")), "es keys differ");
        assert_eq!(en, keys(super::get("de")), "de keys differ");
    }
}
