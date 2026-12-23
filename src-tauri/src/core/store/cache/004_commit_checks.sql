-- How a command went on a commit (services/runs/checks.rs). `repo` is the repository's shared git
-- dir. `locks` stands for the lock files of the commit and `tools` lists the versions of the tools
-- it was run with, `name=version` per line: with other ones the result counts as untested.
CREATE TABLE commit_check (
    repo        TEXT NOT NULL,
    commit_hash TEXT NOT NULL,
    command     TEXT NOT NULL,
    passed      INTEGER NOT NULL,
    code        INTEGER,
    seconds     REAL NOT NULL,
    output      TEXT NOT NULL,
    locks       TEXT NOT NULL,
    tools       TEXT NOT NULL,
    at          INTEGER NOT NULL,
    PRIMARY KEY (repo, commit_hash, command)
);
