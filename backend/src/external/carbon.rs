// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! UK Carbon Intensity API (no key), from the National Energy System
//! Operator. Data licensed CC BY 4.0, terms <https://terms.carbonintensity.org.uk>.
//! Documentation: <https://carbon-intensity.github.io/api-definitions/>.
//!
//! - `GET /intensity`: the current national half hour.
//! - `GET /intensity/{from}/{to}`: national half hours, at most 14 days.
//! - `GET /regional/postcode/{outward}`: the current regional half hour.
//! - `GET /regional/intensity/{from}/{to}/postcode/{outward}`: regional range.
//!
//! Times are `YYYY-MM-DDThh:mmZ`. `intensity.index` is one of `very low`,
//! `low`, `moderate`, `high`, `very high`. Regional data has no `actual`.

use chrono::{DateTime, Duration, NaiveDateTime, Utc};
use serde::de::{DeserializeOwned, Deserializer};
use serde::{Deserialize, Serialize};

use super::ExternalError;

/// One half hour of grid carbon intensity in gCO2 per kWh.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IntensityPeriod {
    pub from: DateTime<Utc>,
    pub to: DateTime<Utc>,
    pub forecast: f64,
    pub actual: Option<f64>,
    pub index: String,
}

impl IntensityPeriod {
    /// The measured value when there is one, otherwise the forecast.
    pub fn value(&self) -> f64 {
        self.actual.unwrap_or(self.forecast)
    }
}

/// Accepts the API's `2026-11-07T13:00Z` as well as full RFC 3339.
fn api_time<'de, D: Deserializer<'de>>(d: D) -> Result<DateTime<Utc>, D::Error> {
    let s = String::deserialize(d)?;
    NaiveDateTime::parse_from_str(&s, "%Y-%m-%dT%H:%MZ")
        .map(|n| n.and_utc())
        .or_else(|_| DateTime::parse_from_rfc3339(&s).map(|d| d.with_timezone(&Utc)))
        .map_err(serde::de::Error::custom)
}

#[derive(Deserialize)]
struct RawIntensity {
    forecast: f64,
    actual: Option<f64>,
    index: String,
}

#[derive(Deserialize)]
struct RawPeriod {
    #[serde(deserialize_with = "api_time")]
    from: DateTime<Utc>,
    #[serde(deserialize_with = "api_time")]
    to: DateTime<Utc>,
    intensity: RawIntensity,
}

impl From<RawPeriod> for IntensityPeriod {
    fn from(p: RawPeriod) -> Self {
        Self {
            from: p.from,
            to: p.to,
            forecast: p.intensity.forecast,
            actual: p.intensity.actual,
            index: p.intensity.index,
        }
    }
}

#[derive(Deserialize)]
struct National {
    data: Vec<RawPeriod>,
}

#[derive(Deserialize)]
struct Region {
    shortname: String,
    data: Vec<RawPeriod>,
}

#[derive(Deserialize)]
struct RegionalCurrent {
    data: Vec<Region>,
}

#[derive(Deserialize)]
struct RegionalRange {
    data: Region,
}

/// Turns user input into an outward postcode: `"mk40 1ab"` -> `"MK40"`.
/// `None` when it does not look like one.
pub fn outward_postcode(input: &str) -> Option<String> {
    let first = input.split_whitespace().next()?.to_ascii_uppercase();
    let first = if first.len() > 4 && input.split_whitespace().count() == 1 {
        // A full postcode typed without a space: the inward part is 3 characters.
        first[..first.len() - 3].to_owned()
    } else {
        first
    };
    let chars: Vec<char> = first.chars().collect();
    let letters = chars.iter().take_while(|c| c.is_ascii_alphabetic()).count();
    let ok = (2..=4).contains(&chars.len())
        && (1..=2).contains(&letters)
        && chars.get(letters).is_some_and(char::is_ascii_digit)
        && chars.iter().all(char::is_ascii_alphanumeric);
    ok.then_some(first)
}

fn api_format(t: DateTime<Utc>) -> String {
    t.format("%Y-%m-%dT%H:%MZ").to_string()
}

/// Ranges longer than this are split into several requests.
pub const MAX_RANGE_DAYS: i64 = 14;

