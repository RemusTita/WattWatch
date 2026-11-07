// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! Fixture generator (`wattwatch gen-fixtures`). Builds the fake-data
//! scenarios from simple load models and a seeded random number generator, so
//! every run writes byte-identical files that can be reviewed in Git.
//!
//! The RNG is SplitMix64 (Steele, Lea and Flood, "Fast splittable
//! pseudorandom number generators", OOPSLA 2014). It is written out here
//! rather than taken from `rand` because `rand` does not promise the same
//! sequence across versions.

use std::f64::consts::PI;
use std::path::Path;

use crate::models::{EnvSample, Fixture, PowerSample, Series};

pub const TYPICAL_DAY: &str = "typical-day";
pub const ALERT_DEMO: &str = "alert-demo";

/// Deterministic SplitMix64 generator.
pub struct SplitMix64(u64);

impl SplitMix64 {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `[0, 1)`.
    pub fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Uniform in `[-1, 1)`.
    pub fn signed(&mut self) -> f64 {
        self.next_f64() * 2.0 - 1.0
    }
}

fn round_to(x: f64, decimals: i32) -> f64 {
    let f = 10f64.powi(decimals);
    (x * f).round() / f
}

/// A bump centred on `centre_h` hours with width `sigma_h` hours.
fn bump(t_h: f64, centre_h: f64, sigma_h: f64) -> f64 {
    let d = (t_h - centre_h) / sigma_h;
    (-0.5 * d * d).exp()
}

/// `true` while `t_s` is inside `[start_h, start_h + minutes)`.
fn during(t_s: f64, start_h: f64, minutes: f64) -> bool {
    let start = start_h * 3600.0;
    t_s >= start && t_s < start + minutes * 60.0
}

/// Builds a full power sample from active power, keeping V, I, P, S, Q and PF
/// consistent with each other.
fn power_sample(active_w: f64, rng: &mut SplitMix64, t_s: f64) -> PowerSample {
    let day = 2.0 * PI * t_s / 86_400.0;
    let pf = (0.86 + 0.12 * (active_w / 2000.0).min(1.0) + 0.01 * rng.signed()).clamp(0.80, 0.99);
    let apparent_va = active_w / pf;
    // Mains voltage drifts slowly over the day and sags a little under load.
    let voltage_v =
        239.4 + 1.1 * (day + 0.6).sin() - 0.18 * (apparent_va / 239.0) + 0.25 * rng.signed();
    let current_a = apparent_va / voltage_v;
    let reactive_var = (apparent_va * apparent_va - active_w * active_w)
        .max(0.0)
        .sqrt();
    let frequency_hz = (50.0 + 0.03 * (day * 7.0).sin() + 0.01 * rng.signed()).clamp(49.95, 50.05);
    PowerSample {
        voltage_v: round_to(voltage_v, 1),
        current_a: round_to(current_a, 2),
        active_w: round_to(active_w, 1),
        apparent_va: round_to(apparent_va, 1),
        reactive_var: round_to(reactive_var, 1),
        power_factor: round_to(pf, 2),
        frequency_hz: round_to(frequency_hz, 2),
    }
}

/// Household load for the typical day, in watts, at `t_s` seconds after midnight.
fn typical_load_w(t_s: f64, rng: &mut SplitMix64) -> f64 {
    let t_h = t_s / 3600.0;
    // Always-on devices, about 120 W overnight.
    let base = 118.0;
    // The fridge compressor runs 15 minutes in every 45.
    let fridge = if (t_s % 2700.0) < 900.0 { 55.0 } else { 0.0 };
    // Occupancy: breakfast, a quiet day, cooking and an evening with lights and TV.
    let activity = 520.0 * bump(t_h, 7.6, 0.55)
        + 140.0 * bump(t_h, 12.4, 1.6)
        + 480.0 * bump(t_h, 18.7, 0.9)
        + 380.0 * bump(t_h, 20.8, 1.1);
    let mut load = base + fridge + activity * (1.0 + 0.06 * rng.signed());
    // Short high-power appliances.
    if during(t_s, 7.0 + 10.0 / 60.0, 3.0) || during(t_s, 12.5, 3.0) || during(t_s, 18.1, 3.0) {
        load = 2150.0 + 50.0 * rng.next_f64(); // kettle, peaks just under 2.2 kW
    } else if during(t_s, 18.0 + 40.0 / 60.0, 2.0) {
        load += 1050.0; // microwave
    } else if during(t_s, 19.25, 25.0) {
        load += 650.0; // oven element cycling
    }
    load.clamp(110.0, 2200.0)
}

