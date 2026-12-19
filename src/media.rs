//! Software media import. Indexing and picker visibility stay separate from the copy.
use crate::api::*;
use std::{
    io::Write,
    path::{Component, Path},
    time::{SystemTime, UNIX_EPOCH},
};

pub(crate) const LIMIT: u64 = 8 * 1024 * 1024;
pub struct SoftwareImport {
    pub result: MediaPushResult,
    pub digest: [u8; 32],
}
pub struct PreparedImport {
    pub digest: [u8; 32],
    bytes: Vec<u8>,
    canonical: std::path::PathBuf,
    root: std::path::PathBuf,
    mime: String,
    destination: String,
    remote_partial: String,
}
impl PreparedImport {
    /// Stable daemon-owned namespace; no credential, digest or personal identity.
    pub fn bind_lease(mut self, lease: &LeaseId, seq: ActionSeq) -> Result<Self, ErrorCode> {
        if lease.0.len() != 64 || !lease.0.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(ErrorCode::LeaseInvalid);
        }
        let dir = self
            .destination
            .rsplit_once('/')
            .ok_or(ErrorCode::InvalidRequest)?
            .0;
        let extension = self
            .destination
            .rsplit_once('.')
            .ok_or(ErrorCode::InvalidRequest)?
            .1;
        let basename = format!("{}-{:032x}", lease.0, seq.0);
        self.remote_partial = format!("{dir}/.{basename}.partial");
        self.destination = format!("{dir}/{basename}.{extension}");
        Ok(self)
    }
}
fn read_source(path: &Path) -> Result<Vec<u8>, ErrorCode> {
    use std::{
        io::Read,
        os::unix::fs::{MetadataExt, OpenOptionsExt},
    };
    let file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .map_err(|_| ErrorCode::InvalidRequest)?;
    let meta = file.metadata().map_err(|_| ErrorCode::InvalidRequest)?;
    if meta.len() > LIMIT {
        return Err(ErrorCode::OutputLimit);
    }
    if !meta.is_file() || meta.uid() != unsafe { libc::geteuid() } || meta.len() == 0 {
        return Err(ErrorCode::InvalidRequest);
    }
    let mut bytes = Vec::new();
    file.take(LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| ErrorCode::InvalidRequest)?;
    if bytes.len() as u64 != meta.len() {
        return Err(ErrorCode::InvalidRequest);
    }
    Ok(bytes)
}

