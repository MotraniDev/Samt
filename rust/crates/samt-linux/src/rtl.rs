use rune::{El, row};

/// Logical layout direction for SAMT views.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Rtl,
    Ltr,
}

impl Direction {
    pub fn is_rtl(self) -> bool {
        matches!(self, Direction::Rtl)
    }
}

/// Build a horizontal row in logical `start -> end` order.
///
/// Rune's flexbox does not provide container-level `FlowDirection::RightToLeft`,
/// so `logical_row` reverses children when `dir == Direction::Rtl` so callers
/// always author layouts in logical order.
pub fn logical_row<I>(dir: Direction, children: I) -> El
where
    I: IntoIterator<Item = El>,
{
    let mut items: Vec<El> = children.into_iter().collect();
    if dir.is_rtl() {
        items.reverse();
    }
    let mut r = row();
    for child in items {
        r = r.child(child);
    }
    r
}

/// Align column children toward the logical start edge (right in RTL, left in LTR).
pub fn align_start(el: El, dir: Direction) -> El {
    if dir.is_rtl() {
        el.items_end()
    } else {
        el.items_start()
    }
}

/// Align column children toward the logical end edge (left in RTL, right in LTR).
pub fn align_end(el: El, dir: Direction) -> El {
    if dir.is_rtl() {
        el.items_start()
    } else {
        el.items_end()
    }
}

/// Wrap an LTR token (coordinates, ranges like `0–9`, timezone offsets) in
/// Unicode BiDi isolate marks (LRI..PDI) so it renders left-to-right inside an
/// Arabic RTL sentence per UAX #9.
pub fn bidi_isolate_ltr(text: &str) -> String {
    format!("\u{2066}{text}\u{2069}")
}

/// Always enforce Western/Latin digits `0–9` (never Arabic-Indic `٠–٩` or
/// Eastern Arabic-Indic `۰–۹`), matching `Samt.Core.Formatting.LatinDigits`.
pub fn ensure_latin_digits(input: &str) -> String {
    input
        .chars()
        .map(|ch| match ch {
            '\u{0660}'..='\u{0669}' => char::from_u32('0' as u32 + (ch as u32 - 0x0660)).unwrap(),
            '\u{06F0}'..='\u{06F9}' => char::from_u32('0' as u32 + (ch as u32 - 0x06F0)).unwrap(),
            other => other,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_arabic_indic_and_eastern_digits_to_latin() {
        assert_eq!(
            ensure_latin_digits("الأذان الساعة ١٥:٤٢"),
            "الأذان الساعة 15:42"
        );
        assert_eq!(ensure_latin_digits("۰۱۲۳۴۵۶۷۸۹"), "0123456789");
        assert_eq!(ensure_latin_digits("05:42"), "05:42");
    }

    #[test]
    fn wraps_ltr_token_with_bidi_isolates() {
        let isolated = bidi_isolate_ltr("31.60°N, 2.42°W");
        assert!(isolated.starts_with('\u{2066}'));
        assert!(isolated.ends_with('\u{2069}'));
        assert!(isolated.contains("31.60°N, 2.42°W"));
    }
}
