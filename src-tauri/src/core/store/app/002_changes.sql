-- Change IDs (services/history/versions). `repo` is the repository's shared git dir, so its
-- worktrees share the rows. A commit that was never rewritten has none.

-- Every hash a change has had. `number` counts them, from 1; `came_from` is the hash it was
-- rewritten from (NULL for the first), `how` what did that, `at` when, in unix seconds.
CREATE TABLE change_version (
    repo      TEXT NOT NULL,
    hash      TEXT NOT NULL,
    change_id TEXT NOT NULL,
    number    INTEGER NOT NULL,
    came_from TEXT,
    how       TEXT NOT NULL,
    at        INTEGER NOT NULL,
    PRIMARY KEY (repo, hash)
);
CREATE INDEX change_versions ON change_version (repo, change_id, number);

-- How changes came from each other: `into_change` is a part (`split`) or a copy (`copied`) of
-- `from_change`, or what it went into (`squashed`).
CREATE TABLE change_link (
    repo        TEXT NOT NULL,
    from_change TEXT NOT NULL,
    into_change TEXT NOT NULL,
    kind        TEXT NOT NULL,
    at          INTEGER NOT NULL,
    PRIMARY KEY (repo, from_change, into_change, kind)
);
CREATE INDEX change_links_into ON change_link (repo, into_change);
