CREATE TABLE worktrees (
    project_id BLOB PRIMARY KEY REFERENCES projects(id),
    root TEXT NOT NULL
) STRICT;

-- Preserve only numeric IDs so a stale selection cannot refer to a new record.
CREATE TABLE retired_ids (id BLOB PRIMARY KEY CHECK(length(id)=8)) STRICT;
CREATE TRIGGER protect_projects BEFORE INSERT ON projects
WHEN EXISTS(SELECT 1 FROM retired_ids WHERE id=NEW.id)
BEGIN SELECT RAISE(ABORT, 'retired identity'); END;
CREATE TRIGGER protect_threads BEFORE INSERT ON threads
WHEN EXISTS(SELECT 1 FROM retired_ids WHERE id=NEW.id)
BEGIN SELECT RAISE(ABORT, 'retired identity'); END;
CREATE TRIGGER protect_profiles BEFORE INSERT ON profiles
WHEN EXISTS(SELECT 1 FROM retired_ids WHERE id=NEW.id)
BEGIN SELECT RAISE(ABORT, 'retired identity'); END;
PRAGMA user_version = 7;