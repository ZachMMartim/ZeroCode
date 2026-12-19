-- The host assigns unsigned 64-bit IDs. Store all eight bytes, including the high bit.
CREATE TABLE projects (
    id BLOB PRIMARY KEY CHECK (length(id) = 8),
    name TEXT NOT NULL
) STRICT;

CREATE TABLE profiles (
    id BLOB PRIMARY KEY CHECK (length(id) = 8),
    project_id BLOB NOT NULL REFERENCES projects(id),
    name TEXT NOT NULL,
    provider TEXT NOT NULL,
    model TEXT NOT NULL,
    role TEXT NOT NULL CHECK (role IN ('worker','coordinator','consultant','reviewer')),
    UNIQUE (project_id, id)
) STRICT;

CREATE TABLE threads (
    id BLOB PRIMARY KEY CHECK (length(id) = 8),
    project_id BLOB NOT NULL REFERENCES projects(id),
    title TEXT NOT NULL,
    active_profile BLOB,
    FOREIGN KEY (project_id, active_profile) REFERENCES profiles(project_id, id)
) STRICT;

PRAGMA user_version = 5;