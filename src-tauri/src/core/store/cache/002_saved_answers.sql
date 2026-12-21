-- What git last said about each repository (backend rework, step 6), so that it opens before git
-- has answered (core/saved.rs). `at` is when the row was last written, in unix seconds; rows of
-- repositories not opened for three months go.

-- One row per read: `domain` names it (branches, graph, status, operation, stashes), `answer` is
-- its JSON, `version` goes up when the answer changes, and `basis` is what the refs looked like
-- (core/refs.rs; NULL when that does not tell whether the answer still holds).
CREATE TABLE saved_answer (
    repo    TEXT NOT NULL,
    domain  TEXT NOT NULL,
    version INTEGER NOT NULL,
    basis   INTEGER,
    answer  TEXT NOT NULL,
    at      INTEGER NOT NULL,
    PRIMARY KEY (repo, domain)
);

-- The newest commits of the history graph's walk, as JSON, and the ref tips it started from
-- (services/history/graph.rs).
CREATE TABLE graph_walk (
    repo TEXT PRIMARY KEY,
    tips INTEGER NOT NULL,
    walk TEXT NOT NULL,
    at   INTEGER NOT NULL
);
