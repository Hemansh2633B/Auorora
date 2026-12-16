//! Passive, bounded local queries. Never subscribe or send a command.
use std::{
    fs, io,
    os::unix::{
        fs::{MetadataExt, PermissionsExt},
        net::UnixDatagram,
    },
    path::{Path, PathBuf},
    time::Duration,
};
pub enum Request {
    Session,
    Input,
}
pub fn query(dir: &Path, name: &str, request: Request) -> io::Result<String> {
    if !dir.is_absolute()
        || !fs::symlink_metadata(dir)?.is_dir()
        || fs::metadata(dir)?.uid() != fs::metadata("/proc/self")?.uid()
        || fs::metadata(dir)?.permissions().mode() & 0o077 != 0
        || name.len() <= 8
        || name.len() > 32
        || !name.starts_with("wayland-")
        || !name[8..].bytes().all(|b| b.is_ascii_digit())
    {
        return Err(io::Error::other("Invalid private session location"));
    }
    let path = dir.join(format!("{name}.shell.{}", std::process::id()));
    let s = UnixDatagram::bind(&path)?;
    struct Clean(PathBuf);
    impl Drop for Clean {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }
    let _guard = Clean(path);
    s.set_read_timeout(Some(Duration::from_secs(2)))?;
    s.connect(dir.join(format!("aurora-control-{name}")))?;
    s.send(match request {
        Request::Session => b"2 info",
        Request::Input => b"3 input-info",
    })?;
    let mut b = [0; 32769];
    let n = s.recv(&mut b)?;
    if n == b.len() {
        return Err(io::Error::other("Oversized diagnostic response"));
    }
    Ok(String::from_utf8_lossy(&b[..n]).into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::DirBuilderExt;
    #[test]
    fn passive_query_never_claims_shell_subscription() {
        let root = std::env::temp_dir().join(format!("aurora-query-{}", std::process::id()));
        fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
        assert!(query(&root, "wayland-../other", Request::Input).is_err());
        let server = UnixDatagram::bind(root.join("aurora-control-wayland-7")).unwrap();
        server
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let responder = std::thread::spawn(move || {
            let mut b = [0; 32];
            let (n, a) = server.recv_from(&mut b).unwrap();
            assert_eq!(&b[..n], b"3 input-info");
            server
                .send_to(b"event0: swipe", a.as_pathname().unwrap())
                .unwrap();
        });
        assert_eq!(
            query(&root, "wayland-7", Request::Input).unwrap(),
            "event0: swipe"
        );
        responder.join().unwrap();
        assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
        fs::remove_dir_all(root).unwrap();
    }
}
