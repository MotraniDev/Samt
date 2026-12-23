use std::collections::BTreeMap;
use std::fmt;
use std::sync::OnceLock;

use samt_core::PrayerEvent;
use serde::de::{Deserializer as _, MapAccess, Visitor};

use crate::rtl::Direction;

/// The string files of one language, `i18n/<lang>/<area>.json`, as
/// `(area, json)` pairs.
macro_rules! area_files {
    ($lang:literal) => {
        area_files!(
            $lang, "common", "today", "locations", "alerts", "adhkar", "calendar", "sounds", "about", "diag", "wizard"
        )
    };
    ($lang:literal, $($area:literal),+) => {
        &[$((
            $area,
            include_str!(concat!("../i18n/", $lang, "/", $area, ".json")),
        )),+]
    };
}

const AR_FILES: &[(&str, &str)] = area_files!("ar");
const EN_FILES: &[(&str, &str)] = area_files!("en");
const FR_FILES: &[(&str, &str)] = area_files!("fr");
const ES_FILES: &[(&str, &str)] = area_files!("es");

struct Catalogs {
    ar: BTreeMap<String, String>,
    en: BTreeMap<String, String>,
    fr: BTreeMap<String, String>,
    es: BTreeMap<String, String>,
}

/// Reads one JSON object of strings, keeping repeated keys so they can be
/// reported.
struct Entries;

impl<'de> Visitor<'de> for Entries {
    type Value = Vec<(String, String)>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("an object of strings")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut entries = Vec::new();
        while let Some(entry) = map.next_entry()? {
            entries.push(entry);
        }
        Ok(entries)
    }
}

/// One table from all the area files of a language; a key may appear only once.
fn merge(files: &[(&str, &str)]) -> Result<BTreeMap<String, String>, String> {
    let mut table = BTreeMap::new();
    for (area, json) in files {
        let mut reader = serde_json::Deserializer::from_str(json);
        let entries = reader
            .deserialize_map(Entries)
            .and_then(|entries| reader.end().map(|()| entries))
            .map_err(|err| format!("{area}.json: {err}"))?;
        for (key, value) in entries {
            if table.insert(key.clone(), value).is_some() {
                return Err(format!("{area}.json: duplicate key {key}"));
            }
        }
    }
    Ok(table)
}

fn catalogs() -> &'static Catalogs {
    static CATALOGS: OnceLock<Catalogs> = OnceLock::new();
    CATALOGS.get_or_init(|| Catalogs {
        ar: merge(AR_FILES).expect("valid ar strings"),
        en: merge(EN_FILES).expect("valid en strings"),
        fr: merge(FR_FILES).expect("valid fr strings"),
        es: merge(ES_FILES).expect("valid es strings"),
    })
}

pub fn normalize_lang(lang: &str) -> &'static str {
    let lower = lang.trim().to_ascii_lowercase();
    if lower.starts_with("en") {
        "en"
    } else if lower.starts_with("fr") {
        "fr"
    } else if lower.starts_with("es") {
        "es"
    } else {
        "ar"
    }
}

pub fn direction_for(lang: &str) -> Direction {
    if normalize_lang(lang) == "ar" {
        Direction::Rtl
    } else {
        Direction::Ltr
    }
}

pub fn t<'a>(lang: &str, key: &'a str) -> &'a str {
    let cats = catalogs();
    let table = match normalize_lang(lang) {
        "en" => &cats.en,
        "fr" => &cats.fr,
        "es" => &cats.es,
        _ => &cats.ar,
    };
    table
        .get(key)
        .or_else(|| cats.en.get(key))
        .map(String::as_str)
        .unwrap_or(key)
}

pub fn prayer_name(lang: &str, event: PrayerEvent) -> &'static str {
    match normalize_lang(lang) {
        "ar" => match event {
            PrayerEvent::Fajr => "الفجر",
            PrayerEvent::Sunrise => "الشروق",
            PrayerEvent::Dhuhr => "الظهر",
            PrayerEvent::Asr => "العصر",
            PrayerEvent::Maghrib => "المغرب",
            PrayerEvent::Isha => "العشاء",
            PrayerEvent::Imsak => "الإمساك",
            PrayerEvent::Midnight => "منتصف الليل",
            PrayerEvent::Jumuah => "الجمعة",
        },
        "fr" => match event {
            PrayerEvent::Fajr => "Fajr",
            PrayerEvent::Sunrise => "Lever du soleil",
            PrayerEvent::Dhuhr => "Dhuhr",
            PrayerEvent::Asr => "Asr",
            PrayerEvent::Maghrib => "Maghrib",
            PrayerEvent::Isha => "Isha",
            PrayerEvent::Imsak => "Imsak",
            PrayerEvent::Midnight => "Minuit",
            PrayerEvent::Jumuah => "Jumu'ah",
        },
        "es" => match event {
            PrayerEvent::Fajr => "Fajr",
            PrayerEvent::Sunrise => "Amanecer",
            PrayerEvent::Dhuhr => "Dhuhr",
            PrayerEvent::Asr => "Asr",
            PrayerEvent::Maghrib => "Maghrib",
            PrayerEvent::Isha => "Isha",
            PrayerEvent::Imsak => "Imsak",
            PrayerEvent::Midnight => "Medianoche",
            PrayerEvent::Jumuah => "Yumu'ah",
        },
        _ => match event {
            PrayerEvent::Fajr => "Fajr",
            PrayerEvent::Sunrise => "Sunrise",
            PrayerEvent::Dhuhr => "Dhuhr",
            PrayerEvent::Asr => "Asr",
            PrayerEvent::Maghrib => "Maghrib",
            PrayerEvent::Isha => "Isha",
            PrayerEvent::Imsak => "Imsak",
            PrayerEvent::Midnight => "Midnight",
            PrayerEvent::Jumuah => "Jumu'ah",
        },
    }
}

