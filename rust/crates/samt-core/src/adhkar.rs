use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

/// Named offline remembrance collection matching `Samt.Core.Adhkar.AdhkarCollectionKind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AdhkarCollectionKind {
    Morning = 0,
    Evening = 1,
    AfterPrayer = 2,
    Sleep = 3,
    WakeUp = 4,
    Tasbeeh = 5,
    Istighfar = 6,
    Salawat = 7,
    GeneralDuas = 8,
    Home = 9,
    Adhan = 10,
    Mosque = 11,
    Travel = 12,
    Food = 13,
    Clothing = 14,
    Sickness = 15,
    Distress = 16,
    Misc = 17,
    Prayer = 18,
    QuranDuas = 19,
    SunnahDuas = 20,
}

impl AdhkarCollectionKind {
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Morning => "morning",
            Self::Evening => "evening",
            Self::AfterPrayer => "after-prayer",
            Self::Sleep => "sleep",
            Self::WakeUp => "wake-up",
            Self::Tasbeeh => "tasbeeh",
            Self::Istighfar => "istighfar",
            Self::Salawat => "salawat",
            Self::GeneralDuas => "general-duas",
            Self::Home => "home",
            Self::Adhan => "adhan",
            Self::Mosque => "mosque",
            Self::Travel => "travel",
            Self::Food => "food",
            Self::Clothing => "clothing",
            Self::Sickness => "sickness",
            Self::Distress => "distress",
            Self::Misc => "misc",
            Self::Prayer => "prayer",
            Self::QuranDuas => "quran-duas",
            Self::SunnahDuas => "sunnah-duas",
        }
    }

    pub fn parse_slug(s: &str) -> Option<Self> {
        let norm: String = s
            .trim()
            .to_ascii_lowercase()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect();
        match norm.as_str() {
            "morning" => Some(Self::Morning),
            "evening" => Some(Self::Evening),
            "afterprayer" => Some(Self::AfterPrayer),
            "sleep" => Some(Self::Sleep),
            "wakeup" => Some(Self::WakeUp),
            "tasbeeh" => Some(Self::Tasbeeh),
            "istighfar" => Some(Self::Istighfar),
            "salawat" => Some(Self::Salawat),
            "generalduas" => Some(Self::GeneralDuas),
            "home" => Some(Self::Home),
            "adhan" => Some(Self::Adhan),
            "mosque" => Some(Self::Mosque),
            "travel" => Some(Self::Travel),
            "food" => Some(Self::Food),
            "clothing" => Some(Self::Clothing),
            "sickness" => Some(Self::Sickness),
            "distress" => Some(Self::Distress),
            "misc" => Some(Self::Misc),
            "prayer" => Some(Self::Prayer),
            "quranduas" => Some(Self::QuranDuas),
            "sunnahduas" => Some(Self::SunnahDuas),
            _ => None,
        }
    }
}

/// Library browse group matching `Samt.Core.Adhkar.AdhkarLibraryGroup`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum AdhkarLibraryGroup {
    Daily = 0,
    PrayerRelated = 1,
    LifeSituations = 2,
    PraiseAndDuas = 3,
}

impl AdhkarLibraryGroup {
    pub const ALL: [Self; 4] = [
        Self::Daily,
        Self::PrayerRelated,
        Self::PraiseAndDuas,
        Self::LifeSituations,
    ];

    pub const fn i18n_key(self) -> &'static str {
        match self {
            Self::Daily => "adhkar.group.daily",
            Self::PrayerRelated => "adhkar.group.prayer",
            Self::LifeSituations => "adhkar.group.life",
            Self::PraiseAndDuas => "adhkar.group.praise",
        }
    }
}

/// One remembrance item (Arabic primary).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdhkarItem {
    pub id: String,
    pub arabic_text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub translation_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub benefit_text: Option<String>,
    #[serde(default = "default_repeat")]
    pub repeat_count: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    #[serde(default)]
    pub is_quranic_surah: bool,
    #[serde(default)]
    pub is_ayat_al_kursi: bool,
}

fn default_repeat() -> i32 {
    1
}

/// Offline collection of remembrance items with library metadata.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdhkarCollection {
    pub kind: AdhkarCollectionKind,
    pub title_key: String,
    pub items: Vec<AdhkarItem>,
    pub group: AdhkarLibraryGroup,
    #[serde(default)]
    pub is_schedulable: bool,
    #[serde(default)]
    pub icon_hint: String,
    #[serde(default)]
    pub source_key: String,
}

