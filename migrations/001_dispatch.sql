CREATE TABLE runs (
    id INTEGER PRIMARY KEY,
    revision INTEGER NOT NULL DEFAULT 0 CHECK (revision >= 0),
    created_at INTEGER NOT NULL DEFAULT (unixepoch())
) STRICT;

-- One operation per role per run. The writer can consume only one turn.
CREATE TABLE attempts (
    id INTEGER PRIMARY KEY,
    run_id INTEGER NOT NULL REFERENCES runs(id),
    role TEXT NOT NULL CHECK (role = 'writer'),
    reserved_turns INTEGER NOT NULL CHECK (reserved_turns = 1),
    measured_usage INTEGER CHECK (measured_usage >= 0),
    UNIQUE (run_id, role),
    UNIQUE (run_id, id)
) STRICT;

CREATE TABLE events (
    run_id INTEGER NOT NULL,
    sequence INTEGER NOT NULL CHECK (sequence > 0),
    attempt_id INTEGER NOT NULL,
    kind TEXT NOT NULL CHECK (kind = 'dispatch_intent'),
    created_at INTEGER NOT NULL DEFAULT (unixepoch()),
    PRIMARY KEY (run_id, sequence),
    FOREIGN KEY (run_id, attempt_id) REFERENCES attempts(run_id, id)
) STRICT;

PRAGMA application_id = 0x5A434F44; -- ZCOD
PRAGMA user_version = 1;
