-- User-owned preferences. Do not alter the immutable observations or lessons.
CREATE TABLE learning_settings (
    id INTEGER PRIMARY KEY CHECK(id = 1),
    mode TEXT NOT NULL CHECK(mode IN ('off','observe','suggest','verified'))
);
CREATE TABLE learning_verifiers (
    root TEXT PRIMARY KEY,
    checks TEXT NOT NULL CHECK(json_valid(checks)),
    approval TEXT NOT NULL
);
CREATE TABLE learning_reviews (
    pattern TEXT PRIMARY KEY,
    dismissed_evidence TEXT CHECK(dismissed_evidence IS NULL OR json_valid(dismissed_evidence)),
    snoozed_until INTEGER,
    suppressed INTEGER NOT NULL CHECK(suppressed IN (0,1))
);
