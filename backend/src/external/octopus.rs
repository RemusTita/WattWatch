// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! Octopus Energy public tariff API (no authentication).
//! Documentation: <https://developer.octopus.energy/rest/guides/endpoints>
//! and the API reference at <https://developer.octopus.energy/rest/reference>.
//!
//! - `GET /products/` lists products (paginated, follow `next`).
//! - `GET /products/{code}/` gives the tariffs per region; each tariff has
//!   `links` with `rel` `standard_unit_rates` and `standing_charges`.
//! - The rate endpoints return `{count, next, previous, results: [{value_exc_vat,
//!   value_inc_vat, valid_from, valid_to, payment_method}]}` in pence; unit
//!   rates per kWh, standing charges per day; `valid_to: null` is open-ended.

use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::ExternalError;

/// A price valid over `[valid_from, valid_to)`; `None` means still active.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RatePeriod {
    pub valid_from: DateTime<Utc>,
    pub valid_to: Option<DateTime<Utc>>,
    pub pence: f64,
}

impl RatePeriod {
    pub fn contains(&self, ts: DateTime<Utc>) -> bool {
        self.valid_from <= ts && self.valid_to.is_none_or(|end| ts < end)
    }
}

/// The value valid at `ts`; when periods overlap the latest-starting one wins.
pub fn rate_at(periods: &[RatePeriod], ts: DateTime<Utc>) -> Option<f64> {
    periods
        .iter()
        .filter(|p| p.contains(ts))
        .max_by_key(|p| p.valid_from)
        .map(|p| p.pence)
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ProductSummary {
    pub code: String,
    pub display_name: String,
    pub full_name: String,
    pub is_variable: bool,
    pub is_green: bool,
}

/// One region's single-register tariff of a product.
#[derive(Debug, Clone, PartialEq)]
pub struct TariffInfo {
    pub product_code: String,
    pub product_name: String,
    pub region: String,
    pub tariff_code: String,
    pub unit_rates_url: String,
    pub standing_charges_url: String,
}

#[derive(Deserialize)]
struct Page<T> {
    next: Option<String>,
    results: Vec<T>,
}

#[derive(Deserialize)]
struct RawProduct {
    code: String,
    display_name: String,
    full_name: String,
    #[serde(default)]
    is_variable: bool,
    #[serde(default)]
    is_green: bool,
    #[serde(default)]
    direction: Option<String>,
    #[serde(default)]
    is_prepay: bool,
}

#[derive(Deserialize)]
struct Link {
    href: String,
    rel: String,
}

#[derive(Deserialize)]
struct RawTariff {
    code: String,
    links: Vec<Link>,
}

#[derive(Deserialize)]
struct ProductDetail {
    code: String,
    display_name: String,
    /// Region (`_A` ... `_P`) -> payment method (`direct_debit_monthly`,
    /// `varying`, ...) -> tariff.
    single_register_electricity_tariffs: BTreeMap<String, BTreeMap<String, RawTariff>>,
}

#[derive(Deserialize)]
struct RawRate {
    value_inc_vat: f64,
    valid_from: DateTime<Utc>,
    valid_to: Option<DateTime<Utc>>,
    payment_method: Option<String>,
}

/// Region letters used by Octopus (the GSP groups).
pub const REGIONS: &[(&str, &str)] = &[
    ("A", "Eastern England"),
    ("B", "East Midlands"),
    ("C", "London"),
    ("D", "Merseyside and North Wales"),
    ("E", "West Midlands"),
    ("F", "North East England"),
    ("G", "North West England"),
    ("H", "Southern England"),
    ("J", "South East England"),
    ("K", "South Wales"),
    ("L", "South West England"),
    ("M", "Yorkshire"),
    ("N", "South Scotland"),
    ("P", "North Scotland"),
];

pub fn region_name(letter: &str) -> Option<&'static str> {
    REGIONS.iter().find(|(l, _)| *l == letter).map(|(_, n)| *n)
}

/// At most this many pages are followed, so a broken `next` cannot loop forever.
const MAX_PAGES: usize = 100;

#[derive(Clone)]
pub struct OctopusClient {
    http: reqwest::Client,
    base: String,
}

impl OctopusClient {
    pub fn new(http: reqwest::Client, base: impl Into<String>) -> Self {
        Self {
            http,
            base: base.into().trim_end_matches('/').to_owned(),
        }
    }

    async fn get<T: DeserializeOwned>(&self, url: &str) -> Result<T, ExternalError> {
        // Only follow links on the configured API host.
        if !url.starts_with(&self.base) {
            return Err(ExternalError::Decode(format!(
                "refusing to follow link outside the API: {url}"
            )));
        }
        let res = self.http.get(url).send().await?;
        if res.status() == reqwest::StatusCode::NOT_FOUND {
            return Err(ExternalError::NotFound(format!("not found: {url}")));
        }
        if !res.status().is_success() {
            return Err(ExternalError::Status(res.status().as_u16()));
        }
        let bytes = res.bytes().await?;
        serde_json::from_slice(&bytes).map_err(|e| ExternalError::Decode(e.to_string()))
    }

