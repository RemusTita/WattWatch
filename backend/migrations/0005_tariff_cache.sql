-- Key-value settings and metadata, and the Octopus rate cache (F17).

CREATE TABLE kv (
    key        TEXT    PRIMARY KEY,
    value      TEXT    NOT NULL,      -- JSON
    updated_at INTEGER NOT NULL
);

CREATE TABLE tariff_cache (
    tariff_code TEXT    NOT NULL,
    kind        TEXT    NOT NULL CHECK (kind IN ('unit', 'standing')),
    valid_from  INTEGER NOT NULL,
    valid_to    INTEGER,              -- NULL means still active
    pence       REAL    NOT NULL,     -- unit rate per kWh or standing charge per day, inc VAT
    PRIMARY KEY (tariff_code, kind, valid_from)
);
