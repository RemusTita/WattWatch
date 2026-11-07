// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! Energy per day (`GET /energy/daily`).

use axum::Json;
use axum::extract::{Query, State};
use chrono::{DateTime, Datelike, Days, Months, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

use crate::energy::{london_date, london_midnight_utc};
use crate::error::{AppError, AppResult};
use crate::state::AppState;
use crate::storage::rollups;

#[derive(Deserialize)]
pub struct DailyQuery {
    pub from: Option<NaiveDate>,
    pub to: Option<NaiveDate>,
}

#[derive(Debug, Serialize)]
pub struct DayEnergy {
    pub date: NaiveDate,
    pub energy_kwh: f64,
    pub peak_w: f64,
    pub peak_ts: DateTime<Utc>,
    pub base_load_w: f64,
    /// Usage plus standing charge for the day.
    pub cost_gbp: Option<f64>,
    /// Filled in once carbon data exists (F21).
    pub co2_kg: Option<f64>,
}

fn r(v: f64, d: i32) -> f64 {
    let f = 10f64.powi(d);
    (v * f).round() / f
}

/// `GET /api/v1/energy/daily?from=YYYY-MM-DD&to=YYYY-MM-DD` (London dates,
/// inclusive; the last 7 days by default).
pub async fn daily(
    State(state): State<AppState>,
    Query(q): Query<DailyQuery>,
) -> AppResult<Json<Vec<DayEnergy>>> {
    let today = london_date(Utc::now());
    let to = q.to.unwrap_or(today);
    let from = q
        .from
        .unwrap_or_else(|| to.checked_sub_days(Days::new(6)).unwrap_or(to));
    if from > to || (to - from).num_days() > 400 {
        return Err(AppError::bad_request(
            "Use a range of 1 to 400 days with from <= to",
        ));
    }
    // Today's rollup may be a few minutes behind; bring it up to date first.
    crate::cost::refresh_since(
        &state.db,
        Utc::now().timestamp() - 2 * 3600,
        Utc::now(),
        &state.tariff.active(),
    )
    .await?;
    let days = rollups::days(&state.db, from, to).await?;
    Ok(Json(
        days.into_iter()
            .filter_map(|d| {
                Some(DayEnergy {
                    date: d.date.parse().ok()?,
                    energy_kwh: r(d.energy_wh / 1000.0, 3),
                    peak_w: r(d.max_active_w, 1),
                    peak_ts: DateTime::from_timestamp(d.max_active_ts, 0)?,
                    base_load_w: r(d.base_load_w, 1),
                    cost_gbp: d
                        .usage_cost_p
                        .map(|u| r((u + d.standing_charge_p.unwrap_or(0.0)) / 100.0, 2)),
                    co2_kg: d.co2_g.map(|g| r(g / 1000.0, 2)),
                })
            })
            .collect(),
    ))
}

// ---- Summary (F18) ----

/// Energy and cost over a span of local days, where the last day may be cut
/// off at `until` (so a partial today compares fairly with a partial day).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Totals {
    pub energy_kwh: f64,
    pub usage_gbp: f64,
    pub standing_gbp: f64,
    pub total_gbp: f64,
    /// Days charged (from the first day with readings), counting a partial
    /// last day as a fraction; used for averages and the projection.
    #[serde(skip)]
    pub elapsed_days: f64,
    /// Days in the whole period, for judging data coverage.
    #[serde(skip)]
    pub period_days: f64,
    /// Hours that have readings, to judge whether a comparison is fair.
    #[serde(skip)]
    pub hours_with_data: f64,
}

impl Totals {
    /// Share of the period that has readings (0 to 1).
    pub fn coverage(&self) -> f64 {
        if self.period_days <= 0.0 {
            0.0
        } else {
            (self.hours_with_data / (self.period_days * 24.0)).min(1.0)
        }
    }
}