/// Offline Adhkar library extracted verbatim from canonical `Samt.Core.Adhkar.AdhkarCatalog`.
pub struct AdhkarCatalog;

impl AdhkarCatalog {
    pub fn all() -> &'static [AdhkarCollection] {
        static CATALOG: OnceLock<Vec<AdhkarCollection>> = OnceLock::new();
        CATALOG.get_or_init(|| {
            let raw = include_str!("../data/adhkar-catalog.json");
            serde_json::from_str(raw).expect("embedded adhkar-catalog.json must be valid")
        })
    }

    pub fn get(kind: AdhkarCollectionKind) -> &'static AdhkarCollection {
        Self::all()
            .iter()
            .find(|c| c.kind == kind)
            .expect("all AdhkarCollectionKind entries exist in adhkar-catalog.json")
    }

    pub fn by_group(group: AdhkarLibraryGroup) -> Vec<&'static AdhkarCollection> {
        Self::all().iter().filter(|c| c.group == group).collect()
    }
}

/// Quranic chrome (istiʿādhah / basmala) helper matching `Samt.Core.Adhkar.AdhkarBasmala`.
pub struct AdhkarBasmala;

impl AdhkarBasmala {
    pub const CHROME_TEXT: &'static str = "بسم الله الرحمن الرحيم";
    pub const ISTIADHAH_CHROME_TEXT: &'static str = "أعوذ بالله من الشيطان الرجيم";
    pub const VOCALIZED_PREFIX: &'static str = "بِسْمِ اللَّهِ الرَّحْمَٰنِ الرَّحِيمِ";
    pub const ISTIADHAH_VOCALIZED_PREFIX: &'static str = "أَعُوذُ بِاللهِ مِنَ الشَّيْطَانِ الرَّجِيمِ";

    pub const fn shows_basmala(item: &AdhkarItem) -> bool {
        item.is_quranic_surah || item.is_ayat_al_kursi
    }

    pub const fn shows_istiadhah(item: &AdhkarItem) -> bool {
        item.is_ayat_al_kursi
    }

    pub fn body_arabic(item: &AdhkarItem) -> &str {
        if item.is_ayat_al_kursi {
            return strip_leading_prefix(&item.arabic_text, Self::ISTIADHAH_VOCALIZED_PREFIX);
        }
        if item.is_quranic_surah {
            return strip_leading_prefix(&item.arabic_text, Self::VOCALIZED_PREFIX);
        }
        &item.arabic_text
    }
}

fn strip_leading_prefix<'a>(text: &'a str, prefix: &str) -> &'a str {
    let Some(rest) = text.strip_prefix(prefix) else {
        return text;
    };
    let rest = rest.trim_start();
    let rest = rest.strip_prefix('.').map(str::trim_start).unwrap_or(rest);
    if rest.is_empty() { text } else { rest }
}

/// In-session reading progress matching `Samt.Core.Adhkar.AdhkarReadingSession`.
#[derive(Clone, Debug, Default)]
pub struct AdhkarReadingSession {
    counts: BTreeMap<String, i32>,
    collection_kind: Option<AdhkarCollectionKind>,
}

impl AdhkarReadingSession {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn collection(&self) -> Option<&'static AdhkarCollection> {
        self.collection_kind.map(AdhkarCatalog::get)
    }

    pub fn bind(&mut self, kind: AdhkarCollectionKind, reset: bool) {
        self.collection_kind = Some(kind);
        if reset {
            self.reset();
        }
    }

    pub fn reset(&mut self) {
        self.counts.clear();
    }

    pub fn get_count(&self, item_id: &str) -> i32 {
        self.counts.get(item_id).copied().unwrap_or(0)
    }

    pub fn get_target(item: &AdhkarItem) -> i32 {
        item.repeat_count.max(1)
    }

    pub fn is_item_complete(&self, item: &AdhkarItem) -> bool {
        self.get_count(&item.id) >= Self::get_target(item)
    }

    pub fn increment(&mut self, item: &AdhkarItem) -> i32 {
        let target = Self::get_target(item);
        let next = (self.get_count(&item.id) + 1).min(target);
        self.counts.insert(item.id.clone(), next);
        next
    }

    pub fn mark_complete(&mut self, item: &AdhkarItem) {
        self.counts.insert(item.id.clone(), Self::get_target(item));
    }

    pub fn reset_item(&mut self, item: &AdhkarItem) {
        self.counts.remove(&item.id);
    }

    pub fn completed_item_count(&self) -> usize {
        self.collection()
            .map(|c| c.items.iter().filter(|i| self.is_item_complete(i)).count())
            .unwrap_or(0)
    }

    pub fn total_items(&self) -> usize {
        self.collection().map(|c| c.items.len()).unwrap_or(0)
    }

    pub fn item_progress(&self) -> f64 {
        let total = self.total_items();
        if total == 0 {
            0.0
        } else {
            self.completed_item_count() as f64 / total as f64
        }
    }

    pub fn completed_repetitions(&self) -> i32 {
        self.collection()
            .map(|c| {
                c.items
                    .iter()
                    .map(|i| self.get_count(&i.id).min(Self::get_target(i)))
                    .sum()
            })
            .unwrap_or(0)
    }

    pub fn total_repetitions(&self) -> i32 {
        self.collection()
            .map(|c| c.items.iter().map(Self::get_target).sum())
            .unwrap_or(0)
    }

    pub fn repetition_progress(&self) -> f64 {
        let total = self.total_repetitions();
        if total == 0 {
            0.0
        } else {
            self.completed_repetitions() as f64 / total as f64
        }
    }
}

