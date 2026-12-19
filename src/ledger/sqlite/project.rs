use super::{Ledger, conversation, recovery};
use crate::{
    project::{ProjectStore, Worktree},
    session::{ProjectId, SessionError},
};
use rusqlite::{OptionalExtension, TransactionBehavior, params};

impl ProjectStore for Ledger {
    fn link_worktree(&mut self, p: ProjectId, root: &Worktree) -> Result<(), SessionError> {
        self.0.execute(
            "INSERT INTO worktrees(project_id,root) VALUES(?1,?2)
            ON CONFLICT(project_id) DO UPDATE SET root=excluded.root",
            params![p.0.to_be_bytes(), root.0],
        )?;
        Ok(())
    }

    fn worktree(&self, p: ProjectId) -> Result<Option<Worktree>, SessionError> {
        Ok(self
            .0
            .query_row(
                "SELECT root FROM worktrees WHERE project_id=?1",
                [p.0.to_be_bytes()],
                |r| Ok(Worktree(r.get(0)?)),
            )
            .optional()?)
    }

    fn purge_project(&mut self, p: ProjectId) -> Result<(), SessionError> {
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let key = [p.0.to_be_bytes()];
        recovery::purge(&tx, p)?;
        conversation::purge(&tx, p)?;
        tx.execute(
            "INSERT OR IGNORE INTO retired_ids(id)
            SELECT id FROM projects WHERE id=?1
            UNION SELECT id FROM threads WHERE project_id=?1
            UNION SELECT id FROM profiles WHERE project_id=?1",
            key,
        )?;
        tx.execute("DELETE FROM worktrees WHERE project_id=?1", key)?;
        tx.execute("DELETE FROM workspace_focus WHERE project_id=?1", key)?;
        tx.execute("DELETE FROM threads WHERE project_id=?1", key)?;
        tx.execute("DELETE FROM profiles WHERE project_id=?1", key)?;
        if tx.execute("DELETE FROM projects WHERE id=?1", key)? != 1 {
            return Err(SessionError::MissingProject);
        }
        tx.commit()?;
        Ok(())
    }
}
