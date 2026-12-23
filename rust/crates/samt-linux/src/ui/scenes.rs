//! Named states for headless snapshots (`--scene`).

use chrono::{TimeZone, Utc};
use samt_core::AdhkarCollectionKind;
use samt_ipc::ActiveAlertSnapshot;

use crate::sounds;
use crate::state::{State, Tab};
use crate::theme::ThemePackage;

pub(crate) fn scene_omarchy(s: &mut State) {
    s.package = ThemePackage::SystemOmarchy;
}
pub(crate) fn scene_english(s: &mut State) {
    s.settings.language = "en".into();
}
pub(crate) fn scene_final_minutes(s: &mut State) {
    s.now_utc = Utc.with_ymd_and_hms(2026, 12, 19, 14, 44, 15).unwrap();
}
pub(crate) fn scene_adhan_now(s: &mut State) {
    s.active_alert = Some(ActiveAlertSnapshot {
        kind: "PrayerStart".into(),
        prayer_id: "Asr".into(),
        prayer_name_ar: "العصر".into(),
        prayer_name_en: "Asr".into(),
        time_hm: "15:51".into(),
    });
}
pub(crate) fn scene_user_sound(s: &mut State) {
    s.tab = Tab::Settings;
    sounds::add(
        &mut s.settings,
        samt_core::UserSoundEntry {
            id: "user-scene".into(),
            display_name: "أذان المسجد الحرام".into(),
            file_path: "/nonexistent".into(),
            extra: Default::default(),
        },
    );
}
pub(crate) fn scene_adhkar(s: &mut State) {
    s.tab = Tab::Adhkar;
}
pub(crate) fn scene_adhkar_reader(s: &mut State) {
    s.tab = Tab::Adhkar;
    s.adhkar.open_collection(AdhkarCollectionKind::Morning);
}
pub(crate) fn scene_adhkar_surah(s: &mut State) {
    s.tab = Tab::Adhkar;
    s.adhkar.open_collection(AdhkarCollectionKind::AfterPrayer);
    s.adhkar.active_index = 8; // 9/12 Surah Al-Ikhlas (U+06DD)
}
pub(crate) fn scene_calendar(s: &mut State) {
    s.tab = Tab::Calendar;
}
pub(crate) fn scene_locations(s: &mut State) {
    s.tab = Tab::Locations;
}
pub(crate) fn scene_settings(s: &mut State) {
    s.tab = Tab::Settings;
}
pub(crate) fn scene_overlay(s: &mut State) {
    s.preview_overlay_scene = true;
}
pub(crate) fn scene_overlay_omarchy(s: &mut State) {
    s.package = ThemePackage::SystemOmarchy;
    s.preview_overlay_scene = true;
}