#[derive(Clone)]
pub struct CarbonClient {
    http: reqwest::Client,
    base: String,
}

impl CarbonClient {
    pub fn new(http: reqwest::Client, base: impl Into<String>) -> Self {
        Self {
            http,
            base: base.into().trim_end_matches('/').to_owned(),
        }
    }

    async fn get<T: DeserializeOwned>(&self, path: &str) -> Result<T, ExternalError> {
        let res = self
            .http
            .get(format!("{}{path}", self.base))
            .header("Accept", "application/json")
            .send()
            .await?;
        if !res.status().is_success() {
            return Err(ExternalError::Status(res.status().as_u16()));
        }
        let bytes = res.bytes().await?;
        serde_json::from_slice(&bytes).map_err(|e| ExternalError::Decode(e.to_string()))
    }

    /// The current half hour, nationally or for an outward postcode. Also
    /// returns the region's short name for regional requests.
    pub async fn current(
        &self,
        postcode: Option<&str>,
    ) -> Result<(IntensityPeriod, Option<String>), ExternalError> {
        match postcode {
            None => {
                let n: National = self.get("/intensity").await?;
                let p = n
                    .data
                    .into_iter()
                    .next()
                    .ok_or_else(|| ExternalError::Decode("empty data".into()))?;
                Ok((p.into(), None))
            }
            Some(pc) => {
                let r: RegionalCurrent = self.get(&format!("/regional/postcode/{pc}")).await?;
                let region = r
                    .data
                    .into_iter()
                    .next()
                    .ok_or_else(|| ExternalError::Decode("empty data".into()))?;
                let p = region
                    .data
                    .into_iter()
                    .next()
                    .ok_or_else(|| ExternalError::Decode("empty data".into()))?;
                Ok((p.into(), Some(region.shortname)))
            }
        }
    }

    /// Half hours in `[from, to)`, split into 14-day requests.
    pub async fn range(
        &self,
        from: DateTime<Utc>,
        to: DateTime<Utc>,
        postcode: Option<&str>,
    ) -> Result<(Vec<IntensityPeriod>, Option<String>), ExternalError> {
        let mut out = Vec::new();
        let mut region_name = None;
        let mut start = from;
        while start < to {
            let end = (start + Duration::days(MAX_RANGE_DAYS)).min(to);
            let (f, t) = (api_format(start), api_format(end));
            let periods = match postcode {
                None => {
                    self.get::<National>(&format!("/intensity/{f}/{t}"))
                        .await?
                        .data
                }
                Some(pc) => {
                    let r: RegionalRange = self
                        .get(&format!("/regional/intensity/{f}/{t}/postcode/{pc}"))
                        .await?;
                    region_name = Some(r.data.shortname);
                    r.data.data
                }
            };
            out.extend(periods.into_iter().map(IntensityPeriod::from));
            start = end;
        }
        // Ranges overlap at the joins; keep one period per start time.
        out.sort_by_key(|p| p.from);
        out.dedup_by_key(|p| p.from);
        Ok((out, region_name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outward_postcodes() {
        assert_eq!(outward_postcode("MK40").as_deref(), Some("MK40"));
        assert_eq!(outward_postcode("mk40 1ab").as_deref(), Some("MK40"));
        assert_eq!(outward_postcode("SW1A 1AA").as_deref(), Some("SW1A"));
        assert_eq!(outward_postcode("LU13JU").as_deref(), Some("LU1"));
        assert_eq!(outward_postcode("E1").as_deref(), Some("E1"));
        assert_eq!(outward_postcode("12345"), None);
        assert_eq!(outward_postcode("../x"), None);
        assert_eq!(outward_postcode(""), None);
    }

    #[test]
    fn api_times_without_seconds_parse() {
        let p: RawPeriod = serde_json::from_str(
            r#"{"from":"2026-11-07T13:00Z","to":"2026-11-07T13:30Z","intensity":{"forecast":234,"actual":null,"index":"very high"}}"#,
        )
        .unwrap();
        let p = IntensityPeriod::from(p);
        assert_eq!(p.from.to_rfc3339(), "2026-11-07T13:00:00+00:00");
        assert_eq!(p.value(), 234.0, "forecast when there is no actual");
    }
}
