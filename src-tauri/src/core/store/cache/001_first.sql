-- Copies of what the forges and remotes said. All of it can be asked again.
-- `repo` is a repository's folder (see `store::repo_key`). Times are unix seconds.

-- The last good forge state of a repository, as JSON (services/forge).
CREATE TABLE forge_status (
    repo   TEXT PRIMARY KEY,
    status TEXT NOT NULL
);

-- GitHub logins of commit authors; an empty login is an address GitHub does not know
-- (services/forge).
CREATE TABLE author_login (
    repo  TEXT NOT NULL,
    email TEXT NOT NULL,
    login TEXT NOT NULL,
    PRIMARY KEY (repo, email)
);

-- Which tags the remotes have, as JSON (services/tags).
CREATE TABLE remote_tags (
    repo TEXT PRIMARY KEY,
    tags TEXT NOT NULL
);

-- Profile pictures (services/repositories).
CREATE TABLE avatar (
    host    TEXT NOT NULL,
    login   TEXT NOT NULL,
    image   BLOB NOT NULL,
    fetched INTEGER NOT NULL,
    PRIMARY KEY (host, login)
);

-- The newest release of the tools the app uses: `tag` and `page` are empty when there is none
-- (services/app).
CREATE TABLE release (
    source TEXT PRIMARY KEY,
    tag    TEXT NOT NULL,
    page   TEXT NOT NULL,
    asked  INTEGER NOT NULL
);
