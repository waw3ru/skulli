use chrono::{DateTime, FixedOffset, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::sync::RwLock;

/// East Africa Time (Africa/Nairobi, UTC+03:00 — Kenya has no DST).
pub fn eat_now() -> DateTime<FixedOffset> {
    let eat = FixedOffset::east_opt(3 * 3600).expect("valid UTC+03:00 offset");
    Utc::now().with_timezone(&eat)
}

/// Injectable clock trait so tests and Demo Mode can fix "today".
pub trait Clock: Send + Sync {
    fn today(&self) -> NaiveDate;
}

/// Real local system clock.
#[derive(Debug, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn today(&self) -> NaiveDate {
        eat_now().date_naive()
    }
}

/// Fixed clock for deterministic tests.
#[derive(Debug, Clone, Copy)]
pub struct FixedClock(pub NaiveDate);

impl Clock for FixedClock {
    fn today(&self) -> NaiveDate {
        self.0
    }
}

/// Application clock supporting an optional runtime override (e.g. Demo Mode).
pub struct AppClock {
    override_date: RwLock<Option<NaiveDate>>,
}

impl AppClock {
    pub fn new(override_date: Option<NaiveDate>) -> Self {
        Self {
            override_date: RwLock::new(override_date),
        }
    }

    pub fn set_override(&self, date: Option<NaiveDate>) {
        if let Ok(mut guard) = self.override_date.write() {
            *guard = date;
        }
    }

    pub fn get_override(&self) -> Option<NaiveDate> {
        self.override_date.read().ok().and_then(|g| *g)
    }

    pub fn is_overridden(&self) -> bool {
        self.get_override().is_some()
    }
}

impl Default for AppClock {
    fn default() -> Self {
        Self::new(None)
    }
}

impl Clock for AppClock {
    fn today(&self) -> NaiveDate {
        self.get_override().unwrap_or_else(|| eat_now().date_naive())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClockInfo {
    pub today: String,
    pub is_overridden: bool,
    pub override_date: Option<String>,
}

impl ClockInfo {
    pub fn from_clock(clock: &AppClock) -> Self {
        let ov = clock.get_override();
        Self {
            today: clock.today().format("%Y-%m-%d").to_string(),
            is_overridden: ov.is_some(),
            override_date: ov.map(|d| d.format("%Y-%m-%d").to_string()),
        }
    }
}

pub fn parse_iso_date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok()
}

pub fn format_iso_date(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}