/// 24 hours, power every 10 s, environment every 60 s.
pub fn typical_day() -> Fixture {
    let mut rng = SplitMix64::new(0x5741_5454_5741_5443); // "WATTWATC"
    let power = (0..8640)
        .map(|n| {
            let t = f64::from(n) * 10.0;
            let w = typical_load_w(t, &mut rng);
            power_sample(w, &mut rng, t)
        })
        .collect();

    let env = (0..1440)
        .map(|n| {
            let t_h = f64::from(n) / 60.0;
            // Coolest at 05:00 (19.8 C), warmest at 15:00 (22.6 C).
            let phase = if (5.0..15.0).contains(&t_h) {
                (t_h - 5.0) / 10.0
            } else {
                let since_peak = (t_h - 15.0).rem_euclid(24.0);
                1.0 - since_peak / 14.0
            };
            let temp = 19.8 + 2.8 * (1.0 - (PI * phase).cos()) / 2.0 + 0.04 * rng.signed();
            let temp = temp.clamp(19.8, 22.6);
            // Humidity falls as the room warms, with a shower and cooking bump.
            let humidity = 47.0 - 4.3 * (temp - 21.2)
                + 9.0 * bump(t_h, 7.75, 0.35)
                + 4.0 * bump(t_h, 18.8, 0.6)
                + 0.3 * rng.signed();
            EnvSample {
                temperature_c: round_to(temp, 1),
                humidity_pct: round_to(humidity.clamp(41.0, 58.0), 1),
            }
        })
        .collect();

    Fixture {
        scenario: TYPICAL_DAY.into(),
        looping: true,
        readings: Series {
            interval_s: 10,
            samples: power,
        },
        environment: Series {
            interval_s: 60,
            samples: env,
        },
    }
}

/// Linear interpolation of `(time_s, value)` points, holding the end values.
fn piecewise(t: f64, points: &[(f64, f64)]) -> f64 {
    let (first, last) = (points[0], points[points.len() - 1]);
    if t <= first.0 {
        return first.1;
    }
    for w in points.windows(2) {
        let ((t0, v0), (t1, v1)) = (w[0], w[1]);
        if t <= t1 {
            return v0 + (v1 - v0) * (t - t0) / (t1 - t0);
        }
    }
    last.1
}

/// 10 minutes that raise and clear all three alerts (section 4.1).
pub fn alert_demo() -> Fixture {
    let mut rng = SplitMix64::new(0x414C_4552_5444_454D); // "ALERTDEM"
    let power = (0..60)
        .map(|n| {
            let t = f64::from(n) * 10.0;
            // Normal until 2:00, then about 3.4 kW for 40 s.
            let w = if (120.0..160.0).contains(&t) {
                3400.0 + 25.0 * rng.signed()
            } else {
                640.0 + 40.0 * rng.signed()
            };
            power_sample(w, &mut rng, t)
        })
        .collect();

    // Temperature: 21 C, ramp to 27.5 C between 3:00 and 6:00, hold, fall back.
    let temp_points = [(180.0, 21.0), (360.0, 27.5), (390.0, 27.5), (540.0, 21.0)];
    // Humidity: 45 %, ramp to 74 % between 4:00 and 7:00, hold, fall before the loop.
    let hum_points = [(240.0, 45.0), (420.0, 74.0), (450.0, 74.0), (580.0, 45.0)];
    let env = (0..60)
        .map(|n| {
            let t = f64::from(n) * 10.0;
            EnvSample {
                temperature_c: round_to(piecewise(t, &temp_points) + 0.03 * rng.signed(), 1),
                humidity_pct: round_to(piecewise(t, &hum_points) + 0.2 * rng.signed(), 1),
            }
        })
        .collect();

    Fixture {
        scenario: ALERT_DEMO.into(),
        looping: true,
        readings: Series {
            interval_s: 10,
            samples: power,
        },
        environment: Series {
            interval_s: 10,
            samples: env,
        },
    }
}

/// Serialises a fixture with one sample per line, so Git diffs stay readable.
pub fn to_json(fixture: &Fixture) -> String {
    fn lines<T: serde::Serialize>(samples: &[T]) -> String {
        samples
            .iter()
            .map(|s| {
                format!(
                    "      {}",
                    serde_json::to_string(s).expect("sample serialises")
                )
            })
            .collect::<Vec<_>>()
            .join(",\n")
    }
    format!(
        "{{\n  \"scenario\": {},\n  \"loop\": {},\n  \"readings\": {{\n    \"interval_s\": {},\n    \"samples\": [\n{}\n    ]\n  }},\n  \"environment\": {{\n    \"interval_s\": {},\n    \"samples\": [\n{}\n    ]\n  }}\n}}\n",
        serde_json::to_string(&fixture.scenario).expect("string serialises"),
        fixture.looping,
        fixture.readings.interval_s,
        lines(&fixture.readings.samples),
        fixture.environment.interval_s,
        lines(&fixture.environment.samples),
    )
}

/// All generated scenarios.
pub fn all() -> Vec<Fixture> {
    vec![typical_day(), alert_demo()]
}

