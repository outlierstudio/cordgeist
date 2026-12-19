//! Local OCR via the system Tesseract binary. Runtime-detected only: Cordgeist
//! never downloads or shells out to a cloud service. Absence degrades to
//! `OcrUnavailable`, never to a fabricated result.
use crate::{
    api::*,
    backend::{Cancel, Ocr, Word},
};
use std::{path::PathBuf, time::Duration};

/// Resolve the tesseract executable: `CORDGEIST_TESSERACT` (absolute file) or PATH.
pub fn configured_tesseract() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("CORDGEIST_TESSERACT") {
        let path = PathBuf::from(path);
        return (path.is_absolute() && path.is_file()).then_some(path);
    }
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join("tesseract");
        if candidate.is_absolute() && candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn valid_language(language: &str) -> bool {
    !language.is_empty()
        && language.len() <= 32
        && language
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

pub struct Tesseract {
    executable: PathBuf,
    languages: Vec<String>,
}

impl Tesseract {
    /// Detect the binary and its compiled-in languages. Fails closed: a
    /// tesseract that cannot list languages is treated as unavailable.
    pub fn new(executable: PathBuf) -> Result<Self, ErrorCode> {
        let output = run(
            &executable,
            &["--list-langs"],
            None,
            64 * 1024,
            2000,
            &Cancel::default(),
        )?;
        let text = std::str::from_utf8(&output).map_err(|_| ErrorCode::OcrUnavailable)?;
        let languages: Vec<String> = text
            .lines()
            .skip(1) // "List of available languages in ..." header line
            .map(str::trim)
            .filter(|line| valid_language(line))
            .take(64)
            .map(str::to_owned)
            .collect();
        if languages.is_empty() {
            return Err(ErrorCode::OcrUnavailable);
        }
        Ok(Self {
            executable,
            languages,
        })
    }
    pub fn languages(&self) -> &[String] {
        &self.languages
    }
}

/// Detect and probe tesseract, or None when unavailable.
pub fn detect() -> Option<(Tesseract, Vec<String>)> {
    let path = configured_tesseract()?;
    let tesseract = Tesseract::new(path).ok()?;
    let languages = tesseract.languages.clone();
    Some((tesseract, languages))
}

/// Parse `tesseract ... tsv` output. Only level-5 (word) rows produce words;
/// coordinates are pixels in the PNG that was fed on stdin.
fn parse_tsv(bytes: &[u8]) -> Result<Vec<Word>, ErrorCode> {
    let text = std::str::from_utf8(bytes).map_err(|_| ErrorCode::OcrUnavailable)?;
    let mut words = Vec::new();
    for line in text.lines().skip(1) {
        let fields: Vec<&str> = line.splitn(12, '\t').collect();
        if fields.len() < 12 {
            continue;
        }
        let level: u32 = fields[0].parse().unwrap_or(0);
        let left: f64 = fields[6].parse().unwrap_or(-1.);
        let top: f64 = fields[7].parse().unwrap_or(-1.);
        let width: u32 = fields[8].parse().unwrap_or(0);
        let height: u32 = fields[9].parse().unwrap_or(0);
        let conf: f64 = fields[10].parse().unwrap_or(-1.);
        let word = fields[11].trim();
        if level == 5 && conf >= 0. && left >= 0. && top >= 0. && !word.is_empty() {
            words.push(Word {
                text: word.to_owned(),
                confidence: (conf / 100.) as f32,
                origin: Point { x: left, y: top },
                size: Size { width, height },
            });
            if words.len() >= 4096 {
                return Err(ErrorCode::OutputLimit);
            }
        }
    }
    Ok(words)
}

fn run(
    path: &std::path::Path,
    args: &[&str],
    input: Option<&[u8]>,
    cap: usize,
    deadline_ms: u64,
    cancel: &Cancel,
) -> Result<Vec<u8>, ErrorCode> {
    if cancel.cancelled() {
        return Err(ErrorCode::ProcessCancelled);
    }
    if deadline_ms == 0 {
        return Err(ErrorCode::ProcessTimeout);
    }
    let mut command = tokio::process::Command::new(path);
    command.env_clear().env("PATH", "/usr/bin:/bin").args(args);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| ErrorCode::OcrUnavailable)?;
    let result = runtime.block_on(crate::subprocess::run(
        command,
        input,
        cap,
        Duration::from_millis(deadline_ms.min(10000)),
        async {
            while !cancel.cancelled() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        },
    ))?;
    if !result.success {
        return Err(ErrorCode::OcrUnavailable);
    }
    Ok(result.output.stdout)
}

impl Ocr for Tesseract {
    fn recognize(
        &mut self,
        png: Vec<u8>,
        language: String,
        deadline_ms: u64,
        cancel: &Cancel,
    ) -> Result<Vec<Word>, ErrorCode> {
        let language = if language.is_empty() {
            "eng".to_owned()
        } else {
            language
        };
        if !valid_language(&language) || !self.languages.iter().any(|l| l == &language) {
            return Err(ErrorCode::InvalidRequest);
        }
        let bytes = run(
            &self.executable,
            &["stdin", "stdout", "-l", &language, "tsv"],
            Some(&png),
            8 * 1024 * 1024,
            deadline_ms,
            cancel,
        )?;
        parse_tsv(&bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fake_ocr_limits_output_and_times_out_blocked_stdin() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let executable = dir.path().join("fake-ocr");
        for (script, expected, budget) in [
            (
                "exec head -c 8388609 /dev/zero",
                ErrorCode::OutputLimit,
                3000,
            ),
            ("exec sleep 2", ErrorCode::ProcessTimeout, 100),
        ] {
            std::fs::write(&executable, format!("#!/bin/sh\n{script}\n")).unwrap();
            std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o700)).unwrap();
            let mut ocr = Tesseract {
                executable: executable.clone(),
                languages: vec!["eng".into()],
            };
            let start = std::time::Instant::now();
            let result = ocr.recognize(
                vec![0; if budget == 100 { 1 << 20 } else { 0 }],
                "eng".into(),
                budget,
                &Cancel::default(),
            );
            assert_eq!(result.err(), Some(expected));
            assert!(start.elapsed() < Duration::from_millis(budget + 1000));
        }
    }

    #[test]
    fn installed_tesseract_reads_simple_png_when_available() {
        let Some(path) = configured_tesseract() else {
            return;
        };
        let mut ocr = Tesseract::new(path).unwrap();
        let words = ocr
            .recognize(
                include_bytes!("../tests/fixtures/ocr-hello.png").to_vec(),
                "eng".into(),
                5_000,
                &Cancel::default(),
            )
            .unwrap();
        assert!(words.iter().any(|word| word.text == "HELLO"));
    }
}
