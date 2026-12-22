//! AlAdhan timetable client, plus the place lookups used in Settings.
//!
//! Times are requested with `iso8601=true`, so every prayer arrives as an
//! absolute instant carrying the *location's* UTC offset. That keeps the app
//! correct when the machine clock is in a different timezone than the city.

use std::collections::HashMap;
use std::sync::OnceLock;

use chrono::{DateTime, Duration, FixedOffset, NaiveDate, Utc};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::settings::Location;

const TIMINGS_URL: &str = "https://api.aladhan.com/v1/timings";
const GEOCODE_URL: &str = "https://geocoding-api.open-meteo.com/v1/search";
const IP_LOOKUP_URL: &str = "https://ipwho.is/";

/// Refetch at least this often, even within the same day.
const MAX_AGE_HOURS: i64 = 12;

pub const PRAYERS: [&str; 5] = ["Fajr", "Dhuhr", "Asr", "Maghrib", "Isha"];

#[derive(Clone, Debug)]
pub struct Prayer {
    pub name: &'static str,
    pub at: DateTime<FixedOffset>,
}

/// Today at the location, plus a schedule spanning yesterday to tomorrow so
/// "previous" and "next" prayer stay correct across midnight.
#[derive(Clone, Debug)]
pub struct Timetable {
    pub date: NaiveDate,
    pub date_label: String,
    pub hijri: String,
    pub sunrise: DateTime<FixedOffset>,
    pub schedule: Vec<Prayer>,
    pub fetched_at: DateTime<Utc>,
    /// The last refresh failed; these times come from an earlier fetch.
    pub stale: bool,
}

impl Timetable {
    pub fn next_after(&self, now: DateTime<Utc>) -> Option<&Prayer> {
        self.schedule.iter().find(|p| p.at > now)
    }

    /// False once the day has rolled over at the location or the data is old.
    pub fn is_current(&self, now: DateTime<Utc>) -> bool {
        let local_date = now.with_timezone(self.sunrise.offset()).date_naive();
        local_date == self.date && now - self.fetched_at < Duration::hours(MAX_AGE_HOURS)
    }
}

/// "17:15" or "5:15 PM".
pub fn format_time(at: &DateTime<FixedOffset>, use_24_hour: bool) -> String {
    at.format(if use_24_hour { "%H:%M" } else { "%-I:%M %p" }).to_string()
}

#[derive(Serialize)]
pub struct Method {
    id: u32,
    name: &'static str,
}

/// Calculation methods offered in Settings; ids match AlAdhan's `method`.
pub const METHODS: &[Method] = &[
    Method { id: 3, name: "Muslim World League" },
    Method { id: 1, name: "University of Islamic Sciences, Karachi" },
    Method { id: 2, name: "Islamic Society of North America (ISNA)" },
    Method { id: 4, name: "Umm Al-Qura University, Makkah" },
    Method { id: 5, name: "Egyptian General Authority of Survey" },
    Method { id: 7, name: "Institute of Geophysics, University of Tehran" },
    Method { id: 0, name: "Shia Ithna-Ashari, Leva Institute, Qum" },
    Method { id: 8, name: "Gulf Region" },
    Method { id: 9, name: "Kuwait" },
    Method { id: 10, name: "Qatar" },
    Method { id: 11, name: "Majlis Ugama Islam Singapura, Singapore" },
    Method { id: 12, name: "Union Organization Islamic de France" },
    Method { id: 13, name: "Diyanet Isleri Baskanligi, Turkey" },
    Method { id: 15, name: "Moonsighting Committee Worldwide" },
    Method { id: 17, name: "Jabatan Kemajuan Islam Malaysia (JAKIM)" },
    Method { id: 20, name: "Kementerian Agama Republik Indonesia" },
];

// ---------------------------------------------------------------------------
// HTTP
// ---------------------------------------------------------------------------

fn http() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        reqwest::Client::builder()
            .user_agent(concat!("SalahOnTime/", env!("CARGO_PKG_VERSION")))
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .expect("HTTP client")
    })
}

async fn get_json<T: DeserializeOwned>(req: reqwest::RequestBuilder, service: &str) -> Result<T, String> {
    let res = req.send().await.map_err(|e| format!("network error: {e}"))?;
    if !res.status().is_success() {
        return Err(format!("{service} returned HTTP {}", res.status()));
    }
    res.json()
        .await
        .map_err(|e| format!("unexpected response from {service}: {e}"))
}

// ---------------------------------------------------------------------------
// Timetable
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct TimingsEnvelope {
    data: TimingsData,
}

#[derive(Deserialize)]
struct TimingsData {
    timings: HashMap<String, String>,
    date: ApiDate,
}

#[derive(Deserialize)]
struct ApiDate {
    readable: String,
    gregorian: ApiGregorian,
    hijri: ApiHijri,
}

#[derive(Deserialize)]
struct ApiGregorian {
    weekday: ApiNamed,
}

#[derive(Deserialize)]
struct ApiHijri {
    day: String,
    month: ApiNamed,
    year: String,
}

#[derive(Deserialize)]
struct ApiNamed {
    en: String,
}

