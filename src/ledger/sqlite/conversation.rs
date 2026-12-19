use super::Ledger;
use crate::{
    conversation::{Conversation, ConversationStore, Entry, check_text},
    session::{ProfileId, ProjectId, SessionError, ThreadId},
};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};

pub(super) fn purge(db: &Connection, project: ProjectId) -> Result<(), SessionError> {
    db.execute(
        "DELETE FROM thread_drafts WHERE project_id=?1",
        [project.0.to_be_bytes()],
    )?;
    db.execute(
        "DELETE FROM conversation_entries WHERE project_id=?1",
        [project.0.to_be_bytes()],
    )?;
    Ok(())
}

fn scope(db: &Connection, p: ProjectId, t: ThreadId) -> Result<(), SessionError> {
    db.query_row(
        "SELECT 1 FROM threads WHERE project_id=?1 AND id=?2",
        params![p.0.to_be_bytes(), t.0.to_be_bytes()],
        |_| Ok(()),
    )
    .optional()?
    .ok_or(SessionError::MissingThread)
}

fn append(
    db: &mut Connection,
    p: ProjectId,
    t: ThreadId,
    owner: Option<ProfileId>,
    text: &str,
) -> Result<(), SessionError> {
    check_text(text)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    scope(&tx, p, t)?;
    let project = p.0.to_be_bytes();
    let thread = t.0.to_be_bytes();
    let owner = owner.map(|id| id.0.to_be_bytes());
    if let Some(id) = owner {
        tx.query_row(
            "SELECT 1 FROM profiles WHERE project_id=?1 AND id=?2",
            params![project, id],
            |_| Ok(()),
        )
        .optional()?
        .ok_or(SessionError::MissingProfile)?;
    }
    tx.execute(
        "INSERT INTO conversation_entries(project_id,thread_id,sequence,owner,body)
         SELECT ?1,?2,COALESCE(MAX(sequence),0)+1,?3,?4 FROM conversation_entries
         WHERE project_id=?1 AND thread_id=?2",
        params![project, thread, owner, text],
    )?;
    tx.commit()?;
    Ok(())
}

impl ConversationStore for Ledger {
    fn conversation(&self, p: ProjectId, t: ThreadId) -> Result<Conversation, SessionError> {
        let tx = self.0.unchecked_transaction()?;
        scope(&tx, p, t)?;
        let version: i64 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        let mut result = Conversation::default();
        if version < 7 {
            return Ok(result);
        }
        let ids = [p.0.to_be_bytes(), t.0.to_be_bytes()];
        if let Some(text) = tx
            .query_row(
                "SELECT body FROM thread_drafts WHERE project_id=?1 AND thread_id=?2",
                ids,
                |row| row.get::<_, String>(0),
            )
            .optional()?
        {
            check_text(&text)?;
            result.draft = text;
        }
        {
            let mut stmt = tx.prepare(
                "SELECT e.sequence,e.body,e.owner,e.unread,p.id FROM conversation_entries e
                 LEFT JOIN profiles p ON e.project_id=p.project_id AND e.owner=p.id
                 WHERE e.project_id=?1 AND e.thread_id=?2 ORDER BY e.sequence",
            )?;
            let mut rows = stmt.query(ids)?;
            while let Some(row) = rows.next()? {
                let text: String = row.get(1)?;
                check_text(&text)?;
                let owner: Option<[u8; 8]> = row.get(2)?;
                if owner != row.get::<_, Option<[u8; 8]>>(4)? {
                    return Err(SessionError::MissingProfile);
                }
                result.entries.push(Entry {
                    sequence: u64::try_from(row.get::<_, i64>(0)?)
                        .map_err(|_| SessionError::Storage)?,
                    text,
                    owner: owner.map(|bytes| ProfileId(u64::from_be_bytes(bytes))),
                    unread: row.get(3)?,
                });
            }
        }
        tx.commit()?;
        Ok(result)
    }
    fn save_draft(&mut self, p: ProjectId, t: ThreadId, text: &str) -> Result<(), SessionError> {
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        scope(&tx, p, t)?;
        let project = p.0.to_be_bytes();
        let thread = t.0.to_be_bytes();
        if text.is_empty() {
            tx.execute(
                "DELETE FROM thread_drafts WHERE project_id=?1 AND thread_id=?2",
                [project, thread],
            )?;
        } else {
            check_text(text)?;
            tx.execute(
                "INSERT INTO thread_drafts(project_id,thread_id,body) VALUES(?1,?2,?3)
                 ON CONFLICT(project_id,thread_id) DO UPDATE SET body=excluded.body",
                params![project, thread, text],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
    fn append_message(
        &mut self,
        p: ProjectId,
        t: ThreadId,
        text: &str,
    ) -> Result<(), SessionError> {
        append(&mut self.0, p, t, None, text)
    }
    fn append_task(
        &mut self,
        p: ProjectId,
        t: ThreadId,
        owner: ProfileId,
        text: &str,
    ) -> Result<(), SessionError> {
        append(&mut self.0, p, t, Some(owner), text)
    }
    fn mark_read(&mut self, p: ProjectId, t: ThreadId, through: u64) -> Result<(), SessionError> {
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        scope(&tx, p, t)?;
        tx.execute(
            "UPDATE conversation_entries SET unread=0
            WHERE project_id=?1 AND thread_id=?2 AND sequence<=?3 AND unread=1",
            params![
                p.0.to_be_bytes(),
                t.0.to_be_bytes(),
                i64::try_from(through).map_err(|_| SessionError::Storage)?
            ],
        )?;
        tx.commit()?;
        Ok(())
    }
}
