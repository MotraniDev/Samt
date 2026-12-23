//! The bundled Adhkar are complete texts, not excerpts.

use samt_core::{AdhkarBasmala, AdhkarCatalog};

fn text_of(id: &str) -> String {
    AdhkarCatalog::all()
        .iter()
        .flat_map(|c| c.items.iter())
        .find(|i| i.id == id)
        .unwrap_or_else(|| panic!("no item {id}"))
        .arabic_text
        .clone()
}

/// Letters only, so that vowel marks and spelling of alef do not matter.
fn bare(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphabetic() && !('\u{064B}'..='\u{065F}').contains(c) && *c != '\u{0670}')
        .map(|c| if "أإآٱ".contains(c) { 'ا' } else { c })
        .collect()
}

#[test]
fn no_text_is_cut_off() {
    for item in AdhkarCatalog::all().iter().flat_map(|c| c.items.iter()) {
        assert!(!item.arabic_text.contains('…'), "{} is cut off", item.id);
    }
}

#[test]
fn once_truncated_texts_reach_their_last_words() {
    for (id, ending) in [
        ("p07", "وأشهد أن محمدا عبده ورسوله"),
        ("i04", "فإنه لا يغفر الذنوب إلا أنت"),
        ("sn01", "وضلع الدين وغلبة الرجال"),
        ("e05", "وعذاب في القبر"),
        ("q03", "وانصرنا على القوم الكافرين"),
        ("d03", "وأصلح لي شأني كله لا إله إلا أنت"),
    ] {
        assert!(bare(&text_of(id)).ends_with(&bare(ending)), "{id}");
    }
}

#[test]
fn the_sleep_surahs_are_all_three() {
    let item = AdhkarCatalog::all()
        .iter()
        .flat_map(|c| c.items.iter())
        .find(|i| i.id == "s09")
        .unwrap();
    let body = bare(AdhkarBasmala::body_arabic(item));
    for opening in ["قل هو الله أحد", "قل أعوذ برب الفلق", "قل أعوذ برب الناس"]
    {
        assert!(body.contains(&bare(opening)), "{opening}");
    }
    assert_eq!(item.repeat_count, 3);
}