struct Day {
    date: NaiveDate,
    label: String,
    hijri: String,
    sunrise: DateTime<FixedOffset>,
    prayers: Vec<Prayer>,
}

async fn fetch_day(loc: &Location, method: u32, school: u8, date: NaiveDate) -> Result<Day, String> {
    let req = http()
        .get(format!("{TIMINGS_URL}/{}", date.format("%d-%m-%Y")))
        .query(&[
            ("latitude", loc.latitude.to_string()),
            ("longitude", loc.longitude.to_string()),
            ("method", method.to_string()),
            ("school", school.to_string()),
            ("iso8601", "true".to_string()),
        ]);
    let data = get_json::<TimingsEnvelope>(req, "AlAdhan").await?.data;

    let time = |name: &str| -> Result<DateTime<FixedOffset>, String> {
        let raw = data
            .timings
            .get(name)
            .ok_or_else(|| format!("AlAdhan response is missing {name}"))?;
        DateTime::parse_from_rfc3339(raw).map_err(|e| format!("cannot read {name} time \"{raw}\": {e}"))
    };

    let prayers = PRAYERS
        .iter()
        .map(|&name| -> Result<Prayer, String> { Ok(Prayer { name, at: time(name)? }) })
        .collect::<Result<Vec<_>, String>>()?;
    let sunrise = time("Sunrise")?;

    Ok(Day {
        date,
        label: format!("{}, {}", data.date.gregorian.weekday.en, data.date.readable),
        hijri: format!(
            "{} {} {} AH",
            data.date.hijri.day.trim_start_matches('0'),
            data.date.hijri.month.en,
            data.date.hijri.year
        ),
        sunrise,
        prayers,
    })
}

/// Fetches yesterday, today and tomorrow *at the location*.
pub async fn fetch_timetable(loc: &Location, method: u32, school: u8) -> Result<Timetable, String> {
    let now = Utc::now();

    // The location may be a day ahead of or behind UTC. Fetch UTC's date first
    // to learn its offset, then work out which day it is there.
    let probe = fetch_day(loc, method, school, now.date_naive()).await?;
    let today = now.with_timezone(probe.sunrise.offset()).date_naive();
    let mut probe = Some(probe);

    let mut days = Vec::with_capacity(3);
    for date in [today.pred_opt(), Some(today), today.succ_opt()].into_iter().flatten() {
        let day = match probe.take() {
            Some(p) if p.date == date => p,
            other => {
                probe = other;
                fetch_day(loc, method, school, date).await?
            }
        };
        days.push(day);
    }

    let schedule = days.iter().flat_map(|d| d.prayers.iter().cloned()).collect();
    let current = days
        .into_iter()
        .find(|d| d.date == today)
        .ok_or("AlAdhan did not return today's times")?;

    Ok(Timetable {
        date: current.date,
        date_label: current.label,
        hijri: current.hijri,
        sunrise: current.sunrise,
        schedule,
        fetched_at: now,
        stale: false,
    })
}

// ---------------------------------------------------------------------------
// Places
// ---------------------------------------------------------------------------

fn join_region(parts: &[&str]) -> String {
    parts
        .iter()
        .filter(|s| !s.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(", ")
}

#[derive(Deserialize)]
struct GeoEnvelope {
    #[serde(default)]
    results: Vec<GeoResult>,
}

#[derive(Deserialize)]
struct GeoResult {
    name: String,
    latitude: f64,
    longitude: f64,
    #[serde(default)]
    country: String,
    #[serde(default)]
    admin1: String,
}

/// City search via Open-Meteo's keyless geocoding API.
pub async fn search_places(query: &str) -> Result<Vec<Location>, String> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let req = http()
        .get(GEOCODE_URL)
        .query(&[("name", query), ("count", "8"), ("language", "en"), ("format", "json")]);
    let body: GeoEnvelope = get_json(req, "the geocoder").await?;

    Ok(body
        .results
        .into_iter()
        .map(|r| Location {
            region: join_region(&[r.admin1.as_str(), r.country.as_str()]),
            name: r.name,
            latitude: r.latitude,
            longitude: r.longitude,
        })
        .collect())
}

#[derive(Deserialize)]
struct IpEnvelope {
    success: bool,
    #[serde(default)]
    message: Option<String>,
    #[serde(default)]
    city: String,
    #[serde(default)]
    region: String,
    #[serde(default)]
    country: String,
    #[serde(default)]
    latitude: f64,
    #[serde(default)]
    longitude: f64,
}

/// City-level location from the public IP address.
pub async fn detect_location() -> Result<Location, String> {
    let body: IpEnvelope = get_json(http().get(IP_LOOKUP_URL), "the IP lookup").await?;
    if !body.success {
        return Err(body
            .message
            .unwrap_or_else(|| "could not detect a location from your network".to_string()));
    }
    Ok(Location {
        name: if body.city.is_empty() { body.country.clone() } else { body.city },
        region: join_region(&[body.region.as_str(), body.country.as_str()]),
        latitude: body.latitude,
        longitude: body.longitude,
    })
}
