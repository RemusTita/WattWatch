// AI-assisted (Claude Code, Claude Opus 5.5), to be reviewed and modified by the student
//! Derived environment values.

/// Dew point in °C from temperature (°C) and relative humidity (%), using the
/// Magnus formula with the Sonntag (1990) constants b = 17.62, c = 243.12 °C,
/// as given in the WMO Guide to Instruments and Methods of Observation (WMO-No. 8).
/// Accurate to about ±0.35 °C between -45 °C and 60 °C.
pub fn dew_point_c(temperature_c: f64, humidity_pct: f64) -> f64 {
    const B: f64 = 17.62;
    const C: f64 = 243.12;
    let rh = humidity_pct.clamp(0.1, 100.0) / 100.0;
    let gamma = rh.ln() + B * temperature_c / (C + temperature_c);
    C * gamma / (B - gamma)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round1(x: f64) -> f64 {
        (x * 10.0).round() / 10.0
    }

    #[test]
    fn matches_the_contract_example() {
        assert_eq!(round1(dew_point_c(21.4, 46.2)), 9.4);
    }

    #[test]
    fn saturated_air_has_dew_point_equal_to_temperature() {
        assert!((dew_point_c(20.0, 100.0) - 20.0).abs() < 1e-9);
    }

    #[test]
    fn reference_values() {
        // Worked by hand with the same formula and constants, rounded to 0.1 °C.
        assert_eq!(round1(dew_point_c(25.0, 60.0)), 16.7);
        assert_eq!(round1(dew_point_c(0.0, 50.0)), -9.2);
    }

    #[test]
    fn zero_humidity_does_not_panic() {
        assert!(dew_point_c(20.0, 0.0).is_finite());
    }
}
