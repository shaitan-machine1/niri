use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use anyhow::{ensure, Context as _};

pub fn validate_directory(path: &Path) -> anyhow::Result<()> {
    ensure!(path.is_absolute(), "SESSION_RUNTIME_DIR must be absolute");
    let info = fs::metadata(path).context("cannot inspect SESSION_RUNTIME_DIR")?;
    ensure!(
        info.is_dir() && info.uid() == unsafe { libc::geteuid() },
        "SESSION_RUNTIME_DIR must be a directory owned by this user"
    );
    Ok(())
}

pub fn terminate_session_helper(runtime: Option<&Path>) -> anyhow::Result<Option<PathBuf>> {
    let Some(runtime) = runtime else {
        return Ok(None);
    };
    validate_directory(runtime)?;
    let helper = runtime.join("terminate-session");
    match fs::symlink_metadata(&helper) {
        Ok(_) => (),
        Err(err) if err.kind() == io::ErrorKind::NotFound => {
            // ENOENT is a native logout only if the runtime still exists.
            validate_directory(runtime)?;
            return Ok(None);
        }
        Err(err) => return Err(err).context("cannot inspect terminate-session helper"),
    }
    let info = fs::metadata(&helper).context("cannot resolve terminate-session helper")?;
    ensure!(
        info.is_file() && info.mode() & 0o111 != 0,
        "terminate-session helper must be an executable file"
    );
    Ok(Some(helper))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{symlink, PermissionsExt as _};

    #[test]
    fn only_unset_runtime_or_absent_helper_uses_native_logout() {
        let runtime = std::env::temp_dir().join(format!("niri-helper-test-{}", std::process::id()));
        fs::create_dir(&runtime).unwrap();
        let helper = runtime.join("terminate-session");
        assert_eq!(terminate_session_helper(None).unwrap(), None);
        assert_eq!(terminate_session_helper(Some(&runtime)).unwrap(), None);
        assert!(terminate_session_helper(Some(Path::new("relative"))).is_err());
        symlink(runtime.join("missing"), &helper).unwrap();
        assert!(terminate_session_helper(Some(&runtime)).is_err());
        fs::remove_file(&helper).unwrap();
        fs::write(&helper, b"#!/bin/sh\nexit 0\n").unwrap();
        assert!(terminate_session_helper(Some(&runtime)).is_err());
        fs::set_permissions(&helper, fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(
            terminate_session_helper(Some(&runtime)).unwrap(),
            Some(helper.clone())
        );
        fs::remove_file(helper).unwrap();
        fs::remove_dir(&runtime).unwrap();
        assert!(terminate_session_helper(Some(&runtime)).is_err());
    }
}
