//! A saved checkout is a location for navigation. It grants no write access.
use crate::session::{ProjectId, SessionError};
use std::path::Path;

pub struct Worktree(pub(crate) String);

impl Worktree {
    pub fn open(path: &Path) -> Result<Self, SessionError> {
        let root = path
            .canonicalize()
            .map_err(|_| SessionError::InvalidWorktree)?;
        let worktree = Self(
            root.to_str()
                .ok_or(SessionError::InvalidWorktree)?
                .to_owned(),
        );
        if !worktree.available() {
            return Err(SessionError::InvalidWorktree);
        }
        Ok(worktree)
    }

    pub fn available(&self) -> bool {
        let path = Path::new(&self.0);
        path.is_absolute()
            && path.canonicalize().is_ok_and(|p| p == path)
            && path
                .join(".git")
                .symlink_metadata()
                .is_ok_and(|m| m.is_dir() || m.is_file())
    }

    pub fn root(&self) -> &Path {
        Path::new(&self.0)
    }
}

pub trait ProjectStore {
    fn link_worktree(&mut self, p: ProjectId, root: &Worktree) -> Result<(), SessionError>;
    fn worktree(&self, p: ProjectId) -> Result<Option<Worktree>, SessionError>;
    fn purge_project(&mut self, p: ProjectId) -> Result<(), SessionError>;
}

/// The terminal client needs these operations and has no access to a process launcher.
pub trait WorkspaceStore:
    ProjectStore
    + crate::session::SessionStore
    + crate::conversation::ConversationStore
    + crate::recovery::RecoveryStore
{
}

impl<T> WorkspaceStore for T where
    T: ProjectStore
        + crate::session::SessionStore
        + crate::conversation::ConversationStore
        + crate::recovery::RecoveryStore
{
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn linking_requires_a_checkout_root_and_does_not_execute_git() {
        let dir = tempfile::tempdir().unwrap();
        assert!(Worktree::open(dir.path()).is_err());
        std::fs::write(dir.path().join(".git"), "gitdir: synthetic").unwrap();
        let w = Worktree::open(dir.path()).unwrap();
        assert!(w.available());
        assert!(!dir.path().join("synthetic").exists());
    }
}
