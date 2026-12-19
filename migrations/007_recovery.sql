ALTER TABLE profiles ADD COLUMN available INTEGER NOT NULL DEFAULT 0 CHECK (available IN (0,1));

CREATE TABLE interruptions (
    project_id BLOB NOT NULL,
    thread_id BLOB PRIMARY KEY,
    profile_id BLOB NOT NULL,
    provider TEXT NOT NULL,
    model TEXT NOT NULL,
    role TEXT NOT NULL,
    session_id TEXT NOT NULL,
    UNIQUE(provider, session_id),
    FOREIGN KEY(project_id,thread_id) REFERENCES threads(project_id,id),
    FOREIGN KEY(project_id,profile_id) REFERENCES profiles(project_id,id)
) STRICT;
