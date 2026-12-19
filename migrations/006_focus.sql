CREATE UNIQUE INDEX thread_owner ON threads(project_id,id);
CREATE TABLE workspace_focus (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    project_id BLOB NOT NULL REFERENCES projects(id),
    thread_id BLOB,
    FOREIGN KEY (project_id, thread_id) REFERENCES threads(project_id, id)
) STRICT;
PRAGMA user_version = 6;