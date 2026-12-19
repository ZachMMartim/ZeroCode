use super::Ledger;
use crate::{
    provider::Role,
    session::{
        NewItem, Profile, ProfileId, ProjectId, SessionError, SessionStore, Sessions, ThreadId,
    },
};
use rusqlite::{Connection, Row, ffi, params};

impl From<rusqlite::Error> for SessionError {
    fn from(_: rusqlite::Error) -> Self {
        Self::Storage
    }
}

fn insert(result: rusqlite::Result<usize>) -> Result<(), SessionError> {
    match result {
        Ok(1) => Ok(()),
        Err(err) => match err.sqlite_error().map(|e| e.extended_code.get()) {
            Some(ffi::SQLITE_CONSTRAINT_PRIMARYKEY | ffi::SQLITE_CONSTRAINT_UNIQUE) => {
                Err(SessionError::DuplicateId)
            }
            Some(ffi::SQLITE_CONSTRAINT_FOREIGNKEY) => Err(SessionError::MissingProject),
            _ => Err(SessionError::Storage),
        },
        _ => Err(SessionError::Storage),
    }
}

fn id(row: &Row<'_>, column: usize) -> rusqlite::Result<u64> {
    row.get(column).map(u64::from_be_bytes)
}

fn load(db: &Connection) -> Result<Sessions, SessionError> {
    let mut sessions = Sessions::default();
    let version: i64 = db.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if version < 5 {
        return Ok(sessions);
    }
    if version >= 7 {
        let retired: Option<[u8; 8]> =
            db.query_row("SELECT MAX(id) FROM retired_ids", [], |row| row.get(0))?;
        sessions.retired_through = retired.map(u64::from_be_bytes);
    }
    let mut projects = db.prepare("SELECT id, name FROM projects")?;
    let mut rows = projects.query([])?;
    while let Some(row) = rows.next()? {
        sessions.add_project(ProjectId(id(row, 0)?), row.get(1)?)?;
    }

    let mut profiles =
        db.prepare("SELECT project_id, id, name, provider, model, role FROM profiles")?;
    let mut rows = profiles.query([])?;
    while let Some(row) = rows.next()? {
        let role = match row.get::<_, String>(5)?.as_str() {
            "coordinator" => Role::Coordinator,
            "worker" => Role::Worker,
            "consultant" => Role::Consultant,
            "reviewer" => Role::Reviewer,
            _ => return Err(SessionError::Storage),
        };
        sessions.add_profile(
            ProjectId(id(row, 0)?),
            ProfileId(id(row, 1)?),
            Profile {
                name: row.get(2)?,
                provider: row.get(3)?,
                model: row.get(4)?,
                role,
            },
        )?;
    }

    let mut threads = db.prepare("SELECT project_id, id, title, active_profile FROM threads")?;
    let mut rows = threads.query([])?;
    while let Some(row) = rows.next()? {
        let project = ProjectId(id(row, 0)?);
        let thread = ThreadId(id(row, 1)?);
        sessions.add_thread(project, thread, row.get(2)?)?;
        if let Some(bytes) = row.get::<_, Option<[u8; 8]>>(3)? {
            sessions.select_agent(project, thread, ProfileId(u64::from_be_bytes(bytes)))?;
        }
    }
    if version >= 6 {
        let mut focus =
            db.prepare("SELECT project_id,thread_id FROM workspace_focus WHERE singleton=1")?;
        let mut rows = focus.query([])?;
        if let Some(row) = rows.next()? {
            sessions.set_focus(
                ProjectId(id(row, 0)?),
                row.get::<_, Option<[u8; 8]>>(1)?
                    .map(|bytes| ThreadId(u64::from_be_bytes(bytes))),
            )?;
        }
    }
    Ok(sessions)
}

