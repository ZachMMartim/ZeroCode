//! Session identity checks never start or authorize a turn.
use crate::{
    provider::Role,
    session::{ProfileId, ProjectId, SessionError, ThreadId},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capability {
    Unavailable,
    Available,
}
impl Capability {
    pub fn reason(self) -> &'static str {
        match self {
            Self::Unavailable => "Provider unavailable. Tab to switch.",
            Self::Available => "Recheck provider before use.",
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Binding {
    pub project: ProjectId,
    pub thread: ThreadId,
    pub profile: ProfileId,
    pub provider: String,
    pub model: String,
    pub role: Role,
    /// Host-assigned local reference. Credentials stay with the provider.
    pub session_id: String,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ResumeError {
    #[error("Session changed. Check the original thread and agent.")]
    Mismatch,
    #[error("Provider unavailable. Check the original provider.")]
    Unavailable,
}

pub(crate) fn local_id(value: &str) -> bool {
    value
        .parse::<std::num::NonZeroU64>()
        .is_ok_and(|id| id.to_string() == value)
}

impl Binding {
    /// Compare with an exact host lookup and a fresh capability check.
    /// The stored capability describes a past observation only.
    pub fn validate(&self, requested: &Self, current: Capability) -> Result<(), ResumeError> {
        if self != requested
            || !local_id(&self.session_id)
            || self.provider.trim().is_empty()
            || self.model.trim().is_empty()
        {
            return Err(ResumeError::Mismatch);
        }
        if current == Capability::Unavailable {
            return Err(ResumeError::Unavailable);
        }
        Ok(())
    }
}

pub trait RecoveryStore {
    fn capability(
        &self,
        project: ProjectId,
        profile: ProfileId,
    ) -> Result<Capability, SessionError>;
    fn set_capability(
        &mut self,
        project: ProjectId,
        profile: ProfileId,
        state: Capability,
    ) -> Result<(), SessionError>;
    fn interrupt(
        &mut self,
        project: ProjectId,
        thread: ThreadId,
        profile: ProfileId,
        session_id: &str,
    ) -> Result<(), SessionError>;
    fn interruption(
        &self,
        project: ProjectId,
        thread: ThreadId,
    ) -> Result<Option<Binding>, SessionError>;
    fn clear_interruption(&mut self, expected: &Binding) -> Result<(), SessionError>;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_exact_available_session_matches() {
        let saved = Binding {
            project: ProjectId(1),
            thread: ThreadId(2),
            profile: ProfileId(3),
            provider: "fixture".into(),
            model: "sample".into(),
            role: Role::Worker,
            session_id: "4".into(),
        };
        assert_eq!(saved.validate(&saved, Capability::Available), Ok(()));
        assert_eq!(
            saved.validate(&saved, Capability::Unavailable),
            Err(ResumeError::Unavailable)
        );
        for other in [
            Binding {
                project: ProjectId(2),
                ..saved.clone()
            },
            Binding {
                thread: ThreadId(4),
                ..saved.clone()
            },
            Binding {
                profile: ProfileId(5),
                ..saved.clone()
            },
            Binding {
                provider: "other".into(),
                ..saved.clone()
            },
            Binding {
                model: "other".into(),
                ..saved.clone()
            },
            Binding {
                role: Role::Consultant,
                ..saved.clone()
            },
            Binding {
                session_id: "5".into(),
                ..saved.clone()
            },
        ] {
            assert_eq!(
                saved.validate(&other, Capability::Available),
                Err(ResumeError::Mismatch)
            );
        }
        for invalid in ["", "0", "01", "+1", "latest", "fake-token", "1\n"] {
            assert!(!local_id(invalid));
        }
    }
}
