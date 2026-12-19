//! Open private state only on explicit requests.
use std::{env, fs, io, path::PathBuf, process::ExitCode};
use zerocode::{
    demo::save,
    ledger::{History, Ledger, RunId, RunStore, StoreError},
    workflow::{Event, State, Verdict},
};

#[cfg(windows)]
mod windows;

#[cfg(windows)]
fn linked(meta: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const REPARSE_POINT: u32 = 0x400;
    meta.file_attributes() & REPARSE_POINT != 0
}

#[cfg(not(windows))]
fn linked(meta: &fs::Metadata) -> bool {
    meta.is_symlink()
}

#[cfg(any(unix, test))]
enum UnixEntry {
    Home,
    StateDirectory,
    DatabaseFile,
}

#[cfg(any(unix, test))]
impl UnixEntry {
    fn allowed(&self, user: u32, owner: u32, mode: u32) -> bool {
        owner == user
            && match self {
                Self::Home => mode & 0o022 == 0,
                Self::StateDirectory => mode & 0o077 == 0,
                // The private parent protects files created with SQLite's default mode.
                Self::DatabaseFile => true,
            }
    }

    #[cfg(unix)]
    fn check(&self, meta: &fs::Metadata) -> io::Result<()> {
        use std::os::unix::fs::MetadataExt;
        if self.allowed(rustix::process::geteuid().as_raw(), meta.uid(), meta.mode()) {
            Ok(())
        } else {
            Err(io::ErrorKind::PermissionDenied.into())
        }
    }
}

fn database_path(create: bool, name: &str) -> io::Result<PathBuf> {
    let (variable, folder) = if cfg!(windows) {
        ("LOCALAPPDATA", "ZeroCode")
    } else {
        ("HOME", ".zerocode")
    };
    let denied = io::ErrorKind::PermissionDenied;
    let root = PathBuf::from(env::var_os(variable).ok_or(denied)?);
    if !root.is_absolute() {
        return Err(denied.into());
    }
    let root = root.canonicalize()?;
    #[cfg(unix)]
    UnixEntry::Home.check(&root.metadata()?)?;
    #[cfg(windows)]
    let access = windows::Access::current()?;
    #[cfg(windows)]
    access.directory(&root)?;
    let dir = root.join(folder);
    for parent in root.ancestors() {
        if parent.join(".git").try_exists()? {
            return Err(denied.into());
        }
    }
    if create {
        #[cfg(unix)]
        let result = {
            use std::os::unix::fs::DirBuilderExt;
            fs::DirBuilder::new().mode(0o700).create(&dir)
        };
        #[cfg(not(unix))]
        let result = fs::create_dir(&dir);
        if let Err(e) = result
            && e.kind() != io::ErrorKind::AlreadyExists
        {
            return Err(e);
        }
    }
    let meta = dir.symlink_metadata()?;
    if linked(&meta) || !meta.is_dir() || dir.join(".git").try_exists()? {
        return Err(denied.into());
    }
    #[cfg(unix)]
    UnixEntry::StateDirectory.check(&meta)?;
    #[cfg(windows)]
    access.directory(&dir)?;
    for suffix in ["", "-journal", "-wal", "-shm"] {
        let path = dir.join(format!("{name}{suffix}"));
        match path.symlink_metadata() {
            Ok(meta) if linked(&meta) || !meta.is_file() => return Err(denied.into()),
            #[cfg(unix)]
            Ok(meta) if std::os::unix::fs::MetadataExt::nlink(&meta) != 1 => {
                return Err(denied.into());
            }
            #[cfg(unix)]
            Ok(meta) => UnixEntry::DatabaseFile.check(&meta)?,
            #[cfg(windows)]
            Ok(_) => access.file(&path)?,
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    Ok(dir.join(name))
}

pub fn workspace() -> io::Result<ExitCode> {
    let interactive = crate::tui::interactive();
    let result = database_path(interactive, "workspace.db").and_then(|path| {
        let mut store = if interactive {
            Ledger::open(&path)
        } else {
            Ledger::open_existing(&path)
        }
        .map_err(|_| io::Error::other("storage"))?;
        crate::tui::local::run(&mut store, interactive)
    });
    match result {
        Ok(()) => Ok(ExitCode::SUCCESS),
        Err(_) => {
            eprintln!(
                "Cannot open the local workspace. Check permissions or start in a terminal first."
            );
            Ok(ExitCode::FAILURE)
        }
    }
}

fn open(create: bool) -> Result<Ledger, StoreError> {
    let path = database_path(create, "demo.db").map_err(|_| StoreError::Storage)?;
    if create {
        Ledger::open(&path)
    } else {
        Ledger::open_existing(&path)
    }
    .map_err(|_| StoreError::Storage)
}

pub fn save_demo(verdict: Verdict) -> io::Result<ExitCode> {
    match open(true).and_then(|mut db| save(&mut db, verdict)) {
        Ok(id) => {
            use std::io::Write;
            writeln!(
                io::stdout().lock(),
                "Saved offline demo {id}\nRun zerocode show {id}"
            )?;
            Ok(ExitCode::SUCCESS)
        }
        Err(_) => {
            eprintln!("Cannot save the demo. Check the local state directory and permissions.");
            Ok(ExitCode::FAILURE)
        }
    }
}

pub fn show(id: RunId, interactive: bool) -> io::Result<ExitCode> {
    match open(false).and_then(|db| db.history(id)) {
        Ok(history) if interactive && crate::tui::interactive() => {
            match crate::tui::inspect(id, history) {
                Ok(()) => Ok(ExitCode::SUCCESS),
                Err(_) => {
                    eprintln!("Cannot display the timeline. Try zerocode show {id}.");
                    Ok(ExitCode::FAILURE)
                }
            }
        }
        Ok(history) => {
            render(io::stdout().lock(), id, &history)?;
            Ok(ExitCode::SUCCESS)
        }
        Err(error) => {
            if error == StoreError::RunNotFound {
                eprintln!("Run not found. Check the saved demo ID.");
            } else {
                eprintln!(
                    "Cannot read saved demos. Check the local state directory or save a demo first."
                );
            }
            Ok(ExitCode::FAILURE)
        }
    }
}

pub(crate) fn outcome(history: &History) -> &'static str {
    match history.state() {
        None => "No writer reservation",
        Some(State::Writing | State::Responding) => "Interrupted. Usage unknown.",
        Some(State::Answered) => "Reply received",
        Some(State::AwaitingConsent(_)) => "Waiting for transfer consent",
        Some(State::Reviewing(_)) => "Review incomplete. Usage unknown.",
        Some(State::Reviewed(_, Verdict::NoFindings)) => "Awaiting human review",
        Some(State::Reviewed(_, Verdict::ChangesRequested)) => "Changes requested",
        Some(State::Cancelled) => "Cancelled. Cleanup unconfirmed.",
    }
}

pub(crate) fn initial_label(role: zerocode::provider::Role) -> &'static str {
    use zerocode::provider::Role;
    match role {
        Role::Worker => "Writer reserved",
        Role::Coordinator => "Coordinator reserved",
        Role::Consultant => "Consultant reserved",
        Role::Reviewer => "Reviewer reserved",
    }
}

