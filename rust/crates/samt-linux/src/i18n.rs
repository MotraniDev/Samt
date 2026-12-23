use std::collections::BTreeMap;
use std::sync::OnceLock;

use samt_core::PrayerEvent;

use crate::rtl::Direction;

const AR_JSON: &str = include_str!("../i18n/ar.json");
const EN_JSON: &str = include_str!("../i18n/en.json");
const FR_JSON: &str = include_str!("../i18n/fr.json");
const ES_JSON: &str = include_str!("../i18n/es.json");

struct Catalogs {
    ar: BTreeMap<String, String>,
    en: BTreeMap<String, String>,
    fr: BTreeMap<String, String>,
    es: BTreeMap<String, String>,
}

fn catalogs() -> &'static Catalogs {
    static CATALOGS: OnceLock<Catalogs> = OnceLock::new();
    CATALOGS.get_or_init(|| Catalogs {
        ar: serde_json::from_str(AR_JSON).expect("valid ar.json"),
        en: serde_json::from_str(EN_JSON).expect("valid en.json"),
        fr: serde_json::from_str(FR_JSON).expect("valid fr.json"),
        es: serde_json::from_str(ES_JSON).expect("valid es.json"),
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
