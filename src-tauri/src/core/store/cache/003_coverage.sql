-- Which definitions each test ran, from the coverage files a command wrote (services/runs/).
-- `repo` is the repository's shared git dir, so its worktrees share the rows. `ran` holds the names
-- by file as JSON; `commit_hash` is the commit it was measured on.
CREATE TABLE coverage (
    repo        TEXT NOT NULL,
    test        TEXT NOT NULL,
    commit_hash TEXT NOT NULL,
    ran         TEXT NOT NULL,
    at          INTEGER NOT NULL,
    PRIMARY KEY (repo, test)
);
