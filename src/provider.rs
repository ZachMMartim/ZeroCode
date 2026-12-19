//! Provider translation only. A prepared turn cannot start a process or grant consent.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Coordinator,
    Worker,
    Reviewer,
    Consultant,
}

/// The host selects the executable. Only fixed flags go on the command line.
pub struct Invocation {
    pub args: Vec<&'static str>,
    pub stdin: Vec<u8>,
}

/// A reply is untrusted data. The controller decides whether a turn succeeded.
pub enum ProviderEvent {
    Ignored,
    Progress,
    Reply(String),
    Failed,
}

#[derive(Debug, Clone, Copy, thiserror::Error, PartialEq, Eq)]
pub enum AdapterError {
    #[error("expected one enabled adapter for this provider and role")]
    Unavailable,
    #[error("the adapter cannot encode this request")]
    InvalidRequest,
    #[error("invalid provider record")]
    InvalidRecord,
    #[error("provider record exceeds 1 MiB")]
    FrameTooLarge,
}

/// Implement once per protocol. Keep per-turn state outside the shared adapter.
pub trait ProviderAdapter: Sync {
    fn prepare(&self, prompt: &str) -> Result<Invocation, AdapterError>;
    fn decode(&self, record: &str) -> Result<ProviderEvent, AdapterError>;
}

/// The host supplies only enabled, tested provider and role pairs.
#[derive(Clone, Copy)]
pub struct Registration {
    pub provider: &'static str,
    pub role: Role,
    pub adapter: &'static dyn ProviderAdapter,
}

pub struct PreparedTurn {
    registration: Registration,
    invocation: Invocation,
}

/// Reject ambiguous routes before encoding any task data.
pub fn prepare(
    enabled: &[Registration],
    provider: &str,
    role: Role,
    prompt: &str,
) -> Result<PreparedTurn, AdapterError> {
    let mut matches = enabled
        .iter()
        .filter(|entry| entry.provider == provider && entry.role == role);
    let registration = *matches.next().ok_or(AdapterError::Unavailable)?;
    if provider.trim().is_empty() || matches.next().is_some() {
        return Err(AdapterError::Unavailable);
    }
    Ok(PreparedTurn {
        invocation: registration.adapter.prepare(prompt)?,
        registration,
    })
}

impl PreparedTurn {
    pub fn provider(&self) -> &'static str {
        self.registration.provider
    }

    pub fn role(&self) -> Role {
        self.registration.role
    }

    pub fn invocation(&self) -> &Invocation {
        &self.invocation
    }

    /// The supervisor must also enforce this limit while reading the stream.
    pub fn decode(&self, record: &[u8]) -> Result<ProviderEvent, AdapterError> {
        if record.len() > MAX_RECORD_BYTES {
            return Err(AdapterError::FrameTooLarge);
        }
        let text = std::str::from_utf8(record).map_err(|_| AdapterError::InvalidRecord)?;
        self.registration.adapter.decode(text)
    }
}

pub const MAX_RECORD_BYTES: usize = 1024 * 1024;
