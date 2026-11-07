// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! Cached Octopus rate periods, so costs keep working when the API is down.

use chrono::DateTime;

use super::Db;
use crate::external::octopus::RatePeriod;

#[derive(Clone, Copy)]
pub enum Kind {
    Unit,
    Standing,
}

impl Kind {
    fn as_str(self) -> &'static str {
        match self {
            Kind::Unit => "unit",
            Kind::Standing => "standing",
        }
    }
}

/// Replaces the cached periods of one tariff and kind.
pub async fn replace(
    db: &Db,
    tariff_code: &str,
    kind: Kind,
    periods: &[RatePeriod],
) -> Result<(), sqlx::Error> {
    let mut tx = db.begin().await?;
    sqlx::query("DELETE FROM tariff_cache WHERE tariff_code = ? AND kind = ?")
        .bind(tariff_code)
        .bind(kind.as_str())
        .execute(&mut *tx)
        .await?;
    for p in periods {
        sqlx::query(
            "INSERT OR REPLACE INTO tariff_cache (tariff_code, kind, valid_from, valid_to, pence) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(tariff_code)
        .bind(kind.as_str())
        .bind(p.valid_from.timestamp())
        .bind(p.valid_to.map(|t| t.timestamp()))
        .bind(p.pence)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await
}

pub async fn load(db: &Db, tariff_code: &str, kind: Kind) -> Result<Vec<RatePeriod>, sqlx::Error> {
    let rows: Vec<(i64, Option<i64>, f64)> = sqlx::query_as(
        "SELECT valid_from, valid_to, pence FROM tariff_cache WHERE tariff_code = ? AND kind = ? ORDER BY valid_from",
    )
    .bind(tariff_code)
    .bind(kind.as_str())
    .fetch_all(db)
    .await?;
    Ok(rows
        .into_iter()
        .filter_map(|(from, to, pence)| {
            Some(RatePeriod {
                valid_from: DateTime::from_timestamp(from, 0)?,
                valid_to: to.and_then(|t| DateTime::from_timestamp(t, 0)),
                pence,
            })
        })
        .collect())
}
