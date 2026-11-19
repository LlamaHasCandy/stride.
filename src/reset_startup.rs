//! A one-shot reset request is placed beside this user's unpacked executable, never in distributable ZIPs.
use serde::Deserialize;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    version: u32,
    application_root: std::path::PathBuf,
    operation: String,
}
pub fn pending() -> Result<(), String> {
    if std::env::args().any(|arg| {
        arg == "--private" || arg.starts_with("--profile=") || arg.starts_with("--ui-self-test")
    }) {
        return Ok(());
    }
    let executable = std::env::current_exe().map_err(|_| "Executable location unavailable")?;
    let folder = executable.parent().ok_or("Executable folder unavailable")?;
    let marker = folder.join("reset-default-profile.pending.json");
    if !marker.is_file() {
        return Ok(());
    }
    crate::profiles::no_link(&marker)?;
    let request: Request = serde_json::from_slice(
        &std::fs::read(&marker).map_err(|_| "Reset request cannot be read")?,
    )
    .map_err(|_| "Reset request is invalid; no profile was changed")?;
    if request.version != 1 || request.operation != "backup-and-reset-default" {
        return Err("Unrecognized reset request; no profile was changed".into());
    }
    let root = crate::profiles::root_directory()?
        .canonicalize()
        .map_err(|_| "Stride application data is unavailable")?;
    if request
        .application_root
        .canonicalize()
        .map_err(|_| "Requested profile root is unavailable")?
        != root
    {
        return Err(
            "Reset request names a different application-data directory; no profile was changed"
                .into(),
        );
    }
    let report = crate::profiles::reset_application_default()?;
    crate::profiles::atomic_write(
        &folder.join("DEFAULT-PROFILE-RESET-RECEIPT.json"),
        &serde_json::to_vec_pretty(&report).map_err(|_| "Reset receipt encoding failed")?,
    )?;
    std::fs::remove_file(marker).map_err(|_|"The profile was backed up and reset, but the one-shot marker could not be removed. Remove reset-default-profile.pending.json before launching again.")?;
    Ok(())
}
