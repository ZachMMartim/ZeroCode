//! The host assigns IDs once. Names may change or repeat across projects.
use crate::provider::Role;
use std::collections::{BTreeMap, btree_map::Entry};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ProjectId(pub u64);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ThreadId(pub u64);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ProfileId(pub u64);

pub struct Profile {
    pub name: String,
    pub provider: String,
    pub model: String,
    pub role: Role,
}

pub struct Thread {
    pub title: String,
    pub active: Option<ProfileId>,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SessionError {
    #[error("this ID is already in use")]
    DuplicateId,
    #[error("project not found")]
    MissingProject,
    #[error("thread not found in this project")]
    MissingThread,
    #[error("profile not found in this project")]
    MissingProfile,
}

#[derive(Default)]
pub struct Sessions {
    projects: BTreeMap<ProjectId, String>,
    threads: BTreeMap<ThreadId, (ProjectId, Thread)>,
    profiles: BTreeMap<ProfileId, (ProjectId, Profile)>,
}

fn insert<K: Ord, V>(map: &mut BTreeMap<K, V>, id: K, value: V) -> Result<(), SessionError> {
    match map.entry(id) {
        Entry::Occupied(_) => Err(SessionError::DuplicateId),
        Entry::Vacant(slot) => {
            slot.insert(value);
            Ok(())
        }
    }
}

impl Sessions {
    pub fn add_project(&mut self, id: ProjectId, name: String) -> Result<(), SessionError> {
        insert(&mut self.projects, id, name)
    }

    pub fn project_name(&self, id: ProjectId) -> Option<&str> {
        self.projects.get(&id).map(String::as_str)
    }

    pub fn rename_project(&mut self, id: ProjectId, name: String) -> Result<(), SessionError> {
        *self
            .projects
            .get_mut(&id)
            .ok_or(SessionError::MissingProject)? = name;
        Ok(())
    }

    pub fn add_thread(
        &mut self,
        project: ProjectId,
        id: ThreadId,
        title: String,
    ) -> Result<(), SessionError> {
        self.project_name(project)
            .ok_or(SessionError::MissingProject)?;
        insert(
            &mut self.threads,
            id,
            (
                project,
                Thread {
                    title,
                    active: None,
                },
            ),
        )
    }

    pub fn add_profile(
        &mut self,
        project: ProjectId,
        id: ProfileId,
        profile: Profile,
    ) -> Result<(), SessionError> {
        self.project_name(project)
            .ok_or(SessionError::MissingProject)?;
        insert(&mut self.profiles, id, (project, profile))
    }

    pub fn thread(&self, project: ProjectId, id: ThreadId) -> Result<&Thread, SessionError> {
        match self.threads.get(&id) {
            Some((owner, thread)) if *owner == project => Ok(thread),
            _ => Err(SessionError::MissingThread),
        }
    }

    pub fn profile(&self, project: ProjectId, id: ProfileId) -> Result<&Profile, SessionError> {
        match self.profiles.get(&id) {
            Some((owner, profile)) if *owner == project => Ok(profile),
            _ => Err(SessionError::MissingProfile),
        }
    }

    /// Selection records a preference. It never grants permission to send a task.
    pub fn select_agent(
        &mut self,
        project: ProjectId,
        thread: ThreadId,
        profile: ProfileId,
    ) -> Result<(), SessionError> {
        self.profile(project, profile)?;
        match self.threads.get_mut(&thread) {
            Some((owner, thread)) if *owner == project => {
                thread.active = Some(profile);
                Ok(())
            }
            _ => Err(SessionError::MissingThread),
        }
    }
}
