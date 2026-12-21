-- The app's own data. The services that own a table are named with it.

-- Settings (services/app): one row per setting, its value as JSON.
CREATE TABLE setting (
    name  TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

-- The repositories in the switcher (services/repositories).
CREATE TABLE repository (
    position INTEGER PRIMARY KEY,
    path     TEXT NOT NULL UNIQUE,
    name     TEXT NOT NULL
);

-- Account profiles (services/accounts).
CREATE TABLE profile (
    position INTEGER PRIMARY KEY,
    id       TEXT NOT NULL UNIQUE,
    label    TEXT NOT NULL,
    name     TEXT NOT NULL,
    email    TEXT NOT NULL,
    login    TEXT NOT NULL,
    host     TEXT NOT NULL
);

-- Timed pushes and commits (services/queue). Times are unix seconds; `action` is JSON.
CREATE TABLE queue_item (
    position INTEGER PRIMARY KEY,
    id       TEXT NOT NULL UNIQUE,
    repo     TEXT NOT NULL,
    label    TEXT NOT NULL,
    action   TEXT NOT NULL,
    due      INTEGER NOT NULL,
    created  INTEGER NOT NULL,
    state    TEXT NOT NULL,
    message  TEXT,
    started  INTEGER,
    finished INTEGER,
    series   TEXT,
    step     INTEGER,
    steps    INTEGER
);

-- The JSON files from before the store that were read into it, so each is read once.
CREATE TABLE imported (
    file TEXT PRIMARY KEY,
    at   INTEGER NOT NULL
);
