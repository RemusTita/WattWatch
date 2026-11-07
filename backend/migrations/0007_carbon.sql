-- Grid carbon intensity cache (F20), half-hour periods in gCO2/kWh.
-- `region` is 'national' or an outward postcode such as 'MK40'.

CREATE TABLE carbon_intensity (
    region   TEXT    NOT NULL,
    from_ts  INTEGER NOT NULL,
    to_ts    INTEGER NOT NULL,
    forecast REAL    NOT NULL,
    actual   REAL,                -- national data only, once measured
    idx      TEXT    NOT NULL,    -- very low, low, moderate, high, very high
    PRIMARY KEY (region, from_ts)
);