/// Writes every scenario to `<dir>/<scenario>.json`.
pub fn write_all(dir: &Path) -> std::io::Result<Vec<std::path::PathBuf>> {
    std::fs::create_dir_all(dir)?;
    all()
        .into_iter()
        .map(|f| {
            let path = dir.join(format!("{}.json", f.scenario));
            std::fs::write(&path, to_json(&f))?;
            Ok(path)
        })
        .collect()
}

/// Loads a scenario file.
pub fn load(dir: &Path, scenario: &str) -> std::io::Result<Fixture> {
    let text = std::fs::read_to_string(dir.join(format!("{scenario}.json")))?;
    serde_json::from_str(&text).map_err(std::io::Error::other)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(fixture: &Fixture, t_s: u32) -> (&PowerSample, &EnvSample) {
        let p = &fixture.readings.samples[(t_s / fixture.readings.interval_s) as usize];
        let e = &fixture.environment.samples[(t_s / fixture.environment.interval_s) as usize];
        (p, e)
    }

    #[test]
    fn rng_is_reproducible() {
        let a: Vec<u64> = {
            let mut r = SplitMix64::new(42);
            (0..5).map(|_| r.next_u64()).collect()
        };
        let mut r = SplitMix64::new(42);
        let b: Vec<u64> = (0..5).map(|_| r.next_u64()).collect();
        assert_eq!(a, b);
        // First output for seed 0 from the reference implementation.
        assert_eq!(SplitMix64::new(0).next_u64(), 0xE220_A839_7B1D_CDAF);
    }

    #[test]
    fn generation_is_identical_on_every_run() {
        assert_eq!(to_json(&typical_day()), to_json(&typical_day()));
        assert_eq!(to_json(&alert_demo()), to_json(&alert_demo()));
    }

    #[test]
    fn output_parses_back() {
        for f in all() {
            let parsed: Fixture = serde_json::from_str(&to_json(&f)).unwrap();
            assert_eq!(parsed, f);
        }
    }

    #[test]
    fn typical_day_matches_the_brief() {
        let f = typical_day();
        assert_eq!(f.readings.samples.len(), 8640);
        assert_eq!(f.environment.samples.len(), 1440);
        assert_eq!(f.duration_s(), 86_400);

        let watts: Vec<f64> = f.readings.samples.iter().map(|s| s.active_w).collect();
        let max = watts.iter().cloned().fold(f64::MIN, f64::max);
        assert!((2100.0..=2200.0).contains(&max), "kettle peak {max}");
        // Overnight base load around 120 W (02:00 to 04:00).
        let night = &watts[720..1440];
        let night_min = night.iter().cloned().fold(f64::MAX, f64::min);
        assert!(
            (110.0..=130.0).contains(&night_min),
            "night base {night_min}"
        );
        // Evening is busier than the small hours.
        let evening: f64 = watts[6660..7200].iter().sum::<f64>() / 540.0;
        let small_hours: f64 = night.iter().sum::<f64>() / night.len() as f64;
        assert!(evening > 3.0 * small_hours);

        for e in &f.environment.samples {
            assert!((19.8..=22.6).contains(&e.temperature_c));
            assert!((41.0..=58.0).contains(&e.humidity_pct));
        }
        for p in &f.readings.samples {
            assert!((230.0..=245.0).contains(&p.voltage_v));
            assert!((49.95..=50.05).contains(&p.frequency_hz));
            assert!(p.apparent_va >= p.active_w);
        }
    }

    #[test]
    fn alert_demo_follows_the_script() {
        let f = alert_demo();
        assert_eq!(f.duration_s(), 600);
        // Normal until 2:00, high for exactly 40 s, then normal.
        assert!(at(&f, 110).0.active_w < 1000.0);
        for t in [120, 130, 140, 150] {
            assert!(at(&f, t).0.active_w > 3300.0, "power at {t}");
        }
        assert!(at(&f, 160).0.active_w < 1000.0);
        // Temperature passes 27 C by 6:00 and is back near 21 C at the end.
        assert!(at(&f, 180).1.temperature_c < 21.5);
        assert!(at(&f, 370).1.temperature_c > 27.0);
        assert!(at(&f, 590).1.temperature_c < 21.5);
        // Humidity passes 73 % by 7:00 and falls before the loop restarts.
        assert!(at(&f, 230).1.humidity_pct < 46.0);
        assert!(at(&f, 430).1.humidity_pct > 73.0);
        assert!(at(&f, 590).1.humidity_pct < 46.0);
    }

    #[test]
    fn committed_fixtures_match_the_generator() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures");
        for f in all() {
            let path = dir.join(format!("{}.json", f.scenario));
            let on_disk = std::fs::read_to_string(&path).unwrap_or_else(|_| {
                panic!("{} missing, run `wattwatch gen-fixtures`", path.display())
            });
            assert_eq!(on_disk, to_json(&f), "{} is out of date", path.display());
        }
    }
}