pub fn prepare_import(
    source: &str,
    kind: MediaKind,
    seq: ActionSeq,
    root: &Path,
) -> Result<PreparedImport, ErrorCode> {
    let path = Path::new(source);
    if !path.is_absolute()
        || path
            .components()
            .any(|c| matches!(c, Component::ParentDir | Component::CurDir))
    {
        return Err(ErrorCode::InvalidRequest);
    }
    let root = std::fs::canonicalize(root).map_err(|_| ErrorCode::InvalidRequest)?;
    let canonical = std::fs::canonicalize(path).map_err(|_| ErrorCode::InvalidRequest)?;
    if !canonical.starts_with(&root) {
        return Err(ErrorCode::InvalidRequest);
    }
    let first = read_source(&canonical)?;
    let second = read_source(&canonical)?;
    if first != second {
        return Err(ErrorCode::InvalidRequest);
    }
    let mime = match kind {
        MediaKind::Image if first.starts_with(b"\x89PNG\r\n\x1a\n") => "image/png",
        MediaKind::Image if first.starts_with(&[0xff, 0xd8, 0xff]) => "image/jpeg",
        MediaKind::Video if first.len() > 12 && &first[4..8] == b"ftyp" => "video/mp4",
        _ => return Err(ErrorCode::InvalidRequest),
    };
    let ext = if mime.starts_with("video") {
        "mp4"
    } else if mime.ends_with("jpeg") {
        "jpg"
    } else {
        "png"
    };
    let dir = if mime.starts_with("video") {
        "Movies"
    } else {
        "Pictures"
    };
    let destination = format!("/sdcard/{dir}/Cordgeist/{:032x}.{ext}", seq.0);
    let remote_partial = format!("/sdcard/{dir}/Cordgeist/.{:032x}.partial", seq.0);
    let digest = blake3::hash(&first);
    Ok(PreparedImport {
        digest: *digest.as_bytes(),
        bytes: first,
        canonical,
        root,
        mime: mime.into(),
        destination,
        remote_partial,
    })
}
#[cfg(any(test, feature = "fake"))]
pub(crate) fn import_prepared_software(
    prepared: PreparedImport,
    seq: ActionSeq,
) -> Result<SoftwareImport, ErrorCode> {
    let name = prepared
        .canonical
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    if name.starts_with("fault-mismatch") {
        return Err(ErrorCode::InvalidRequest);
    }
    if name.starts_with("fault-full") {
        return Err(ErrorCode::OutputLimit);
    }
    if name.starts_with("fault-interrupt") {
        return Err(ErrorCode::ProcessFailed);
    }
    let indexed = if name.starts_with("fault-scan") {
        Stage::Error("scan-file denied".into())
    } else {
        Stage::Unknown
    };
    Ok(SoftwareImport {
        digest: prepared.digest,
        result: MediaPushResult {
            receipt: Receipt {
                action_id: ActionId(format!("media:{seq}", seq = seq.0)),
                seq,
                transport: "FAKE-software-only/adb-transfer".into(),
                started_ms: 0,
                finished_ms: 0,
                input_status: InputStatus::NotSent,
                observation_status: ObservationStatus::Failed,
                cleanup: Cleanup::Neutral,
                cancelled: false,
                retry_guidance: "Reuse this sequence. Do not create another destination.".into(),
            },
            media: MediaResult {
                copied: Stage::Known(true),
                indexed,
                picker_verified: Stage::Unknown,
                destination: prepared.destination,
                bytes: prepared.bytes.len() as u64,
                mime: prepared.mime,
                uri: None,
            },
        },
    })
}
fn transfer_output(finished: crate::adb::Finished) -> Result<crate::adb::Output, ErrorCode> {
    if finished.success {
        return Ok(finished.output);
    }
    let reason = String::from_utf8_lossy(&finished.output.stderr);
    Err(if reason.contains("No space left") {
        ErrorCode::OutputLimit
    } else if reason.contains("device offline")
        || reason.contains("no devices/emulators found")
        || reason.contains("device disconnected")
        || (reason.contains("device '") && reason.contains("not found"))
        || reason.contains("transport id") && reason.contains("not found")
    {
        ErrorCode::DeviceDisconnected
    } else {
        ErrorCode::ProcessFailed
    })
}
async fn active_personal_user(
    adb: &crate::adb::Adb,
    target: &crate::adb::Target,
) -> Result<(), ErrorCode> {
    let user = adb
        .finished(
            target,
            &["shell", "am get-current-user"],
            64,
            std::time::Duration::from_secs(2),
        )
        .await?;
    if transfer_output(user)?.stdout.trim_ascii() != b"0" {
        return Err(ErrorCode::MetadataUnsupported);
    }
    Ok(())
}

