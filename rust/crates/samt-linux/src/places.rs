//! City search over the network: OpenStreetMap Nominatim through `curl`.
//! Only the typed text and a generic User-Agent leave the computer.

use std::process::Command;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use samt_core::places::{PlaceResult, RateLimiter, parse_search_response, system_time_zone_id};

const SEARCH_URL: &str =
    "https://nominatim.openstreetmap.org/search?format=jsonv2&limit=8&addressdetails=1";
/// The system table of zones by country, used to choose a found place's zone.
const ZONE_TABLE: &str = "/usr/share/zoneinfo/zone.tab";
const USER_AGENT: &str = concat!(
    "SAMT-Linux/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/MotraniDev/Samt)"
);

/// The answer could not be fetched or read: no network, a refusal or an unknown shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SearchFailed;

/// Asks the search service for `query` and returns the body of its answer.
pub(crate) trait PlaceFetcher {
    fn fetch(&self, query: &str) -> Result<String, SearchFailed>;
}

struct CurlFetcher;

impl PlaceFetcher for CurlFetcher {
    fn fetch(&self, query: &str) -> Result<String, SearchFailed> {
        let output = Command::new("curl")
            .args(curl_args(query))
            .output()
            .map_err(|_| SearchFailed)?;
        if !output.status.success() {
            return Err(SearchFailed);
        }
        String::from_utf8(output.stdout).map_err(|_| SearchFailed)
    }
}

/// No shell is involved, and the query is always the value of `--data-urlencode` behind `q=`,
/// so it can be read neither as an option nor as `@file`.
fn curl_args(query: &str) -> Vec<String> {
    [
        // Must come first: a personal `.curlrc` must not add anything to the request.
        "-q",
        "-fsS",
        "--proto",
        "=https",
        "--max-time",
        "20",
        "--max-filesize",
        "1048576",
        "-A",
        USER_AGENT,
        "-H",
        "Accept-Language: ar,en,fr,es",
        "-G",
        "--data-urlencode",
        &format!("q={query}"),
        SEARCH_URL,
    ]
    .map(String::from)
    .to_vec()
}

/// One paced search. `pause` does the waiting the rate limit asks for.
fn search_with(
    fetcher: &dyn PlaceFetcher,
    limiter: &Mutex<RateLimiter>,
    pause: impl FnOnce(Duration),
    query: &str,
    system_time_zone: &str,
    zone_table: &str,
) -> Result<Vec<PlaceResult>, SearchFailed> {
    let wait = limiter
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .reserve(Instant::now());
    pause(wait);
    let body = fetcher.fetch(query)?;
    parse_search_response(&body, system_time_zone, zone_table).map_err(|_| SearchFailed)
}

fn system_time_zone() -> String {
    let variable = std::env::var("TZ").ok();
    let link = std::fs::read_link("/etc/localtime").ok();
    system_time_zone_id(
        variable.as_deref(),
        link.as_deref().and_then(|path| path.to_str()),
    )
}

/// Searches the real service. Blocks for up to the request timeout, so call it off the UI
/// thread.
pub(crate) fn search_online(query: &str) -> Result<Vec<PlaceResult>, SearchFailed> {
    static LIMITER: OnceLock<Mutex<RateLimiter>> = OnceLock::new();
    search_with(
        &CurlFetcher,
        LIMITER.get_or_init(Mutex::default),
        thread::sleep,
        query,
        &system_time_zone(),
        // Without the table the zone is still guessed, only less well.
        &std::fs::read_to_string(ZONE_TABLE).unwrap_or_default(),
    )
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    /// Answers every query with the same body and keeps what was asked.
    struct Fixed {
        answer: Result<&'static str, SearchFailed>,
        asked: RefCell<Vec<String>>,
    }

    impl Fixed {
        fn new(answer: Result<&'static str, SearchFailed>) -> Self {
            Self {
                answer,
                asked: RefCell::default(),
            }
        }
    }

    impl PlaceFetcher for Fixed {
        fn fetch(&self, query: &str) -> Result<String, SearchFailed> {
            self.asked.borrow_mut().push(query.into());
            self.answer.map(String::from)
        }
    }

    fn run(fetcher: &Fixed, limiter: &Mutex<RateLimiter>) -> (Duration, usize, bool) {
        let mut waited = Duration::MAX;
        let found = search_with(
            fetcher,
            limiter,
            |wait| waited = wait,
            "وهران",
            "Africa/Algiers",
            "",
        );
        (waited, found.as_ref().map_or(0, Vec::len), found.is_err())
    }

    #[test]
    fn a_search_asks_once_and_the_next_one_waits() {
        let fetcher = Fixed::new(Ok(include_str!("../../../../testdata/places/normal.json")));
        let limiter = Mutex::default();

        assert_eq!(run(&fetcher, &limiter), (Duration::ZERO, 3, false));
        let (waited, found, failed) = run(&fetcher, &limiter);
        assert!(waited > Duration::from_secs(1) && waited <= Duration::from_millis(1100));
        assert_eq!((found, failed), (3, false));
        assert_eq!(*fetcher.asked.borrow(), ["وهران", "وهران"]);
    }

    #[test]
    fn no_network_and_an_unreadable_answer_are_failures() {
        for answer in [Err(SearchFailed), Ok("<html></html>")] {
            let (_, found, failed) = run(&Fixed::new(answer), &Mutex::default());
            assert_eq!((found, failed), (0, true));
        }
    }

    #[test]
    fn typed_text_stays_one_value_behind_q() {
        for typed in ["-o/tmp/x", "--config x", "@/etc/passwd", "a b&format=xml"] {
            let args = curl_args(typed);
            let at = args.iter().position(|a| a == "--data-urlencode").unwrap();
            assert_eq!(args[at + 1], format!("q={typed}"));
            assert_eq!(args.iter().filter(|a| a.contains(typed)).count(), 1);
        }
    }

    #[test]
    fn the_request_names_the_app_and_nothing_personal() {
        let args = curl_args("Oran");
        assert_eq!(args[0], "-q");
        assert_eq!(args.last().unwrap(), SEARCH_URL);
        let agent = &args[args.iter().position(|a| a == "-A").unwrap() + 1];
        assert_eq!(
            *agent,
            format!(
                "SAMT-Linux/{} (+https://github.com/MotraniDev/Samt)",
                env!("CARGO_PKG_VERSION")
            )
        );
        assert!(!agent.contains('@'));
    }
}
