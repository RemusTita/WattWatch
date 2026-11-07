-- Alert rule settings and alert history (F23). Times are Unix seconds.

CREATE TABLE alert_rules (
    rule       TEXT    PRIMARY KEY,   -- high_power, high_temperature, high_humidity
    enabled    INTEGER NOT NULL,
    threshold  REAL    NOT NULL,
    duration_s INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE TABLE alerts (
    id              INTEGER PRIMARY KEY,  -- assigned by the alert engine
    rule            TEXT    NOT NULL,
    raised_at       INTEGER NOT NULL,
    cleared_at      INTEGER,
    value           REAL    NOT NULL,     -- value when raised
    peak_value      REAL    NOT NULL,
    threshold       REAL    NOT NULL,
    clear_level     REAL    NOT NULL,
    acknowledged_at INTEGER,
    acknowledged_by INTEGER REFERENCES users (id) ON DELETE SET NULL
);

CREATE INDEX alerts_raised_at ON alerts (raised_at);
