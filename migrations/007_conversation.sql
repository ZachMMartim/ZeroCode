CREATE TABLE conversation_entries (
    project_id BLOB NOT NULL,
    thread_id BLOB NOT NULL,
    sequence INTEGER NOT NULL CHECK (sequence > 0),
    body TEXT NOT NULL CHECK (length(CAST(body AS BLOB)) BETWEEN 1 AND 4096),
    owner BLOB,
    unread INTEGER NOT NULL DEFAULT 1 CHECK (unread IN (0,1)),
    PRIMARY KEY (project_id, thread_id, sequence),
    FOREIGN KEY (project_id, thread_id) REFERENCES threads(project_id,id),
    FOREIGN KEY (project_id, owner) REFERENCES profiles(project_id,id)
) STRICT;

CREATE TABLE thread_drafts (
    project_id BLOB NOT NULL,
    thread_id BLOB NOT NULL,
    body TEXT NOT NULL CHECK (length(CAST(body AS BLOB)) BETWEEN 1 AND 4096),
    PRIMARY KEY (project_id, thread_id),
    FOREIGN KEY (project_id, thread_id) REFERENCES threads(project_id,id)
) STRICT;