pub async fn import_supervised(
    adb: &crate::adb::Adb,
    target: &crate::adb::Target,
    prepared: &PreparedImport,
    seq: ActionSeq,
    check: impl Fn() -> Result<(), ErrorCode>,
) -> Result<SoftwareImport, ErrorCode> {
    active_personal_user(adb, target).await?;
    check()?;
    let directory = if prepared.mime.starts_with("video/") {
        "/sdcard/Movies/Cordgeist"
    } else {
        "/sdcard/Pictures/Cordgeist"
    };
    let created = adb
        .finished(
            target,
            &["shell", &format!("mkdir -p '{directory}'")],
            256,
            std::time::Duration::from_secs(2),
        )
        .await?;
    transfer_output(created)?;
    let mut local = tempfile::Builder::new()
        .prefix(".cordgeist-")
        .suffix(".partial")
        .tempfile_in(&prepared.root)
        .map_err(|_| ErrorCode::ProcessFailed)?;
    local
        .write_all(&prepared.bytes)
        .map_err(|_| ErrorCode::ProcessFailed)?;
    if read_source(&prepared.canonical)? != prepared.bytes {
        return Err(ErrorCode::InvalidRequest);
    }
    let local_arg = local.path().to_str().ok_or(ErrorCode::InvalidRequest)?;
    check()?;
    let transfer = async {
        transfer_output(
            adb.finished(
                target,
                &["push", local_arg, &prepared.remote_partial],
                1024,
                std::time::Duration::from_secs(2),
            )
            .await?,
        )?;
        let counted = transfer_output(
            adb.finished(
                target,
                &["shell", &format!("wc -c '{}'", prepared.remote_partial)],
                256,
                std::time::Duration::from_secs(2),
            )
            .await?,
        )?;
        let reported = String::from_utf8_lossy(&counted.stdout);
        if reported
            .split_whitespace()
            .next()
            .and_then(|n| n.parse::<usize>().ok())
            != Some(prepared.bytes.len())
        {
            return Err(ErrorCode::ProcessFailed);
        }
        active_personal_user(adb, target).await?;
        check()?;
        transfer_output(
            adb.finished(
                target,
                &[
                    "shell",
                    &format!(
                        "mv '{}' '{}'",
                        prepared.remote_partial, prepared.destination
                    ),
                ],
                256,
                std::time::Duration::from_secs(2),
            )
            .await?,
        )?;
        Ok(())
    }
    .await;
    drop(local);
    if let Err(error) = transfer {
        if error != ErrorCode::DeviceDisconnected && active_personal_user(adb, target).await.is_ok()
        {
            remove_remote(adb, target, &prepared.remote_partial).await;
        }
        return Err(error);
    }
    let (indexed, uri) = scan_file(adb, target, &prepared.destination).await;
    Ok(SoftwareImport {
        digest: prepared.digest,
        result: MediaPushResult {
            receipt: Receipt {
                action_id: ActionId(format!("media:{seq}", seq = seq.0)),
                seq,
                transport: "bounded-adb-supervisor".into(),
                started_ms: 0,
                finished_ms: 0,
                input_status: InputStatus::NotSent,
                observation_status: ObservationStatus::Failed,
                cleanup: Cleanup::Neutral,
                cancelled: false,
                retry_guidance: "Reuse this sequence. Do not create another destination.".into(),
            },
            media: MediaResult {
                copied: Stage::Known(true),
                indexed,
                picker_verified: Stage::Unknown,
                destination: prepared.destination.clone(),
                bytes: prepared.bytes.len() as u64,
                mime: prepared.mime.clone(),
                uri,
            },
        },
    })
}
async fn remove_remote(adb: &crate::adb::Adb, target: &crate::adb::Target, partial: &str) {
    let _ = adb
        .finished(
            target,
            &["shell", &format!("rm '{partial}'")],
            256,
            std::time::Duration::from_secs(2),
        )
        .await;
}
async fn scan_file(
    adb: &crate::adb::Adb,
    target: &crate::adb::Target,
    destination: &str,
) -> (Stage, Option<String>) {
    if active_personal_user(adb, target).await.is_err() {
        return (
            Stage::Error("active personal user unavailable".into()),
            None,
        );
    }
    let command = format!(
        "content call --user 0 --uri content://media --method scan_file --extra 'path:s:{destination}'"
    );
    match adb
        .finished(
            target,
            &["shell", &command],
            4096,
            std::time::Duration::from_millis(400),
        )
        .await
    {
        Err(ErrorCode::ProcessTimeout) => (Stage::Error("scan-file timeout".into()), None),
        Err(ErrorCode::BackendUnavailable) => (Stage::Error("scan-file unavailable".into()), None),
        Err(_) => (Stage::Error("scan-file denied".into()), None),
        Ok(finished) if !finished.success => (Stage::Error("scan-file denied".into()), None),
        Ok(finished) => {
            let text = String::from_utf8_lossy(&finished.output.stdout);
            if text.contains("unavailable") {
                return (Stage::Error("scan-file unavailable".into()), None);
            }
            let uri = text.split_whitespace().find_map(|token| {
                let uri = token
                    .trim_start_matches("result=")
                    .trim_matches(['"', '\'', '}']);
                let (collection, id) = uri
                    .strip_prefix("content://media/external/")?
                    .rsplit_once('/')?;
                if !matches!(collection, "images/media" | "video/media" | "file")
                    || id.is_empty()
                    || !id.bytes().all(|byte| byte.is_ascii_digit())
                {
                    return None;
                }
                Some(uri.to_owned())
            });
            (Stage::Unknown, uri)
        }
    }
}

