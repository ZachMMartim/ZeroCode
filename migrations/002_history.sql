-- Keep the original writer intent. Workflow decisions belong to the run.
ALTER TABLE events RENAME TO original_events;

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
        OR (sequence > 1 AND attempt_id IS NULL AND (
            (kind = 'cancel' AND patch_revision IS NULL)
            OR (kind IN ('proposed','transfer_allowed','changes_requested','no_findings')
                AND patch_revision IS NOT NULL)
        ))
    )
) STRICT;

INSERT INTO events(run_id, sequence, attempt_id, kind, created_at)
    SELECT run_id, sequence, attempt_id, kind, created_at FROM original_events;
DROP TABLE original_events;
PRAGMA user_version = 2;