pub fn hijri_month_name(lang: &str, month: i32) -> &'static str {
    let idx = (month.clamp(1, 12) - 1) as usize;
    match normalize_lang(lang) {
        "ar" => [
            "محرم",
            "صفر",
            "ربيع الأول",
            "ربيع الآخر",
            "جمادى الأولى",
            "جمادى الآخرة",
            "رجب",
            "شعبان",
            "رمضان",
            "شوال",
            "ذو القعدة",
            "ذو الحجة",
        ][idx],
        _ => [
            "Muharram",
            "Safar",
            "Rabi' al-Awwal",
            "Rabi' al-Thani",
            "Jumada al-Ula",
            "Jumada al-Akhirah",
            "Rajab",
            "Sha'ban",
            "Ramadan",
            "Shawwal",
            "Dhu al-Qi'dah",
            "Dhu al-Hijjah",
        ][idx],
    }
}

pub fn gregorian_month_short(lang: &str, month: u32) -> &'static str {
    let idx = (month.clamp(1, 12) - 1) as usize;
    match normalize_lang(lang) {
        "ar" => [
            "يناير",
            "فبراير",
            "مارس",
            "أبريل",
            "مايو",
            "يونيو",
            "يوليو",
            "أغسطس",
            "سبتمبر",
            "أكتوبر",
            "نوفمبر",
            "ديسمبر",
        ][idx],
        "fr" => [
            "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.",
            "nov.", "déc.",
        ][idx],
        "es" => [
            "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic",
        ][idx],
        _ => [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ][idx],
    }
}

pub fn language_label(lang: &str) -> &'static str {
    match normalize_lang(lang) {
        "en" => "English",
        "fr" => "Français",
        "es" => "Español",
        _ => "العربية",
    }
}

pub const SUPPORTED_LANGUAGES: [&str; 4] = ["ar", "en", "fr", "es"];

#[cfg(test)]
mod tests {
    use super::*;
    use samt_core::{AdhkarCatalog, CountryCalendarCatalog, IslamicObservanceCatalog};

    #[test]
    fn a_key_may_appear_only_once_in_a_language() {
        let across = merge(&[("common", r#"{"a":"1"}"#), ("today", r#"{"a":"2"}"#)]);
        assert_eq!(across.unwrap_err(), "today.json: duplicate key a");
        let within = merge(&[("common", r#"{"a":"1","a":"2"}"#)]);
        assert_eq!(within.unwrap_err(), "common.json: duplicate key a");

        for files in [AR_FILES, EN_FILES, FR_FILES, ES_FILES] {
            merge(files).unwrap();
        }
    }

    #[test]
    fn text_after_the_closing_brace_is_an_error() {
        let broken = merge(&[("common", r#"{"a":"1"} "b":"2" }"#)]);
        assert!(broken.unwrap_err().starts_with("common.json: "));
    }

    #[test]
    fn every_string_file_is_loaded() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("i18n");
        for (lang, files) in [
            ("ar", AR_FILES),
            ("en", EN_FILES),
            ("fr", FR_FILES),
            ("es", ES_FILES),
        ] {
            let mut on_disk: Vec<String> = std::fs::read_dir(root.join(lang))
                .unwrap()
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                .collect();
            on_disk.sort();
            let mut loaded: Vec<String> = files
                .iter()
                .map(|(area, _)| format!("{area}.json"))
                .collect();
            loaded.sort();
            assert_eq!(on_disk, loaded, "{lang}: add the new area to area_files!");
        }
    }

    #[test]
    fn all_languages_have_the_same_keys() {
        let cats = catalogs();
        for (lang, table) in [("ar", &cats.ar), ("fr", &cats.fr), ("es", &cats.es)] {
            let missing: Vec<&String> =
                cats.en.keys().filter(|k| !table.contains_key(*k)).collect();
            let extra: Vec<&String> = table.keys().filter(|k| !cats.en.contains_key(*k)).collect();
            assert!(
                missing.is_empty() && extra.is_empty(),
                "{lang} differs from en; missing {missing:?}, extra {extra:?}"
            );
        }
    }

    #[test]
    fn catalogs_parse_and_fallback() {
        assert_eq!(t("ar", "app.name"), "سَمت");
        assert_eq!(t("en", "app.name"), "SAMT");
        assert_eq!(t("fr", "nav.today"), "Aujourd'hui");
        assert_eq!(t("es", "nav.today"), "Hoy");
        assert_eq!(t("ar", "missing.key"), "missing.key");
        assert_eq!(direction_for("ar"), Direction::Rtl);
        assert_eq!(direction_for("en"), Direction::Ltr);

        for c in AdhkarCatalog::all() {
            assert_ne!(
                t("ar", &c.title_key),
                c.title_key.as_str(),
                "missing ar key {}",
                c.title_key
            );
            assert_ne!(
                t("en", &c.title_key),
                c.title_key.as_str(),
                "missing en key {}",
                c.title_key
            );
        }
        for d in IslamicObservanceCatalog::all() {
            assert_ne!(
                t("ar", d.display_key),
                d.display_key,
                "missing ar key {}",
                d.display_key
            );
            assert_ne!(
                t("en", d.display_key),
                d.display_key,
                "missing en key {}",
                d.display_key
            );
        }
        for pkg in CountryCalendarCatalog::all() {
            for d in &pkg.definitions {
                assert_ne!(
                    t("ar", d.display_key),
                    d.display_key,
                    "missing ar key {}",
                    d.display_key
                );
                assert_ne!(
                    t("en", d.display_key),
                    d.display_key,
                    "missing en key {}",
                    d.display_key
                );
            }
        }
    }
}
