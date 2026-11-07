-- Registration codes (section 4.5). The setup code is the row with
-- created_by IS NULL. Only the SHA-256 hash of a code is stored.

CREATE TABLE invites (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    code_hash  TEXT    NOT NULL UNIQUE,
    code_hint  TEXT    NOT NULL,                 -- first group only, e.g. "WW-3MPA", for the list view
    role       TEXT    NOT NULL CHECK (role IN ('admin', 'viewer')),
    created_by INTEGER REFERENCES users (id) ON DELETE SET NULL,
    is_setup   INTEGER NOT NULL DEFAULT 0,
    created_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL,
    used_at    INTEGER,
    used_by    INTEGER REFERENCES users (id) ON DELETE SET NULL
);