/// Pure navigation helper matching `Samt.Core.Adhkar.AdhkarAutoAdvance`.
pub struct AdhkarAutoAdvance;

impl AdhkarAutoAdvance {
    pub const fn should_advance(
        enabled: bool,
        item_complete: bool,
        index: usize,
        item_count: usize,
    ) -> bool {
        enabled && item_complete && item_count > 0 && index + 1 < item_count
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_matches_canonical_counts_and_schedulable_set() {
        let all = AdhkarCatalog::all();
        assert_eq!(all.len(), 21);
        let total_items: usize = all.iter().map(|c| c.items.len()).sum();
        assert_eq!(total_items, 135);

        let schedulable: Vec<_> = all
            .iter()
            .filter(|c| c.is_schedulable)
            .map(|c| c.kind)
            .collect();
        assert_eq!(
            schedulable,
            vec![
                AdhkarCollectionKind::Morning,
                AdhkarCollectionKind::Evening,
                AdhkarCollectionKind::Sleep,
                AdhkarCollectionKind::AfterPrayer,
            ]
        );
        assert_eq!(
            AdhkarCatalog::get(AdhkarCollectionKind::Morning)
                .items
                .len(),
            30
        );
    }

    #[test]
    fn basmala_and_istiadhah_strip_prefixes() {
        let morning = AdhkarCatalog::get(AdhkarCollectionKind::Morning);
        let kursi = &morning.items[0];
        assert!(AdhkarBasmala::shows_istiadhah(kursi));
        assert!(AdhkarBasmala::shows_basmala(kursi));
        let kursi_body = AdhkarBasmala::body_arabic(kursi);
        assert!(!kursi_body.starts_with(AdhkarBasmala::ISTIADHAH_VOCALIZED_PREFIX));
        assert!(kursi_body.starts_with("اللَّهُ لَا إِلَٰهَ"));

        let ikhlas = &morning.items[1];
        assert!(!AdhkarBasmala::shows_istiadhah(ikhlas));
        assert!(AdhkarBasmala::shows_basmala(ikhlas));
        let ikhlas_body = AdhkarBasmala::body_arabic(ikhlas);
        assert!(!ikhlas_body.starts_with(AdhkarBasmala::VOCALIZED_PREFIX));
        assert!(ikhlas_body.starts_with("قُلْ هُوَ اللَّهُ"));
    }

    #[test]
    fn reading_session_and_auto_advance() {
        let mut session = AdhkarReadingSession::new();
        session.bind(AdhkarCollectionKind::Morning, true);
        let ikhlas = &AdhkarCatalog::get(AdhkarCollectionKind::Morning).items[1];
        assert_eq!(AdhkarReadingSession::get_target(ikhlas), 3);
        assert_eq!(session.increment(ikhlas), 1);
        assert!(!session.is_item_complete(ikhlas));
        assert!(!AdhkarAutoAdvance::should_advance(true, false, 1, 30));
        assert_eq!(session.increment(ikhlas), 2);
        assert_eq!(session.increment(ikhlas), 3);
        assert_eq!(session.increment(ikhlas), 3); // capped
        assert!(session.is_item_complete(ikhlas));
        assert!(AdhkarAutoAdvance::should_advance(true, true, 1, 30));
        assert!(!AdhkarAutoAdvance::should_advance(false, true, 1, 30));
        assert!(!AdhkarAutoAdvance::should_advance(true, true, 29, 30));
        assert_eq!(session.completed_item_count(), 1);
        assert_eq!(session.completed_repetitions(), 3);
    }
}
