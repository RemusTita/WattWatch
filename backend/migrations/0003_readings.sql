-- Reading history in 10-second buckets (F13). Times are Unix seconds (UTC),
-- `ts` is the bucket start. Power values are averages over the bucket,
-- `energy_wh` is integrated over the real time between readings.

CREATE TABLE readings (
    ts            INTEGER PRIMARY KEY,
    samples       INTEGER NOT NULL,
    voltage_v     REAL    NOT NULL,
    current_a     REAL    NOT NULL,
    active_w      REAL    NOT NULL,
    max_active_w  REAL    NOT NULL,
    apparent_va   REAL    NOT NULL,
    power_factor  REAL    NOT NULL,
    frequency_hz  REAL    NOT NULL,
    temperature_c REAL    NOT NULL,
    humidity_pct  REAL    NOT NULL,
    energy_wh     REAL    NOT NULL
);
