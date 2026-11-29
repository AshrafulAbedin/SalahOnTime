//! AlAdhan API client plus the timetable model the UI and scheduler share.
//!
//! Times are requested with `iso8601=true`, so every prayer arrives as an
//! absolute instant with the *location's* UTC offset attached. That keeps the
//! app correct when the machine clock sits in a different timezone than the
//! selected city.

use chrono::{DateTime, Duration, FixedOffset, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

use crate::settings::Location;

const ALADHAN: &str = "https://api.aladhan.com/v1/timings";
const GEOCODE: &str = "https://geocoding-api.open-meteo.com/v1/search";
const IP_LOOKUP: &str = "https://ipwho.is/";

/// The six rows shown in the timetable. Sunrise is displayed but never
/// notified — it marks the end of Fajr, not a prayer.
const ROWS: [(&str, bool); 6] = [
    ("Fajr", true),
    ("Sunrise", false),
    ("Dhuhr", true),
    ("Asr", true),
    ("Maghrib", true),
    ("Isha", true),
];

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Prayer {
    pub name: String,
    /// Absolute instant, RFC3339 with the location's offset.
    pub at: String,
    /// "HH:MM" in the location's local time, ready to render.
    pub clock: String,
    /// Whether this row triggers a notification.
    pub notify: bool,
}

impl Prayer {
    pub fn instant(&self) -> Option<DateTime<Utc>> {
        DateTime::parse_from_rfc3339(&self.at)
            .ok()
            .map(|dt| dt.with_timezone(&Utc))
    }
}

/// One calendar day at one location.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Day {
    /// Gregorian date at the location, ISO `YYYY-MM-DD`.
    pub date: String,
    pub weekday: String,
    pub readable: String,
    pub hijri: String,
    pub timezone: String,
    /// Seconds east of UTC at the location on this day.
    pub utc_offset: i32,
    pub prayers: Vec<Prayer>,
}

/// Everything the UI needs in one payload: today's rows plus a merged
/// schedule so "next prayer" stays correct across midnight.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Timetable {
    pub location_name: String,
    pub latitude: f64,
    pub longitude: f64,
    pub method_id: u32,
    pub method_name: String,
    pub today: Day,
    /// Every prayer still ahead of the fetch instant, sorted.
    pub upcoming: Vec<Prayer>,
    pub fetched_at: String,
    /// True when the network failed and these times came from the last
    /// successful fetch.
    pub stale: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Place {
    pub name: String,
    pub latitude: f64,
    pub longitude: f64,
    pub timezone: String,
    pub country: String,
    pub admin: String,
}

// ---------------------------------------------------------------------------
// Raw API shapes — only the fields actually consumed.
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct TimingsEnvelope {
    data: TimingsData,
}

#[derive(Deserialize)]
struct TimingsData {
    timings: std::collections::HashMap<String, String>,
    date: ApiDate,
    meta: ApiMeta,
}

#[derive(Deserialize)]
struct ApiDate {
    readable: String,
    gregorian: ApiGregorian,
    hijri: ApiHijri,
}

#[derive(Deserialize)]
struct ApiGregorian {
    date: String, // DD-MM-YYYY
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

#[derive(Deserialize)]
struct ApiMeta {
    timezone: String,
    method: ApiMethod,
}

#[derive(Deserialize)]
struct ApiMethod {
    id: u32,
    name: String,
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(concat!("SalahOnTime/", env!("CARGO_PKG_VERSION")))
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| format!("cannot create HTTP client: {e}"))
}

/// Fetches one Gregorian day at one location.
async fn fetch_day(
    http: &reqwest::Client,
    loc: &Location,
    method: u32,
    date: NaiveDate,
) -> Result<(Day, u32, String), String> {
    let url = format!("{ALADHAN}/{}", date.format("%d-%m-%Y"));
    let res = http
        .get(&url)
        .query(&[
            ("latitude", loc.latitude.to_string()),
            ("longitude", loc.longitude.to_string()),
            ("method", method.to_string()),
            ("iso8601", "true".to_string()),
        ])
        .send()
        .await
        .map_err(|e| format!("network error: {e}"))?;

    if !res.status().is_success() {
        return Err(format!("AlAdhan returned HTTP {}", res.status()));
    }

    let body: TimingsEnvelope = res
        .json()
        .await
        .map_err(|e| format!("unexpected response from AlAdhan: {e}"))?;

    let mut prayers = Vec::with_capacity(ROWS.len());
    let mut offset_secs = 0i32;

    for (name, notify) in ROWS {
        let raw = body
            .data
            .timings
            .get(name)
            .ok_or_else(|| format!("AlAdhan response is missing {name}"))?;
        let parsed = DateTime::parse_from_rfc3339(raw)
            .map_err(|e| format!("cannot read {name} time \"{raw}\": {e}"))?;
        offset_secs = parsed.offset().local_minus_utc();
        prayers.push(Prayer {
            name: name.to_string(),
            at: parsed.to_rfc3339(),
            clock: parsed.format("%H:%M").to_string(),
            notify,
        });
    }

    // AlAdhan reports the Gregorian date as DD-MM-YYYY; normalise to ISO.
    let iso_date = NaiveDate::parse_from_str(&body.data.date.gregorian.date, "%d-%m-%Y")
        .map(|d| d.to_string())
        .unwrap_or_else(|_| date.to_string());

    let day = Day {
        date: iso_date,
        weekday: body.data.date.gregorian.weekday.en,
        readable: body.data.date.readable,
        hijri: format!(
            "{} {} {} AH",
            body.data.date.hijri.day.trim_start_matches('0'),
            body.data.date.hijri.month.en,
            body.data.date.hijri.year
        ),
        timezone: body.data.meta.timezone,
        utc_offset: offset_secs,
        prayers,
    };

    Ok((day, body.data.meta.method.id, body.data.meta.method.name))
}

