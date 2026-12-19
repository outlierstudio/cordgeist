use crate::api::ErrorCode;
use std::{process::Stdio, time::Duration};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWriteExt},
    process::Command,
};

pub struct Output {
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub stderr_truncated: bool,
}
pub struct Finished {
    pub output: Output,
    pub success: bool,
}

pub(crate) async fn run(
    mut cmd: Command,
    input: Option<&[u8]>,
    cap: usize,
    deadline: Duration,
    cancelled: impl Future<Output = ()>,
) -> Result<Finished, ErrorCode> {
    cmd.stdin(if input.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    })
    .stdout(Stdio::piped())
    .stderr(Stdio::piped())
    .kill_on_drop(true);
    // Kill/reap the entire subprocess group, including children holding pipes.
    #[cfg(unix)]
    cmd.process_group(0);
    let mut child = cmd.spawn().map_err(|error| {
        // Stable host error details only: never executable paths, argv,
        // environment or subprocess output. No retry or deadline extension.
        eprintln!(
            "subprocess stage=spawn kind={:?} os-code={:?}",
            error.kind(),
            error.raw_os_error()
        );
        ErrorCode::BackendUnavailable
    })?;
    // A fast child can exit before Tokio records its pid. pid 0 must never
    // be used as a process-group signal.
    let pid = child.id().unwrap_or(0);
    let mut group = ProcessGroup {
        pid,
        armed: pid != 0,
    };
    let stdout = child.stdout.take().ok_or(ErrorCode::ProcessFailed)?;
    let stderr = child.stderr.take().ok_or(ErrorCode::ProcessFailed)?;
    let stdin = child.stdin.take();
    let work = async {
        tokio::try_join!(
            async move {
                if let (Some(mut pipe), Some(bytes)) = (stdin, input) {
                    pipe.write_all(bytes)
                        .await
                        .map_err(|_| ErrorCode::ProcessFailed)?;
                }
                Ok(())
            },
            read_stdout(stdout, cap),
            read_stderr(stderr, 256 * 1024),
            async { child.wait().await.map_err(|_| ErrorCode::ProcessFailed) }
        )
    };
    let result = tokio::select! {
        biased;
        _ = cancelled => Err(ErrorCode::ProcessCancelled),
        r = tokio::time::timeout(deadline, work) => r.unwrap_or(Err(ErrorCode::ProcessTimeout)),
    };
    match result {
        Ok(((), stdout, (stderr, stderr_truncated), status)) => {
            group.armed = false;
            Ok(Finished {
                success: status.success(),
                output: Output {
                    stdout,
                    stderr,
                    stderr_truncated,
                },
            })
        }
        Err(e) => {
            #[cfg(unix)]
            if pid != 0 {
                unsafe {
                    kill(-(pid as i32), 9);
                }
            }
            let _ = child.start_kill();
            child.wait().await.map_err(|_| ErrorCode::ProcessFailed)?;
            group.armed = false;
            Err(e)
        }
    }
}
// Last-resort safety if the supervisor task itself is terminated with its runtime.
// Normal caller cancellation leaves it alive to kill AND explicitly reap.
struct ProcessGroup {
    pid: u32,
    armed: bool,
}
impl Drop for ProcessGroup {
    fn drop(&mut self) {
        if self.armed && self.pid != 0 {
            #[cfg(unix)]
            unsafe {
                kill(-(self.pid as i32), 9);
            }
        }
    }
}
#[cfg(unix)]
unsafe extern "C" {
    fn kill(pid: i32, signal: i32) -> i32;
}
async fn read_stdout(mut r: impl AsyncRead + Unpin, cap: usize) -> Result<Vec<u8>, ErrorCode> {
    let mut bytes = Vec::new();
    let mut buf = [0; 8192];
    loop {
        let n = r
            .read(&mut buf)
            .await
            .map_err(|_| ErrorCode::ProcessFailed)?;
        if n == 0 {
            break;
        }
        if n > cap.saturating_sub(bytes.len()) {
            return Err(ErrorCode::OutputLimit);
        }
        bytes.extend_from_slice(&buf[..n]);
    }
    Ok(bytes)
}
async fn read_stderr(
    mut r: impl AsyncRead + Unpin,
    cap: usize,
) -> Result<(Vec<u8>, bool), ErrorCode> {
    let mut bytes = Vec::new();
    let mut truncated = false;
    let mut buf = [0; 8192];
    loop {
        let n = r
            .read(&mut buf)
            .await
            .map_err(|_| ErrorCode::ProcessFailed)?;
        if n == 0 {
            break;
        }
        let keep = n.min(cap.saturating_sub(bytes.len()));
        truncated |= keep != n;
        bytes.extend_from_slice(&buf[..keep]);
    }
    Ok((bytes, truncated))
}