struct Records<'a>(&'a Connection);
impl Records<'_> {
    fn set_focus(
        &mut self,
        project: ProjectId,
        thread: Option<ThreadId>,
    ) -> Result<(), SessionError> {
        self.0.execute(
            "INSERT INTO workspace_focus(singleton,project_id,thread_id)
            VALUES(1,?1,?2) ON CONFLICT(singleton) DO UPDATE SET
            project_id=excluded.project_id, thread_id=excluded.thread_id",
            params![project.0.to_be_bytes(), thread.map(|id| id.0.to_be_bytes())],
        )?;
        Ok(())
    }

    fn add_project(&mut self, id: ProjectId, name: &str) -> Result<(), SessionError> {
        insert(self.0.execute(
            "INSERT INTO projects(id,name) VALUES(?1,?2)",
            params![id.0.to_be_bytes(), name],
        ))
    }

    fn rename_project(&mut self, id: ProjectId, name: &str) -> Result<(), SessionError> {
        match self.0.execute(
            "UPDATE projects SET name=?2 WHERE id=?1",
            params![id.0.to_be_bytes(), name],
        )? {
            1 => Ok(()),
            _ => Err(SessionError::MissingProject),
        }
    }

    fn add_thread(
        &mut self,
        project: ProjectId,
        id: ThreadId,
        title: &str,
    ) -> Result<(), SessionError> {
        insert(self.0.execute(
            "INSERT INTO threads(project_id,id,title) VALUES(?1,?2,?3)",
            params![project.0.to_be_bytes(), id.0.to_be_bytes(), title],
        ))
    }

    fn add_profile(
        &mut self,
        project: ProjectId,
        id: ProfileId,
        profile: &Profile,
    ) -> Result<(), SessionError> {
        let role = match profile.role {
            Role::Worker => "worker",
            Role::Coordinator => "coordinator",
            Role::Reviewer => "reviewer",
            Role::Consultant => "consultant",
        };
        insert(self.0.execute(
            "INSERT INTO profiles(project_id, id, name, provider, model, role)
             VALUES(?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                project.0.to_be_bytes(),
                id.0.to_be_bytes(),
                profile.name,
                profile.provider,
                profile.model,
                role
            ],
        ))
    }

    fn select_agent(
        &mut self,
        project: ProjectId,
        thread: ThreadId,
        profile: ProfileId,
    ) -> Result<(), SessionError> {
        match self.0.execute(
            "UPDATE threads SET active_profile=?3 WHERE project_id=?1 AND id=?2",
            params![
                project.0.to_be_bytes(),
                thread.0.to_be_bytes(),
                profile.0.to_be_bytes()
            ],
        ) {
            Ok(1) => Ok(()),
            Ok(0) => Err(SessionError::MissingThread),
            Err(e)
                if e.sqlite_error().is_some_and(|e| {
                    e.extended_code.get() == ffi::SQLITE_CONSTRAINT_FOREIGNKEY
                }) =>
            {
                Err(SessionError::MissingProfile)
            }
            _ => Err(SessionError::Storage),
        }
    }
}
impl SessionStore for Ledger {
    fn create_selected(&mut self, item: NewItem<'_>) -> Result<(), SessionError> {
        let tx = self.0.transaction()?;
        let mut records = Records(&tx);
        match item {
            NewItem::Project(p, name) => {
                records.add_project(p, name)?;
                records.set_focus(p, None)?;
            }
            NewItem::Thread(p, t, title) => {
                records.add_thread(p, t, title)?;
                records.set_focus(p, Some(t))?;
            }
            NewItem::Agent(p, t, a, profile) => {
                records.add_profile(p, a, &profile)?;
                records.select_agent(p, t, a)?;
                records.set_focus(p, Some(t))?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    fn set_focus(
        &mut self,
        project: ProjectId,
        thread: Option<ThreadId>,
    ) -> Result<(), SessionError> {
        Records(&self.0).set_focus(project, thread)
    }
    fn add_project(&mut self, id: ProjectId, name: &str) -> Result<(), SessionError> {
        Records(&self.0).add_project(id, name)
    }
    fn rename_project(&mut self, id: ProjectId, name: &str) -> Result<(), SessionError> {
        Records(&self.0).rename_project(id, name)
    }
    fn add_thread(
        &mut self,
        project: ProjectId,
        id: ThreadId,
        title: &str,
    ) -> Result<(), SessionError> {
        Records(&self.0).add_thread(project, id, title)
    }
    fn add_profile(
        &mut self,
        project: ProjectId,
        id: ProfileId,
        profile: &Profile,
    ) -> Result<(), SessionError> {
        Records(&self.0).add_profile(project, id, profile)
    }
    fn select_agent(
        &mut self,
        project: ProjectId,
        thread: ThreadId,
        profile: ProfileId,
    ) -> Result<(), SessionError> {
        Records(&self.0).select_agent(project, thread, profile)
    }
    fn sessions(&self) -> Result<Sessions, SessionError> {
        let tx = self.0.unchecked_transaction()?;
        let sessions = load(&tx)?;
        tx.commit()?;
        Ok(sessions)
    }
}