pub fn stage_bytes(
    root: &Path,
    bytes: &[u8],
    kind: MediaKind,
) -> Result<std::path::PathBuf, ErrorCode> {
    if bytes.is_empty() || bytes.len() as u64 > LIMIT {
        return Err(ErrorCode::InvalidRequest);
    }
    let ok = match kind {
        MediaKind::Image => {
            bytes.starts_with(b"\x89PNG\r\n\x1a\n") || bytes.starts_with(&[0xff, 0xd8, 0xff])
        }
        MediaKind::Video => bytes.len() > 12 && &bytes[4..8] == b"ftyp",
    };
    if !ok {
        return Err(ErrorCode::InvalidRequest);
    }
    let dir = root.join("staging");
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
    match std::fs::DirBuilder::new().mode(0o700).create(&dir) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(_) => return Err(ErrorCode::InvalidRequest),
    }
    let directory = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(&dir)
        .map_err(|_| ErrorCode::InvalidRequest)?;
    let metadata = directory
        .metadata()
        .map_err(|_| ErrorCode::InvalidRequest)?;
    if metadata.uid() != unsafe { libc::geteuid() } || metadata.mode() & 0o777 != 0o700 {
        return Err(ErrorCode::InvalidRequest);
    }
    directory.try_lock().map_err(|_| ErrorCode::QueueFull)?;
    if dir
        .read_dir()
        .map_err(|_| ErrorCode::InvalidRequest)?
        .take(64)
        .count()
        >= 64
    {
        return Err(ErrorCode::OutputLimit);
    }
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let ext = match kind {
        MediaKind::Image => "img",
        MediaKind::Video => "vid",
    };
    let final_path = dir.join(format!("{stamp}.{ext}"));
    let mut partial =
        tempfile::NamedTempFile::new_in(&dir).map_err(|_| ErrorCode::ProcessFailed)?;
    partial
        .write_all(bytes)
        .map_err(|_| ErrorCode::ProcessFailed)?;
    partial
        .persist_noclobber(&final_path)
        .map_err(|_| ErrorCode::ProcessFailed)?;
    Ok(final_path)
}

#[cfg(test)]
mod namespace_tests {
    use super::*;
    #[test]
    fn staging_refuses_linked_directories_and_publishes_private_files() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let root = crate::fixtures::private_tempdir();
        let outside = crate::fixtures::private_tempdir();
        let staging = root.path().join("staging");
        let png = include_bytes!("../tests/fixtures/synthetic.png");
        symlink(outside.path(), &staging).unwrap();
        assert!(stage_bytes(root.path(), png, MediaKind::Image).is_err());
        assert_eq!(outside.path().read_dir().unwrap().count(), 0);
        std::fs::remove_file(staging).unwrap();
        let file = stage_bytes(root.path(), png, MediaKind::Image).unwrap();
        assert_eq!(file.metadata().unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(std::fs::read(file).unwrap(), png);
    }

    #[test]
    fn retries_keep_one_destination_and_new_leases_do_not_overwrite() {
        let dir = crate::fixtures::private_tempdir();
        let source = dir.path().join("owned.png");
        std::fs::write(&source, include_bytes!("../tests/fixtures/synthetic.png")).unwrap();
        let make = |lease: &str| {
            let prepared = prepare_import(
                source.to_str().unwrap(),
                MediaKind::Image,
                ActionSeq(1),
                dir.path(),
            )
            .unwrap()
            .bind_lease(&LeaseId(lease.repeat(16)), ActionSeq(1))
            .unwrap();
            import_prepared_software(prepared, ActionSeq(1))
                .unwrap()
                .result
                .media
                .destination
        };
        assert_eq!(make("aabb"), make("aabb"));
        assert_ne!(make("aabb"), make("ccdd"));
    }
}
