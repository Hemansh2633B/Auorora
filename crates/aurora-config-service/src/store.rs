//! On-disk compatibility boundary. Hash the bytes on disk, not a reserialized TOML value.
use aurora_core::config::Config;
use rustix::{
    fs::{flock, FlockOperation, OFlags},
    process::getuid,
};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, DirBuilder, File, OpenOptions},
    io::{self, Read, Write},
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

pub const LIMIT: usize = 65536;
const DEFAULT: &str = "schema_version = 1\n";
const PROFILE: &str = "config.toml";
const BACKUP: &str = "config.toml.bak";
#[derive(Debug)]
pub enum Error {
    Rejected(&'static str),
    Unavailable,
}
impl From<io::Error> for Error {
    fn from(_: io::Error) -> Self {
        Self::Unavailable
    }
}
pub enum Edit<'a> {
    Apply(&'a str),
    Reset,
    Restore,
}
pub struct Store(pub PathBuf);
// flock belongs to the open file description. A concurrent fork/exec can
// briefly inherit the descriptor even with CLOEXEC; closing only the parent
// copy would leave the next completed transaction spuriously contended.
struct ProfileLock(File);
impl Drop for ProfileLock {
    fn drop(&mut self) {
        let _ = flock(&self.0, FlockOperation::Unlock);
    }
}
fn revision(data: Option<&[u8]>) -> String {
    data.map_or_else(|| "absent".into(), |b| format!("{:x}", Sha256::digest(b)))
}
fn valid(bytes: &[u8]) -> Option<&str> {
    std::str::from_utf8(bytes)
        .ok()
        .filter(|t| Config::parse(t).is_ok())
}
fn safe_options() -> OpenOptions {
    let mut opt = OpenOptions::new();
    opt.custom_flags((OFlags::NOFOLLOW | OFlags::NONBLOCK).bits() as i32);
    opt
}
impl Store {
    fn load(&self, name: &str) -> Result<Option<Vec<u8>>, Error> {
        let f = match safe_options().read(true).open(self.0.join(name)) {
            Ok(f) => f,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        let m = f.metadata()?;
        if !m.is_file() || m.uid() != getuid().as_raw() || m.mode() & 0o022 != 0 {
            return Err(Error::Rejected(
                "Profile must be an owned regular file without group/other write access",
            ));
        }
        let mut b = Vec::new();
        f.take(LIMIT as u64 + 1).read_to_end(&mut b)?;
        if b.len() > LIMIT {
            return Err(Error::Rejected(
                "Oversized file: move it aside before editing",
            ));
        }
        Ok(Some(b))
    }
    pub fn read(&self) -> Result<(String, String, bool), Error> {
        let old = self.load(PROFILE)?;
        let text = old.as_deref().and_then(valid);
        Ok((
            revision(old.as_deref()),
            text.unwrap_or(DEFAULT).into(),
            old.is_none() || text.is_some(),
        ))
    }
    fn lock(&self) -> Result<ProfileLock, Error> {
        DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&self.0)?;
        let m = self.0.symlink_metadata()?;
        if !m.is_dir() || m.uid() != getuid().as_raw() || m.mode() & 0o022 != 0 {
            return Err(Error::Rejected(
                "Configuration directory is not privately controlled",
            ));
        }
        let f = safe_options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .mode(0o600)
            .open(self.0.join(".profile.lock"))?;
        let m = f.metadata()?;
        if !m.is_file() || m.uid() != getuid().as_raw() || m.mode() & 0o077 != 0 {
            return Err(Error::Rejected("Invalid profile lock"));
        }
        flock(&f, FlockOperation::NonBlockingLockExclusive).map_err(|e| {
            if e == rustix::io::Errno::WOULDBLOCK {
                Error::Rejected("Profile busy in another session: reload before saving")
            } else {
                Error::Unavailable
            }
        })?;
        Ok(ProfileLock(f))
    }
    fn write(&self, name: &str, bytes: &[u8]) -> Result<(), Error> {
        let tmp = self.0.join(".aurora-profile.pending");
        match fs::remove_file(&tmp) {
            Ok(()) => (),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(e.into()),
        };
        let mut f = safe_options()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&tmp)?;
        struct Cleanup<'a>(&'a Path);
        impl Drop for Cleanup<'_> {
            fn drop(&mut self) {
                let _ = fs::remove_file(self.0);
            }
        }
        let _cleanup = Cleanup(&tmp);
        f.write_all(bytes)?;
        #[cfg(test)]
        if name == PROFILE && std::env::var_os("AURORA_TEST_SYNC_FAILURE").is_some() {
            return Err(Error::Unavailable);
        }
        f.sync_all()?;
        #[cfg(test)]
        if name == PROFILE && std::env::var_os("AURORA_TEST_DIE_BEFORE_RENAME").is_some() {
            std::process::exit(73)
        }
        fs::rename(&tmp, self.0.join(name))?;
        File::open(&self.0)?.sync_all()?;
        Ok(())
    }
    pub fn edit(&self, expected: &str, edit: Edit<'_>) -> Result<String, Error> {
        let _lock = self.lock()?;
        let old = self.load(PROFILE)?;
        if expected != revision(old.as_deref()) {
            return Err(Error::Rejected(
                "Configuration changed: reload before saving",
            ));
        }
        let (proposal, backup) = match edit {
            Edit::Restore => (
                self.load(BACKUP)?
                    .filter(|b| valid(b).is_some())
                    .ok_or(Error::Rejected("No valid profile backup to restore"))?,
                "config.toml.before-restore",
            ),
            Edit::Reset => (DEFAULT.as_bytes().to_vec(), BACKUP),
            Edit::Apply(text) => {
                if text.len() > LIMIT || valid(text.as_bytes()).is_none() {
                    return Err(Error::Rejected("Configuration rejected by Aurora schema"));
                }
                if old.as_deref().is_some_and(|b| valid(b).is_none()) {
                    return Err(Error::Rejected(
                        "Stored file is invalid: reset explicitly to recover",
                    ));
                }
                let doc: toml::Table =
                    toml::from_str(text).map_err(|_| Error::Rejected("Invalid TOML"))?;
                let proposal = if doc.contains_key("schema_version") {
                    text.into()
                } else {
                    format!("{DEFAULT}{text}")
                };
                if proposal.len() > LIMIT || valid(proposal.as_bytes()).is_none() {
                    return Err(Error::Rejected("Cannot migrate proposal"));
                }
                (proposal.into_bytes(), BACKUP)
            }
        };
        if old.as_deref() != Some(&proposal) {
            if let Some(b) = old {
                self.write(backup, &b)?
            }
            self.write(PROFILE, &proposal)?
        }
        Ok(revision(Some(&proposal)))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn predecessor_files_and_recovery() {
        let temp = tempfile::tempdir().unwrap();
        let s = Store(temp.path().join("aurora"));
        let (rev, _, ok) = s.read().unwrap();
        assert!(ok);
        assert_eq!(rev, "absent");
        let old = "# migrated beta profile\nmax_windows = 7\n";
        let rev = s.edit(&rev, Edit::Apply(old)).unwrap();
        assert!(s.read().unwrap().1.ends_with(old));
        fs::write(s.0.join(PROFILE), [0xff]).unwrap();
        assert!(s.edit(&rev, Edit::Reset).is_err());
        let (bad, _, ok) = s.read().unwrap();
        assert!(!ok);
        assert!(s.edit(&bad, Edit::Apply(old)).is_err());
        fs::write(s.0.join(BACKUP), old).unwrap();
        s.edit(&bad, Edit::Restore).unwrap();
        assert_eq!(s.read().unwrap().1, old);
        assert_eq!(
            fs::read(s.0.join("config.toml.before-restore")).unwrap(),
            [0xff]
        );
    }
    #[test]
    fn stale_lock_and_staging() {
        let tmp = tempfile::tempdir().unwrap();
        let s = Store(tmp.path().into());
        let held = s.lock().unwrap();
        assert!(matches!(
            s.edit("absent", Edit::Reset),
            Err(Error::Rejected(_))
        ));
        // Models the inherited open file description, without timing a fork.
        let _duplicate = held.0.try_clone().unwrap();
        drop(held);
        fs::write(s.0.join(".aurora-profile.pending"), "incomplete").unwrap();
        s.edit("absent", Edit::Reset).unwrap();
        assert!(!s.0.join(".aurora-profile.pending").exists());
        assert!(s.edit("absent", Edit::Reset).is_err());
    }
    // These hooks exist only in the unit-test executable, never configd.
    #[test]
    fn crash_writer_child() {
        let Some(directory) = std::env::var_os("AURORA_TEST_PROFILE_DIR") else {
            return;
        };
        let s = Store(directory.into());
        let rev = s.read().unwrap().0;
        assert!(s.edit(&rev, Edit::Reset).is_err());
    }
    #[test]
    fn interrupted_real_process_preserves_revision_and_releases_flock() {
        let tmp = tempfile::tempdir().unwrap();
        let s = Store(tmp.path().to_owned());
        let old = b"# preserved bytes\nmax_windows=12\n";
        fs::write(s.0.join(PROFILE), old).unwrap();
        let revision = s.read().unwrap().0;
        for (var, code) in [
            ("AURORA_TEST_SYNC_FAILURE", 0),
            ("AURORA_TEST_DIE_BEFORE_RENAME", 73),
        ] {
            let child = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "store::tests::crash_writer_child"])
                .env("AURORA_TEST_PROFILE_DIR", &s.0)
                .env(var, "1")
                .status()
                .unwrap();
            assert_eq!(child.code(), Some(code));
            assert_eq!(s.read().unwrap().0, revision);
            assert_eq!(fs::read(s.0.join(BACKUP)).unwrap(), old);
        }
        assert!(s.0.join(".aurora-profile.pending").is_file());
        let reset = s.edit(&revision, Edit::Reset).unwrap();
        assert!(!s.0.join(".aurora-profile.pending").exists());
        s.edit(&reset, Edit::Restore).unwrap();
        assert_eq!(fs::read(s.0.join(PROFILE)).unwrap(), old);
    }
    #[test]
    fn deny_large_migration_and_symlink() {
        let tmp = tempfile::tempdir().unwrap();
        let s = Store(tmp.path().into());
        assert!(s.edit("absent", Edit::Apply(&"#".repeat(LIMIT))).is_err());
        std::os::unix::fs::symlink("/dev/null", s.0.join(PROFILE)).unwrap();
        assert!(s.read().is_err());
    }
}
