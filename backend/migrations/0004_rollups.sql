-- Hourly and daily rollups (F14). Hours are UTC hour starts; days are
-- Europe/London calendar dates, so a day has 23, 24 or 25 hours.

CREATE TABLE rollup_hourly (
    ts                INTEGER PRIMARY KEY,   -- hour start, Unix seconds
    samples           INTEGER NOT NULL,
    energy_wh         REAL    NOT NULL,
    avg_active_w      REAL    NOT NULL,
    max_active_w      REAL    NOT NULL,
    max_active_ts     INTEGER NOT NULL,
    min_active_w      REAL    NOT NULL,
    avg_voltage_v     REAL    NOT NULL,
    min_voltage_v     REAL    NOT NULL,
    max_voltage_v     REAL    NOT NULL,
    avg_current_a     REAL    NOT NULL,
    max_current_a     REAL    NOT NULL,
    avg_temperature_c REAL    NOT NULL,
    min_temperature_c REAL    NOT NULL,
    max_temperature_c REAL    NOT NULL,
    avg_humidity_pct  REAL    NOT NULL,
    min_humidity_pct  REAL    NOT NULL,
    max_humidity_pct  REAL    NOT NULL
);

CREATE TABLE rollup_daily (
    date              TEXT    PRIMARY KEY,   -- 'YYYY-MM-DD' in Europe/London
    start_ts          INTEGER NOT NULL,      -- local midnight as Unix seconds
    end_ts            INTEGER NOT NULL,      -- next local midnight
    hours             INTEGER NOT NULL,      -- hours with data
    energy_wh         REAL    NOT NULL,
    max_active_w      REAL    NOT NULL,
    max_active_ts     INTEGER NOT NULL,
    base_load_w       REAL    NOT NULL,      -- lowest hourly average power
    avg_temperature_c REAL    NOT NULL,
    min_temperature_c REAL    NOT NULL,
    max_temperature_c REAL    NOT NULL,
    avg_humidity_pct  REAL    NOT NULL,
    min_humidity_pct  REAL    NOT NULL,
    max_humidity_pct  REAL    NOT NULL
);
