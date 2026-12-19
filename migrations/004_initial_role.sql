-- Each run starts with one role. Reviewers still require an allowed transfer.
ALTER TABLE events RENAME TO previous_events;
ALTER TABLE attempts RENAME TO previous_attempts;

CREATE TABLE attempts (
    id INTEGER PRIMARY KEY,
    run_id INTEGER NOT NULL REFERENCES runs(id),
    role TEXT NOT NULL CHECK (role IN ('writer', 'reviewer', 'coordinator', 'consultant')),
    reserved_turns INTEGER NOT NULL CHECK (reserved_turns = 1),
    measured_usage INTEGER CHECK (measured_usage >= 0),
    UNIQUE (run_id, role),
    UNIQUE (run_id, id)
) STRICT;

CREATE UNIQUE INDEX one_initial_turn ON attempts(run_id) WHERE role <> 'reviewer';

CREATE TABLE events (
    run_id INTEGER NOT NULL REFERENCES runs(id),
    sequence INTEGER NOT NULL CHECK (sequence > 0),
    attempt_id INTEGER,
    kind TEXT NOT NULL,
    patch_revision BLOB CHECK (length(patch_revision) = 8),
    created_at INTEGER NOT NULL DEFAULT (unixepoch()),
    PRIMARY KEY (run_id, sequence),
    FOREIGN KEY (run_id, attempt_id) REFERENCES attempts(run_id, id),
    CHECK (
        (sequence = 1 AND attempt_id IS NOT NULL AND kind = 'dispatch_intent' AND patch_revision IS NULL)
        OR (sequence > 1 AND attempt_id IS NOT NULL AND kind = 'review_reserved' AND patch_revision IS NOT NULL)
        OR (sequence > 1 AND attempt_id IS NULL AND (
            (kind IN ('cancel', 'reply_received') AND patch_revision IS NULL)
            OR (kind IN ('proposed','transfer_allowed','changes_requested','no_findings')
                AND patch_revision IS NOT NULL)
        ))
    )
) STRICT;

INSERT INTO attempts(id, run_id, role, reserved_turns, measured_usage)
    SELECT id, run_id, role, reserved_turns, measured_usage FROM previous_attempts;
INSERT INTO events(run_id, sequence, attempt_id, kind, patch_revision, created_at)
    SELECT run_id, sequence, attempt_id, kind, patch_revision, created_at FROM previous_events;
DROP TABLE previous_events;
DROP TABLE previous_attempts;
PRAGMA user_version = 4;