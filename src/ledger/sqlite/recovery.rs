use super::Ledger;
use crate::{
    provider::Role,
    recovery::{Binding, Capability, RecoveryStore, local_id},
    session::{ProfileId, ProjectId, SessionError, ThreadId},
};
use rusqlite::{Connection, OptionalExtension, params};

pub(super) fn purge(db: &Connection, project: ProjectId) -> Result<(), SessionError> {
    if db.query_row(
        "SELECT EXISTS(SELECT 1 FROM interruptions WHERE project_id=?1)",
        [project.0.to_be_bytes()],
        |r| r.get::<_, bool>(0),
    )? {
        return Err(SessionError::Interrupted);
    }
    Ok(())
}

fn read(
    db: &Connection,
    project: ProjectId,
    thread: ThreadId,
) -> Result<Option<Binding>, SessionError> {
    let mut stmt = db.prepare(
        "SELECT i.profile_id,i.provider,i.model,i.role,i.session_id
        FROM threads t LEFT JOIN interruptions i
        ON i.project_id=t.project_id AND i.thread_id=t.id
        WHERE t.project_id=?1 AND t.id=?2",
    )?;
    let mut rows = stmt.query(params![project.0.to_be_bytes(), thread.0.to_be_bytes()])?;
    let row = rows.next()?.ok_or(SessionError::MissingThread)?;
    let Some(id) = row.get::<_, Option<[u8; 8]>>(0)? else {
        return Ok(None);
    };
    let role = match row.get::<_, String>(3)?.as_str() {
        "worker" => Role::Worker,
        "coordinator" => Role::Coordinator,
        "consultant" => Role::Consultant,
        "reviewer" => Role::Reviewer,
        _ => return Err(SessionError::Storage),
    };
    let session_id = row.get::<_, String>(4)?;
    if !local_id(&session_id) {
        return Err(SessionError::Storage);
    }
    Ok(Some(Binding {
        project,
        thread,
        profile: ProfileId(u64::from_be_bytes(id)),
        provider: row.get(1)?,
        model: row.get(2)?,
        role,
        session_id,
    }))
}

impl RecoveryStore for Ledger {
    fn capability(
        &self,
        project: ProjectId,
        profile: ProfileId,
    ) -> Result<Capability, SessionError> {
        match self
            .0
            .query_row(
                "SELECT available FROM profiles WHERE project_id=?1 AND id=?2",
                params![project.0.to_be_bytes(), profile.0.to_be_bytes()],
                |row| row.get::<_, i64>(0),
            )
            .optional()?
        {
            Some(1) => Ok(Capability::Available),
            Some(0) => Ok(Capability::Unavailable),
            Some(_) => Err(SessionError::Storage),
            None => Err(SessionError::MissingProfile),
        }
    }
    fn set_capability(
        &mut self,
        project: ProjectId,
        profile: ProfileId,
        state: Capability,
    ) -> Result<(), SessionError> {
        if self.0.execute(
            "UPDATE profiles SET available=?3 WHERE project_id=?1 AND id=?2",
            params![
                project.0.to_be_bytes(),
                profile.0.to_be_bytes(),
                state == Capability::Available
            ],
        )? != 1
        {
            return Err(SessionError::MissingProfile);
        }
        Ok(())
    }
    fn interrupt(
        &mut self,
        project: ProjectId,
        thread: ThreadId,
        profile: ProfileId,
        session_id: &str,
    ) -> Result<(), SessionError> {
        if !local_id(session_id) {
            return Err(SessionError::Storage);
        }
        let inserted=self.0.execute("INSERT INTO interruptions(project_id,thread_id,profile_id,provider,model,role,session_id)
            SELECT p.project_id,t.id,p.id,p.provider,p.model,p.role,?4
            FROM profiles p JOIN threads t ON t.project_id=p.project_id AND t.active_profile=p.id
            WHERE p.project_id=?1 AND t.id=?2 AND p.id=?3",params![project.0.to_be_bytes(),thread.0.to_be_bytes(),profile.0.to_be_bytes(),session_id])?;
        if inserted != 1 {
            return Err(SessionError::MissingProfile);
        }
        Ok(())
    }

    fn interruption(
        &self,
        project: ProjectId,
        thread: ThreadId,
    ) -> Result<Option<Binding>, SessionError> {
        read(&self.0, project, thread)
    }

    fn clear_interruption(&mut self, expected: &Binding) -> Result<(), SessionError> {
        let tx = self
            .0
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        if read(&tx, expected.project, expected.thread)?.as_ref() != Some(expected) {
            return Err(SessionError::Interrupted);
        }
        if tx.execute(
            "DELETE FROM interruptions WHERE project_id=?1 AND thread_id=?2",
            params![
                expected.project.0.to_be_bytes(),
                expected.thread.0.to_be_bytes()
            ],
        )? != 1
        {
            return Err(SessionError::Storage);
        }
        tx.commit()?;
        Ok(())
    }
}
