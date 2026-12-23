use chrono::{DateTime, TimeZone, Utc};
use rune::{AppHandle, OverlayHandle};
use samt_core::{AppSettings, KnownLocations};
use samt_ipc::{ActiveAlertSnapshot, StatusSnapshot, build_status_snapshot};

use crate::autostart::AutostartState;
use crate::i18n;
use crate::overlay::OverlayState;
use crate::rtl::Direction;
use crate::scheduler::RuntimeController;
use crate::theme::{self, Palette, ThemePackage};
use crate::ui::adhkar_view::AdhkarUiState;
use crate::ui::calendar_view::CalendarUiState;
use crate::ui::diagnostics::PickedDate;
use crate::ui::locations::LocationForm;
use crate::updates::UpdateCheckState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tab {
    Today,
    Adhkar,
    Calendar,
    Locations,
    Settings,
    Diagnostics,
}

pub(crate) struct State {
    #[cfg(feature = "omarchy")]
    pub(crate) theme: omarchy_rune::Theme,
    pub(crate) package: ThemePackage,
    pub(crate) settings: AppSettings,
    pub(crate) tab: Tab,
    /// The setup wizard's step (1 to 4), while it is open.
    pub(crate) wizard_step: Option<u8>,
    pub(crate) now_utc: DateTime<Utc>,
    pub(crate) fixed_clock: bool,
    pub(crate) muted: bool,
    pub(crate) active_alert: Option<ActiveAlertSnapshot>,
    pub(crate) preview_overlay_scene: bool,
    pub(crate) preview_about: bool,
    pub(crate) preview_delivery: bool,
    pub(crate) adhkar: AdhkarUiState,
    pub(crate) cal: CalendarUiState,
    /// Diagnostics table date; `None` follows today.
    pub(crate) diag_date: Option<PickedDate>,
    pub(crate) update_state: UpdateCheckState,
    pub(crate) update_banner_dismissed: bool,
    pub(crate) loc_form: LocationForm,
    pub(crate) autostart: AutostartState,
    pub(crate) preview_overlay_muted: bool,
    pub(crate) preview_popup_scene: bool,
    pub(crate) sound_error: Option<&'static str>,
    // Handles
    pub(crate) controller: Option<RuntimeController>,
    pub(crate) overlay_handle: Option<OverlayHandle<OverlayState>>,
    pub(crate) app_handle: Option<AppHandle<State>>,
}

#[cfg(feature = "omarchy")]
impl omarchy_rune::Themed for State {
    fn theme(&self) -> &omarchy_rune::Theme {
        &self.theme
    }
    fn theme_mut(&mut self) -> &mut omarchy_rune::Theme {
        &mut self.theme
    }
}

impl State {
    pub(crate) fn new(
        settings: AppSettings,
        fixed_clock: bool,
        controller: Option<RuntimeController>,
        overlay_handle: Option<OverlayHandle<OverlayState>>,
        app_handle: Option<AppHandle<State>>,
    ) -> Self {
        let package = ThemePackage::from_setting(&settings.theme);
        let now_utc = if fixed_clock {
            Utc.with_ymd_and_hms(2026, 12, 19, 13, 18, 15).unwrap()
        } else {
            Utc::now()
        };
        let tz = settings
            .get_active_location()
            .map(|l| KnownLocations::resolve_timezone(&l.time_zone_id, l.country_code.as_deref()))
            .unwrap_or(chrono_tz::UTC);
        let today = now_utc.with_timezone(&tz).date_naive();
        let cal = CalendarUiState::new(today, settings.hijri_day_offset);
        Self {
            #[cfg(feature = "omarchy")]
            theme: omarchy_rune::Theme::load(),
            package,
            settings,
            tab: Tab::Today,
            wizard_step: None,
            now_utc,
            fixed_clock,
            muted: false,
            active_alert: None,
            preview_overlay_scene: false,
            preview_about: false,
            preview_delivery: false,
            adhkar: AdhkarUiState::default(),
            cal,
            diag_date: None,
            update_state: UpdateCheckState::Idle,
            update_banner_dismissed: false,
            loc_form: LocationForm::default(),
            // Only a live app asks the system; snapshots stay reproducible.
            autostart: if controller.is_some() {
                AutostartState::probe()
            } else {
                AutostartState::default()
            },
            preview_overlay_muted: false,
            preview_popup_scene: false,
            sound_error: None,
            controller,
            overlay_handle,
            app_handle,
        }
    }

    pub(crate) fn lang(&self) -> &str {
        i18n::normalize_lang(&self.settings.language)
    }

    pub(crate) fn dir(&self) -> Direction {
        i18n::direction_for(self.lang())
    }

    pub(crate) fn palette(&self) -> Palette {
        #[cfg(feature = "omarchy")]
        {
            theme::resolve_palette(self.package, &self.theme)
        }
        #[cfg(not(feature = "omarchy"))]
        {
            theme::resolve_palette(self.package)
        }
    }

    pub(crate) fn sync_palette(&self) {
        let p = self.palette();
        if let Some(handle) = &self.overlay_handle {
            let dir = self.dir();
            let lang = self.lang().to_string();
            handle.update(move |ov, _tx| {
                ov.dir = dir;
                ov.lang = lang;
                ov.palette = p;
            });
        }
    }

    pub(crate) fn mutate_settings<F>(&mut self, f: F)
    where
        F: FnOnce(&mut AppSettings),
    {
        if let Some(ctrl) = &self.controller {
            self.settings = ctrl.update_settings(f);
        } else {
            f(&mut self.settings);
        }
        self.package = ThemePackage::from_setting(&self.settings.theme);
        self.sync_palette();
    }

    /// Every change of page goes through here, also when the tray, an Adhkar
    /// reminder or the bar widget asks: an open setup wizard ends and keeps its
    /// choices, and the method list closes.
    pub(crate) fn go_to(&mut self, tab: Tab) {
        crate::ui::wizard::finish(self);
        self.loc_form.methods_open = false;
        self.tab = tab;
    }

    pub(crate) fn snapshot(&self) -> StatusSnapshot {
        build_status_snapshot(
            &self.settings,
            self.now_utc,
            self.muted,
            self.active_alert.clone(),
            self.controller.is_some(),
        )
    }
}