/// Totals for `from..=to`: whole days from the daily rollups, the last day
/// from the half-hour slots up to `until`.
pub async fn totals(
    db: &crate::storage::Db,
    tariff: &crate::tariff::ActiveTariff,
    from: NaiveDate,
    to: NaiveDate,
    until: i64,
) -> Result<Totals, sqlx::Error> {
    let mut t = Totals::default();
    if from > to {
        return Ok(t);
    }
    // Days before monitoring started have no readings and no bill to show:
    // the standing charge (and the day count used for averages) starts on the
    // first day with readings.
    let first = first_data_date(db).await?;
    let charged = |date: NaiveDate| first.is_some_and(|f| date >= f);

    // Whole days before the last one.
    if from < to {
        let last_whole = to.pred_opt().unwrap_or(to);
        for d in rollups::days(db, from, last_whole).await? {
            let date: NaiveDate = d.date.parse().unwrap_or(from);
            t.energy_kwh += d.energy_wh / 1000.0;
            t.hours_with_data += d.hours as f64;
            t.usage_gbp += d.usage_cost_p.unwrap_or_else(|| {
                d.energy_wh / 1000.0 * tariff.unit_rate_at(london_midnight_utc(date))
            }) / 100.0;
        }
        let mut date = from;
        while date < to {
            t.period_days += 1.0;
            if charged(date) {
                t.standing_gbp += crate::cost::standing_p(date, tariff) / 100.0;
                t.elapsed_days += 1.0;
            }
            date = date.checked_add_days(Days::new(1)).expect("date in range");
        }
    }
    // The last day, possibly partial.
    let (start, end) = rollups::day_bounds(to);
    let cut = until.clamp(start, end);
    let slots = crate::cost::slots(db, start, cut).await?;
    t.energy_kwh += slots.iter().map(|s| s.kwh).sum::<f64>();
    t.hours_with_data += slots.len() as f64 / 2.0;
    t.usage_gbp += crate::cost::usage_cost_p(&slots, tariff) / 100.0;
    let fraction = (cut - start) as f64 / (end - start) as f64;
    t.period_days += fraction;
    // The standing charge is due for the whole day once it has started.
    if charged(to) && cut > start {
        t.elapsed_days += fraction;
        t.standing_gbp += crate::cost::standing_p(to, tariff) / 100.0;
    }
    t.total_gbp = t.usage_gbp + t.standing_gbp;
    Ok(t)
}

/// The local date of the first stored reading, if any.
pub async fn first_data_date(db: &crate::storage::Db) -> Result<Option<NaiveDate>, sqlx::Error> {
    let first: Option<i64> = sqlx::query_scalar(
        "SELECT MIN(t) FROM (SELECT MIN(start_ts) AS t FROM rollup_daily UNION ALL SELECT MIN(ts) FROM readings)",
    )
    .fetch_one(db)
    .await?;
    Ok(first
        .and_then(|ts| DateTime::from_timestamp(ts, 0))
        .map(london_date))
}

/// Estimated CO2 in grams for `from..=to`, the last day cut at `until`.
/// Grid intensity is only kept for about a week, so the average intensity of
/// the energy that has intensity data is applied to all the period's energy
/// (kWh x average g/kWh); `None` when no day has intensity data.
pub async fn co2_g(
    db: &crate::storage::Db,
    carbon: &crate::carbon::CarbonData,
    from: NaiveDate,
    to: NaiveDate,
    until: i64,
) -> Result<Option<f64>, sqlx::Error> {
    let (mut grams, mut covered_kwh, mut total_kwh, mut any) = (0.0, 0.0, 0.0, false);
    if from < to {
        let last_whole = to.pred_opt().unwrap_or(to);
        for d in rollups::days(db, from, last_whole).await? {
            let kwh = d.energy_wh / 1000.0;
            total_kwh += kwh;
            let g = match d.co2_g {
                Some(g) => Some(g),
                None => {
                    let date: NaiveDate = d.date.parse().unwrap_or(from);
                    crate::carbon::refresh_day_co2(db, date, carbon).await?
                }
            };
            if let Some(g) = g {
                grams += g;
                covered_kwh += kwh;
                any = true;
            }
        }
    }
    let (start, end) = rollups::day_bounds(to);
    let slots = crate::cost::slots(db, start, until.clamp(start, end)).await?;
    let kwh: f64 = slots.iter().map(|s| s.kwh).sum();
    total_kwh += kwh;
    if let Some(g) = crate::carbon::co2_for_slots(&slots, carbon) {
        grams += g;
        covered_kwh += kwh;
        any = true;
    }
    Ok(match (any, covered_kwh > 0.0) {
        (false, _) => None,
        (true, true) => Some(grams / covered_kwh * total_kwh),
        (true, false) => Some(grams),
    })
}

#[derive(Deserialize)]
pub struct SummaryQuery {
    pub range: Option<String>,
}

#[derive(Serialize)]
pub struct Peak {
    pub w: f64,
    pub ts: DateTime<Utc>,
}

#[derive(Serialize)]
pub struct Previous {
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub energy_kwh: f64,
    pub total_gbp: f64,
}

#[derive(Serialize)]
pub struct Projection {
    pub month: &'static str,
    pub total_gbp: f64,
}

#[derive(Serialize)]
pub struct Average {
    pub energy_kwh: f64,
    pub total_gbp: f64,
}

#[derive(Serialize)]
pub struct SummaryBucket {
    pub start: DateTime<Utc>,
    pub energy_kwh: f64,
    pub cost_gbp: f64,
}

