//! Inspect Windows permissions without changing the user's access rules.
use std::{fs::File, io, os::windows::fs::OpenOptionsExt, path::Path};
use windows_permissions::{
    LocalBox, Sid,
    constants::{AceType, SeObjectType::SE_FILE_OBJECT, SecurityInformation as Info},
    utilities::current_process_sid,
    wrappers::{
        ConvertSecurityDescriptorToStringSecurityDescriptor, GetAce, GetAclInformationSize,
        GetSecurityDescriptorDacl, GetSecurityDescriptorOwner, GetSecurityInfo,
    },
};

const DENIED: io::ErrorKind = io::ErrorKind::PermissionDenied;
const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
const BACKUP_SEMANTICS: u32 = 0x0200_0000;

pub(super) struct Access {
    user: LocalBox<Sid>,
    system: LocalBox<Sid>,
    admins: LocalBox<Sid>,
}

impl Access {
    pub(super) fn current() -> io::Result<Self> {
        Ok(Self {
            user: current_process_sid()?,
            system: "S-1-5-18".parse()?,
            admins: "S-1-5-32-544".parse()?,
        })
    }

    pub(super) fn directory(&self, path: &Path) -> io::Result<()> {
        let dir = File::options()
            .read(true)
            .custom_flags(OPEN_REPARSE_POINT | BACKUP_SEMANTICS)
            .open(path)?;
        let meta = dir.metadata()?;
        if super::linked(&meta) || !meta.is_dir() {
            return Err(DENIED.into());
        }
        self.check(&dir)
    }

    pub(super) fn file(&self, path: &Path) -> io::Result<()> {
        let file = File::options()
            .read(true)
            .custom_flags(OPEN_REPARSE_POINT)
            .open(path)?;
        if super::linked(&file.metadata()?)
            || winapi_util::file::information(&file)?.number_of_links() != 1
        {
            return Err(DENIED.into());
        }
        self.check(&file)
    }

    fn check(&self, handle: &File) -> io::Result<()> {
        let sd = GetSecurityInfo(handle, SE_FILE_OBJECT, Info::Owner | Info::Dacl)?;
        self.check_descriptor(&sd)
    }

    fn check_descriptor(&self, sd: &windows_permissions::SecurityDescriptor) -> io::Result<()> {
        let owner = GetSecurityDescriptorOwner(sd)?.ok_or(DENIED)?;
        if owner != &*self.user && owner != &*self.admins {
            return Err(DENIED.into());
        }
        // A null DACL grants everyone access. The crate's DACL getter panics on
        // that case, so require a populated list before asking it for entries.
        let dacl = ConvertSecurityDescriptorToStringSecurityDescriptor(sd, Info::Dacl)?;
        let text = dacl.to_str().ok_or(DENIED)?;
        // The binding also expects a known ACE type. Only ordinary allow and
        // deny entries are supported, including those inherited by children.
        let mut entries = text.split('(').skip(1).peekable();
        if entries.peek().is_none()
            || !entries.all(|entry| entry.starts_with("A;") || entry.starts_with("D;"))
        {
            return Err(DENIED.into());
        }
        let acl = GetSecurityDescriptorDacl(sd)?.ok_or(DENIED)?;
        for index in 0..GetAclInformationSize(acl)?.AceCount {
            let ace = GetAce(acl, index)?;
            match ace.ace_type() {
                AceType::ACCESS_DENIED_ACE_TYPE => continue,
                AceType::ACCESS_ALLOWED_ACE_TYPE => {
                    let sid = ace.sid().ok_or(DENIED)?;
                    if sid != &*self.user && sid != &*self.system && sid != &*self.admins {
                        return Err(DENIED.into());
                    }
                }
                _ => return Err(DENIED.into()),
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_permissions::wrappers::ConvertStringSecurityDescriptorToSecurityDescriptor;

    #[test]
    fn reject_unknown_owners_and_missing_empty_or_null_access_lists() {
        let access = Access::current().unwrap();
        for rules in [
            "O:WDD:(A;;FA;;;SY)",
            "O:BA",
            "O:BAD:",
            "O:BAD:NO_ACCESS_CONTROL",
            "O:BAD:(A;OICIIO;FR;;;WD)",
        ] {
            let sd = ConvertStringSecurityDescriptorToSecurityDescriptor(rules).unwrap();
            assert!(access.check_descriptor(&sd).is_err(), "{rules}");
        }
        let sd = ConvertStringSecurityDescriptorToSecurityDescriptor(
            "O:BAD:(D;;FW;;;WD)(A;;FA;;;SY)(A;;FA;;;BA)",
        )
        .unwrap();
        access.check_descriptor(&sd).unwrap();
    }
}