    /// Follows `next` links and concatenates every page.
    async fn all_pages<T: DeserializeOwned>(&self, first: String) -> Result<Vec<T>, ExternalError> {
        let mut out = Vec::new();
        let mut url = Some(first);
        let mut pages = 0;
        while let Some(u) = url {
            pages += 1;
            if pages > MAX_PAGES {
                return Err(ExternalError::Decode("too many pages".into()));
            }
            let page: Page<T> = self.get(&u).await?;
            out.extend(page.results);
            url = page.next;
        }
        Ok(out)
    }

    /// Domestic import products, for the settings picker.
    pub async fn products(&self) -> Result<Vec<ProductSummary>, ExternalError> {
        let raw: Vec<RawProduct> = self
            .all_pages(format!(
                "{}/products/?brand=OCTOPUS_ENERGY&is_business=false",
                self.base
            ))
            .await?;
        Ok(raw
            .into_iter()
            .filter(|p| p.direction.as_deref() != Some("EXPORT") && !p.is_prepay)
            .map(|p| ProductSummary {
                code: p.code,
                display_name: p.display_name,
                full_name: p.full_name,
                is_variable: p.is_variable,
                is_green: p.is_green,
            })
            .collect())
    }

    /// Finds the single-register tariff of `product_code` in `region` (a
    /// letter such as `A`), taking the tariff code and links from the response
    /// rather than building them.
    pub async fn tariff(
        &self,
        product_code: &str,
        region: &str,
    ) -> Result<TariffInfo, ExternalError> {
        let detail: ProductDetail = self
            .get(&format!("{}/products/{product_code}/", self.base))
            .await?;
        let by_payment = detail
            .single_register_electricity_tariffs
            .get(&format!("_{region}"))
            .ok_or_else(|| {
                ExternalError::NotFound(format!(
                    "{product_code} has no single-rate tariff in region {region}"
                ))
            })?;
        // Prefer monthly direct debit (the usual domestic payment), then any.
        let tariff = by_payment
            .get("direct_debit_monthly")
            .or_else(|| by_payment.get("varying"))
            .or_else(|| by_payment.values().next())
            .ok_or_else(|| ExternalError::NotFound("no tariff for region".into()))?;
        let link = |rel: &str| {
            tariff
                .links
                .iter()
                .find(|l| l.rel == rel)
                .map(|l| l.href.clone())
                .ok_or_else(|| ExternalError::Decode(format!("tariff has no {rel} link")))
        };
        Ok(TariffInfo {
            product_code: detail.code,
            product_name: detail.display_name,
            region: region.to_owned(),
            tariff_code: tariff.code.clone(),
            unit_rates_url: link("standard_unit_rates")?,
            standing_charges_url: link("standing_charges")?,
        })
    }

    /// Rates from a rates link over `[from, to)`, as rate periods. Results
    /// for another payment method are dropped; `null` means it applies to all.
    pub async fn rates(
        &self,
        url: &str,
        from: DateTime<Utc>,
        to: DateTime<Utc>,
    ) -> Result<Vec<RatePeriod>, ExternalError> {
        let first = format!(
            "{url}?period_from={}&period_to={}&page_size=1500",
            from.format("%Y-%m-%dT%H:%MZ"),
            to.format("%Y-%m-%dT%H:%MZ"),
        );
        let raw: Vec<RawRate> = self.all_pages(first).await?;
        let mut periods: Vec<RatePeriod> = raw
            .into_iter()
            .filter(|r| {
                r.payment_method
                    .as_deref()
                    .is_none_or(|m| m == "DIRECT_DEBIT")
            })
            .map(|r| RatePeriod {
                valid_from: r.valid_from,
                valid_to: r.valid_to,
                pence: r.value_inc_vat,
            })
            .collect();
        periods.sort_by_key(|p| p.valid_from);
        Ok(periods)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn t(h: u32) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 11, 7, h, 0, 0).unwrap()
    }

    #[test]
    fn rate_lookup_handles_open_ended_and_overlapping_periods() {
        let periods = vec![
            RatePeriod {
                valid_from: t(0),
                valid_to: Some(t(12)),
                pence: 20.0,
            },
            RatePeriod {
                valid_from: t(12),
                valid_to: None,
                pence: 25.0,
            },
            RatePeriod {
                valid_from: t(18),
                valid_to: Some(t(19)),
                pence: 40.0,
            },
        ];
        assert_eq!(rate_at(&periods, t(6)), Some(20.0));
        assert_eq!(
            rate_at(&periods, t(12)),
            Some(25.0),
            "valid_to is exclusive"
        );
        assert_eq!(rate_at(&periods, t(18)), Some(40.0), "the later start wins");
        assert_eq!(
            rate_at(&periods, t(23)),
            Some(25.0),
            "null valid_to is still active"
        );
        assert_eq!(rate_at(&periods[1..], t(6)), None);
    }

    #[test]
    fn region_names() {
        assert_eq!(region_name("A"), Some("Eastern England"));
        assert_eq!(region_name("I"), None);
        assert_eq!(REGIONS.len(), 14);
    }
}
