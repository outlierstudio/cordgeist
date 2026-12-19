//! Private lease files. Sequence allocation is locked and never reused.
use crate::api::{ActionSeq, LeaseAuth, LeaseGrant};
use serde::{Deserialize, Serialize};
use std::{
    fs::{File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Component, Path, PathBuf},
};
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Document {
    auth: LeaseAuth,
    next_seq: u64,
    idle_deadline_ms: u64,
    uncertain: Vec<u64>,
}
pub struct LeaseFile {
    path: std::path::PathBuf,
}
pub struct Allocation {
    file: File,
    doc: Document,
    seq: u64,
}
fn denied() -> io::Error {
    io::ErrorKind::PermissionDenied.into()
}
fn check_path(path: &Path) -> io::Result<()> {
    if !path.is_absolute()
        || path.components().any(|c| {
            matches!(
                c,
                Component::ParentDir | Component::CurDir | Component::Prefix(_)
            )
        })
    {
        return Err(denied());
    }
    Ok(())
}
fn owned_mode(file: &File, mode: u32) -> io::Result<()> {
    let meta = file.metadata()?;
    if !meta.is_file()
        || meta.nlink() != 1
        || meta.uid() != unsafe { libc::geteuid() }
        || meta.mode() & 0o777 != mode
    {
        return Err(denied());
    }
    Ok(())
}
pub(crate) struct PendingLease {
    file: tempfile::NamedTempFile,
    path: PathBuf,
}
impl PendingLease {
    pub(crate) fn publish(mut self, grant: &LeaseGrant) -> io::Result<LeaseFile> {
        let doc = Document {
            auth: grant.auth.clone(),
            next_seq: grant.next_seq.0,
            idle_deadline_ms: grant.idle_deadline_ms,
            uncertain: Vec::new(),
        };
        write_doc(self.file.as_file_mut(), &doc)?;
        self.file
            .persist_noclobber(&self.path)
            .map_err(|e| e.error)?;
        Ok(LeaseFile { path: self.path })
    }
}
impl LeaseFile {
    pub(crate) fn prepare(path: &Path) -> io::Result<PendingLease> {
        check_path(path)?;
        let parent = path.parent().ok_or_else(denied)?;
        owned_mode_dir(parent)?;
        match std::fs::symlink_metadata(path) {
            Ok(_) => return Err(io::ErrorKind::AlreadyExists.into()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            Err(e) => return Err(e),
        }
        let file = tempfile::NamedTempFile::new_in(parent)?;
        owned_mode(file.as_file(), 0o600)?;
        Ok(PendingLease {
            file,
            path: path.into(),
        })
    }
    pub fn create(path: &Path, grant: &LeaseGrant) -> io::Result<Self> {
        Self::prepare(path)?.publish(grant)
    }
    pub fn open(path: &Path) -> io::Result<Self> {
        check_path(path)?;
        let _ = open_locked(path)?;
        Ok(Self { path: path.into() })
    }
    pub fn auth(&self) -> io::Result<LeaseAuth> {
        Ok(read_locked(&self.path)?.auth)
    }
    pub fn allocate(&self) -> io::Result<Allocation> {
        let (file, doc) = open_locked(&self.path)?;
        if matches!(doc.next_seq, 0 | u64::MAX) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(Allocation {
            file,
            seq: doc.next_seq,
            doc,
        })
    }
}
impl Allocation {
    pub fn seq(&self) -> ActionSeq {
        ActionSeq(self.seq)
    }
    pub fn auth(&self) -> &LeaseAuth {
        &self.doc.auth
    }
    /// Call only after the IPC request was fully written.
    pub fn commit_sent(&mut self, uncertain: bool) -> io::Result<()> {
        if uncertain {
            if self.doc.uncertain.len() >= 256 {
                self.doc.uncertain.remove(0);
            }
            self.doc.uncertain.push(self.seq);
        }
        self.doc.next_seq = self.seq.checked_add(1).ok_or(io::ErrorKind::InvalidData)?;
        write_doc(&mut self.file, &self.doc)?;
        Ok(())
    }
}
fn owned_mode_dir(path: &Path) -> io::Result<()> {
    let meta = std::fs::symlink_metadata(path)?;
    if !meta.is_dir() || meta.uid() != unsafe { libc::geteuid() } || meta.mode() & 0o777 != 0o700 {
        return Err(denied());
    }
    Ok(())
}
fn open_locked(path: &Path) -> io::Result<(File, Document)> {
    check_path(path)?;
    owned_mode_dir(path.parent().ok_or_else(denied)?)?;
    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)?;
    owned_mode(&file, 0o600)?;
    let until = std::time::Instant::now() + crate::ipc::framing::MESSAGE_TIMEOUT;
    loop {
        match file.try_lock() {
            Ok(()) => break,
            Err(std::fs::TryLockError::WouldBlock) if std::time::Instant::now() < until => {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            Err(error) => return Err(error.into()),
        }
    }
    let doc = read_doc(&mut file)?;
    Ok((file, doc))
}
fn read_locked(path: &Path) -> io::Result<Document> {
    Ok(open_locked(path)?.1)
}
fn read_doc(file: &mut File) -> io::Result<Document> {
    file.seek(SeekFrom::Start(0))?;
    let mut bytes = Vec::new();
    file.take(64 * 1024 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > 64 * 1024 {
        return Err(io::ErrorKind::InvalidData.into());
    }
    serde_json::from_slice(&bytes).map_err(|_| io::ErrorKind::InvalidData.into())
}
fn write_doc(file: &mut File, doc: &Document) -> io::Result<()> {
    let bytes = serde_json::to_vec(doc).map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?;
    file.seek(SeekFrom::Start(0))?;
    file.set_len(0)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    Ok(())
}
