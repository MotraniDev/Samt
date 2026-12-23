//! "Start with my session" (Phase 1, task E).

/// Whether the user service starts with the session.
#[derive(Default)]
pub(crate) struct AutostartState {}

impl AutostartState {
    /// Asks the system. Only called by a live app.
    pub(crate) fn probe() -> Self {
        Self::default()
    }
}