pub(crate) fn step_label(event: &Event) -> &'static str {
    match event {
        Event::Proposed(_) => "Writer proposed a change",
        Event::TransferAllowed(_) => "Simulated transfer allowed",
        Event::Reported(_, Verdict::NoFindings) => "Reviewer found no issues",
        Event::Reported(_, Verdict::ChangesRequested) => "Reviewer requested changes",
        Event::ReplyReceived => "Reply received",
        Event::Cancel => "Cancellation recorded",
    }
}

fn render(mut out: impl io::Write, id: RunId, history: &History) -> io::Result<()> {
    let outcome = outcome(history);
    writeln!(out, "{outcome}\nOffline demo / run {id}\n")?;
    if let Some(role) = history.initial_role() {
        writeln!(out, "01  {}", initial_label(role))?;
    }
    for (index, event) in history.events().iter().enumerate() {
        let step = step_label(event);
        writeln!(out, "{:02}  {step}", index + 2)?;
        if let Event::Proposed(patch) = event {
            writeln!(out, "    Patch r{}", patch.0)?;
        }
    }
    writeln!(out, "\nRead-only. No automatic retry.")
}

#[cfg(test)]
mod tests {
    use super::UnixEntry::{DatabaseFile, Home, StateDirectory};

    #[test]
    fn unix_storage_requires_the_effective_user_even_when_owners_match_each_other() {
        for entry in [Home, StateDirectory, DatabaseFile] {
            assert!(!entry.allowed(501, 502, 0o700));
            assert!(entry.allowed(501, 501, 0o700));
        }
        assert!(Home.allowed(501, 501, 0o755));
        assert!(!Home.allowed(501, 501, 0o775));
        assert!(!Home.allowed(501, 501, 0o757));
        assert!(!StateDirectory.allowed(501, 501, 0o750));
        assert!(DatabaseFile.allowed(501, 501, 0o644));
    }
}
