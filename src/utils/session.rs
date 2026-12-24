// SPDX-License-Identifier: GPL-3.0-only
//! Intentional session exit is distinct from a supervised compositor failure.
use std::process::Command;

use anyhow::{ensure, Context};

/// Publish only display/IPC metadata, atomically, for selected per-login services.
pub fn publish_display() -> anyhow::Result<()> {
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
    use std::{fs, io::Write, path::PathBuf};
    let Some(directory) = std::env::var_os("SGLOGIN_SESSION_DIRECTORY") else {
        return Ok(());
    };
    let directory = PathBuf::from(directory);
    let metadata = fs::symlink_metadata(&directory)?;
    ensure!(
        metadata.is_dir()
            && metadata.uid() == unsafe { libc::geteuid() }
            && metadata.mode() & 0o077 == 0,
        "unsafe per-login metadata directory"
    );
    let values: serde_json::Map<String, serde_json::Value> =
        ["WAYLAND_DISPLAY", "DISPLAY", "NIRI_SOCKET"]
            .into_iter()
            .filter_map(|key| {
                std::env::var(key)
                    .ok()
                    .map(|value| (key.to_owned(), value.into()))
            })
            .collect();
    let temporary = directory.join(format!(".display.{}", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temporary)?;
    let result = (|| -> anyhow::Result<()> {
        file.write_all(&serde_json::to_vec(&values)?)?;
        fs::rename(&temporary, directory.join("display.env"))?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}

pub fn managed() -> bool {
    std::env::var_os("SGLOGIN_SESSION_CONTROL").is_some()
}

/// Wait only for the launcher's acceptance, never for graph teardown.
pub fn request_stop() -> anyhow::Result<()> {
    let status = Command::new("sglogin-session-stop")
        .env_remove("SEAT_CONTEXTD_AUTHORITY_FD")
        .status()
        .context("starting sglogin-session-stop")?;
    ensure!(status.success(), "session stop request rejected: {status}");
    Ok(())
}

/// Protect the retained capability before any unrelated exec, including probes.
pub fn protect_authority() -> anyhow::Result<()> {
    let Some(value) = std::env::var_os("SEAT_CONTEXTD_AUTHORITY_FD") else {
        return Ok(());
    };
    let fd: i32 = value.to_str().context("invalid authority FD")?.parse()?;
    ensure!(fd >= 3, "authority must not occupy standard I/O");
    // SAFETY: fcntl only inspects/updates descriptor flags; ownership stays with the service.
    let flags = unsafe { libc::fcntl(fd, libc::F_GETFD) };
    ensure!(flags >= 0, "authority descriptor is closed");
    ensure!(
        unsafe { libc::fcntl(fd, libc::F_SETFD, flags | libc::FD_CLOEXEC) } == 0,
        "cannot protect authority descriptor"
    );
    Ok(())
}