/// Fetches the three-day window around "now" and picks the day that is
/// actually current *at the location*.
///
/// A location can be up to 14 hours ahead of UTC or 12 behind, so its local
/// date is always one of {utc_date - 1, utc_date, utc_date + 1}. Fetching all
/// three costs three requests once per day and removes every timezone edge
/// case — including "what comes next" in the hours just after Isha.
pub async fn fetch_timetable(loc: &Location, method: u32) -> Result<Timetable, String> {
    let http = client()?;
    let now = Utc::now();
    let base = now.date_naive();

    let mut days = Vec::with_capacity(3);
    let mut method_id = method;
    let mut method_name = String::new();

    for delta in [-1i64, 0, 1] {
        let date = base + Duration::days(delta);
        let (day, id, name) = fetch_day(&http, loc, method, date).await?;
        method_id = id;
        method_name = name;
        days.push(day);
    }

    // Resolve "today at the location" using the offset the API reported.
    let offset = FixedOffset::east_opt(days[1].utc_offset)
        .or_else(|| FixedOffset::east_opt(0))
        .expect("UTC is a valid fixed offset");
    let local_today = now.with_timezone(&offset).date_naive().to_string();

    let today_idx = days.iter().position(|d| d.date == local_today).unwrap_or(1);
    let today = days[today_idx].clone();

    // Everything still ahead of us, across the whole window.
    let mut upcoming: Vec<Prayer> = days
        .iter()
        .flat_map(|d| d.prayers.iter().cloned())
        .filter(|p| p.instant().is_some_and(|i| i > now))
        .collect();
    upcoming.sort_by_key(|p| p.instant());

    Ok(Timetable {
        location_name: loc.name.clone(),
        latitude: loc.latitude,
        longitude: loc.longitude,
        method_id,
        method_name,
        today,
        upcoming,
        fetched_at: now.to_rfc3339(),
        stale: false,
    })
}

/// The next prayer after `after` that should raise a notification.
pub fn next_notifiable(table: &Timetable, after: DateTime<Utc>) -> Option<(Prayer, DateTime<Utc>)> {
    table
        .upcoming
        .iter()
        .filter(|p| p.notify)
        .find_map(|p| p.instant().filter(|i| *i > after).map(|i| (p.clone(), i)))
}

// ---------------------------------------------------------------------------
// Location lookup
// ---------------------------------------------------------------------------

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
    timezone: String,
    #[serde(default)]
    country: String,
    #[serde(default)]
    admin1: String,
}

/// City search via Open-Meteo's open geocoding API (no key, no account).
pub async fn search_places(query: &str) -> Result<Vec<Place>, String> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let http = client()?;
    let res = http
        .get(GEOCODE)
        .query(&[
            ("name", query),
            ("count", "8"),
            ("language", "en"),
            ("format", "json"),
        ])
        .send()
        .await
        .map_err(|e| format!("network error: {e}"))?;

    if !res.status().is_success() {
        return Err(format!("geocoder returned HTTP {}", res.status()));
    }

    let body: GeoEnvelope = res
        .json()
        .await
        .map_err(|e| format!("unexpected response from geocoder: {e}"))?;

    Ok(body
        .results
        .into_iter()
        .map(|r| Place {
            name: r.name,
            latitude: r.latitude,
            longitude: r.longitude,
            timezone: r.timezone,
            country: r.country,
            admin: r.admin1,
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
    #[serde(default)]
    timezone: IpTimezone,
}

#[derive(Deserialize, Default)]
struct IpTimezone {
    #[serde(default)]
    id: String,
}

/// Best-effort automatic location from the public IP. Coarse (city level) but
/// needs no permission prompt and no key — the user can always correct it.
pub async fn detect_location() -> Result<Place, String> {
    let http = client()?;
    let body: IpEnvelope = http
        .get(IP_LOOKUP)
        .send()
        .await
        .map_err(|e| format!("network error: {e}"))?
        .json()
        .await
        .map_err(|e| format!("unexpected response from IP lookup: {e}"))?;

    if !body.success {
        return Err(body
            .message
            .unwrap_or_else(|| "could not detect location from your network".to_string()));
    }

    let name = if body.city.is_empty() {
        body.country.clone()
    } else {
        body.city.clone()
    };

    Ok(Place {
        name,
        latitude: body.latitude,
        longitude: body.longitude,
        timezone: body.timezone.id,
        country: body.country,
        admin: body.region,
    })
}

/// Calculation methods offered in Settings. Ids match AlAdhan's `method`
/// parameter; the list is trimmed to the widely used ones.
pub fn calculation_methods() -> Vec<(u32, &'static str)> {
    vec![
        (3, "Muslim World League"),
        (2, "Islamic Society of North America (ISNA)"),
        (5, "Egyptian General Authority of Survey"),
        (4, "Umm Al-Qura University, Makkah"),
        (1, "University of Islamic Sciences, Karachi"),
        (7, "Institute of Geophysics, University of Tehran"),
        (0, "Shia Ithna-Ashari, Leva Institute, Qum"),
        (8, "Gulf Region"),
        (9, "Kuwait"),
        (10, "Qatar"),
        (11, "Majlis Ugama Islam Singapura, Singapore"),
        (12, "Union Organization Islamic de France"),
        (13, "Diyanet Isleri Baskanligi, Turkey"),
        (15, "Moonsighting Committee Worldwide"),
        (17, "Jabatan Kemajuan Islam Malaysia (JAKIM)"),
        (20, "Kementerian Agama Republik Indonesia"),
    ]
}