#[derive(Serialize)]
pub struct Summary {
    pub range: String,
    pub from: NaiveDate,
    pub to: NaiveDate,
    /// Days charged a standing charge: the period so far, from the first
    /// day with readings (today included).
    pub days: i64,
    pub energy_kwh: f64,
    pub cost: Totals,
    /// Average unit rate actually paid, pence per kWh.
    pub avg_unit_rate_p: Option<f64>,
    /// Current standing charge, pence per day.
    pub standing_charge_p: f64,
    pub peak: Option<Peak>,
    pub base_load_w: Option<f64>,
    pub co2_kg: Option<f64>,
    pub avg_intensity_g_per_kwh: Option<f64>,
    pub previous: Previous,
    /// Energy change against the previous period, in percent.
    pub change_pct: Option<f64>,
    /// Estimate for the whole current calendar month.
    pub projected_month: Projection,
    pub daily_average: Average,
    /// Hours (today), days (week, month) or months (year), for the bar chart.
    pub buckets: Vec<SummaryBucket>,
}

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

fn days_in_month(d: NaiveDate) -> u32 {
    let first = d.with_day(1).expect("day 1 exists");
    let next = first
        .checked_add_months(Months::new(1))
        .expect("date in range");
    (next - first).num_days() as u32
}

fn r2(v: f64) -> f64 {
    r(v, 2)
}

fn rounded(t: Totals) -> Totals {
    Totals {
        energy_kwh: r(t.energy_kwh, 3),
        usage_gbp: r2(t.usage_gbp),
        standing_gbp: r2(t.standing_gbp),
        total_gbp: r2(t.total_gbp),
        elapsed_days: t.elapsed_days,
        period_days: t.period_days,
        hours_with_data: t.hours_with_data,
    }
}

/// `GET /api/v1/energy/summary?range=today|week|month|year`
pub async fn summary(
    State(state): State<AppState>,
    Query(q): Query<SummaryQuery>,
) -> AppResult<Json<Summary>> {
    let now = Utc::now();
    let today = london_date(now);
    let range = q.range.unwrap_or_else(|| "today".into());
    let tariff = state.tariff.active();
    crate::cost::refresh_since(&state.db, now.timestamp() - 2 * 3600, now, &tariff).await?;

    let shift_days = |d: NaiveDate, n: u64| d.checked_sub_days(Days::new(n)).unwrap_or(d);
    let (from, prev_from, prev_to) = match range.as_str() {
        "today" => (today, shift_days(today, 1), shift_days(today, 1)),
        "week" => (
            shift_days(today, 6),
            shift_days(today, 13),
            shift_days(today, 7),
        ),
        "month" => {
            let from = today.with_day(1).expect("day 1");
            let pf = from
                .checked_sub_months(Months::new(1))
                .expect("date in range");
            let pt = today
                .checked_sub_months(Months::new(1))
                .expect("date in range");
            (from, pf, pt)
        }
        "year" => {
            let from = today.with_ordinal(1).expect("day 1");
            (
                from.checked_sub_months(Months::new(12))
                    .expect("date in range"),
                from.checked_sub_months(Months::new(12))
                    .expect("date in range"),
                today
                    .checked_sub_months(Months::new(12))
                    .expect("date in range"),
            )
        }
        _ => {
            return Err(AppError::bad_request(
                "range must be today, week, month or year",
            ));
        }
    };
    let from = if range == "year" {
        today.with_ordinal(1).expect("day 1")
    } else {
        from
    };

    let current = totals(&state.db, &tariff, from, today, now.timestamp()).await?;
    // The previous period is cut at the same time of day.
    let elapsed_today = now.timestamp() - rollups::day_bounds(today).0;
    let prev_until = rollups::day_bounds(prev_to).0 + elapsed_today;
    let previous = totals(&state.db, &tariff, prev_from, prev_to, prev_until).await?;
    // Only compare when the previous period was mostly recorded; otherwise a
    // gap in history would look like a huge change.
    let change_pct = (previous.energy_kwh > 0.0 && previous.coverage() >= 0.8).then(|| {
        r(
            (current.energy_kwh - previous.energy_kwh) / previous.energy_kwh * 100.0,
            1,
        )
    });

    let days = rollups::days(&state.db, from, today).await?;
    let peak = days
        .iter()
        .max_by(|a, b| a.max_active_w.total_cmp(&b.max_active_w))
        .and_then(|d| {
            Some(Peak {
                w: r(d.max_active_w, 1),
                ts: DateTime::from_timestamp(d.max_active_ts, 0)?,
            })
        });
    // Prefer whole days for the base load: a partial today has not had its night yet.
    let whole: Vec<_> = days.iter().filter(|d| d.hours >= 23).collect();
    let base_load_w = if whole.is_empty() {
        days.iter().collect::<Vec<_>>()
    } else {
        whole
    }
    .iter()
    .map(|d| d.base_load_w)
    .min_by(f64::total_cmp)
    .map(|w| r(w, 1));

    // Projection for the calendar month, from the month so far.
    let month_from = today.with_day(1).expect("day 1");
    let mtd = if range == "month" {
        current
    } else {
        totals(&state.db, &tariff, month_from, today, now.timestamp()).await?
    };
    let dim = f64::from(days_in_month(today));
    let standing_now = tariff.standing_charge_at(now);
    let projected = if mtd.elapsed_days > 0.0 {
        mtd.usage_gbp / mtd.elapsed_days * dim + standing_now / 100.0 * dim
    } else {
        standing_now / 100.0 * dim
    };

    let buckets = summary_buckets(&state, &tariff, &range, from, today, now).await?;
    let co2 = co2_g(
        &state.db,
        &state.carbon.data(),
        from,
        today,
        now.timestamp(),
    )
    .await?;
    let elapsed = current.elapsed_days.max(1.0 / 24.0);

    Ok(Json(Summary {
        range,
        from,
        to: today,
        days: current.elapsed_days.ceil() as i64,
        energy_kwh: r(current.energy_kwh, 3),
        avg_unit_rate_p: (current.energy_kwh > 0.0)
            .then(|| r(current.usage_gbp * 100.0 / current.energy_kwh, 2)),
        standing_charge_p: r(standing_now, 2),
        cost: rounded(current),
        peak,
        base_load_w,
        co2_kg: co2.map(|g| r(g / 1000.0, 2)),
        avg_intensity_g_per_kwh: co2
            .filter(|_| current.energy_kwh > 0.0)
            .map(|g| r(g / current.energy_kwh, 0)),
        previous: Previous {
            from: prev_from,
            to: prev_to,
            energy_kwh: r(previous.energy_kwh, 3),
            total_gbp: r2(previous.total_gbp),
        },
        change_pct,
        projected_month: Projection {
            month: MONTHS[today.month0() as usize],
            total_gbp: r2(projected),
        },
        daily_average: Average {
            energy_kwh: r(current.energy_kwh / elapsed, 2),
            total_gbp: r2(current.total_gbp / elapsed),
        },
        buckets,
    }))
}

async fn summary_buckets(
    state: &AppState,
    tariff: &crate::tariff::ActiveTariff,
    range: &str,
    from: NaiveDate,
    today: NaiveDate,
    now: DateTime<Utc>,
) -> Result<Vec<SummaryBucket>, sqlx::Error> {
    let bucket = |start: i64, kwh: f64, gbp: f64| SummaryBucket {
        start: DateTime::from_timestamp(start, 0).unwrap_or_default(),
        energy_kwh: r(kwh, 3),
        cost_gbp: r2(gbp),
    };
    if range == "today" {
        // Hourly bars from the half-hour slots (usage only: the standing
        // charge is per day, not per hour).
        let (start, _) = rollups::day_bounds(today);
        let mut hours: Vec<SummaryBucket> = Vec::new();
        for s in crate::cost::slots(&state.db, start, now.timestamp()).await? {
            let h = s.start.div_euclid(3600) * 3600;
            let pence = crate::cost::usage_cost_p(&[s], tariff);
            match hours.last_mut() {
                Some(b) if b.start.timestamp() == h => {
                    b.energy_kwh = r(b.energy_kwh + s.kwh, 3);
                    b.cost_gbp = r2(b.cost_gbp + pence / 100.0);
                }
                _ => hours.push(bucket(h, s.kwh, pence / 100.0)),
            }
        }
        return Ok(hours);
    }
    // Days (week, month) or months (year), each computed exactly like the
    // headline totals, so the bars add up to them. Periods without readings
    // still get a bar: their standing charge is still due.
    let mut out = Vec::new();
    if range == "year" {
        let mut first = from;
        while first <= today {
            let next = first
                .checked_add_months(Months::new(1))
                .expect("date in range");
            let last = next.pred_opt().expect("date in range").min(today);
            let t = totals(&state.db, tariff, first, last, now.timestamp()).await?;
            out.push(bucket(
                london_midnight_utc(first).timestamp(),
                t.energy_kwh,
                t.total_gbp,
            ));
            first = next;
        }
    } else {
        let mut day = from;
        while day <= today {
            let t = totals(&state.db, tariff, day, day, now.timestamp()).await?;
            out.push(bucket(
                london_midnight_utc(day).timestamp(),
                t.energy_kwh,
                t.total_gbp,
            ));
            day = day.checked_add_days(Days::new(1)).expect("date in range");
        }
    }
    Ok(out)
}
