//! Conversion engine, no UI: unpacks the embedded ps2fpkg, runs it and delivers the `.pkg`.

use std::ffi::OsString;
use std::fs;
use std::io::{BufRead, BufReader, Read};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use crate::art::Slot;

/// The converter built from this repository (see `build.rs`).
static CONVERTER: &[u8] = include_bytes!(env!("PS2FPKG_EXE_PATH"));
pub const EXTENSIONS: [&str; 5] = ["iso", "chd", "7z", "zip", "rar"];
pub const TITLE_MAX: usize = 127;
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const LINE_MAX: u64 = 4096;

#[derive(Clone, Default)]
pub struct Request {
    pub input: PathBuf,
    pub output: PathBuf,
    pub title: String,
    pub rogue: bool,
    pub native_resolution: bool,
    pub auto_art: bool,
    /// Already resized pictures, at most one per slot.
    pub images: Vec<(Slot, Arc<image::RgbImage>)>,
    /// `None` uses the embedded converter.
    pub external_converter: Option<PathBuf>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    Preparing = 1,
    Reading = 2,
    Building = 3,
    Validating = 4,
}

impl Stage {
    pub const TOTAL: u8 = 4;

    fn from_line(line: &str) -> Option<Stage> {
        const READING: [&str; 3] = ["Extracting ISO", "Decompressing CHD", "Disc image:"];
        if READING.iter().any(|start| line.starts_with(start)) {
            Some(Stage::Reading)
        } else if line.starts_with("Building fpkg") {
            Some(Stage::Building)
        } else if line.starts_with("Validating") {
            Some(Stage::Validating)
        } else {
            None
        }
    }
}

pub enum Progress {
    Line(String),
    Stage(Stage),
}

/// What went wrong; the UI owns the wording in each language.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Failure {
    Format,
    GameMissing,
    NoOutput,
    TitleTooLong,
    ConverterMissing,
    NoSerial,
    NoIso,
    NoPackage,
    BadImage,
    OldConverter,
    Stopped,
    ConverterFailed,
    InputPath,
    OutputPath,
    CreateOutput,
    TempDir,
    OutputAccess,
    Extract,
    Start,
    Wait,
    ReadResult,
    Move,
    PrepareImages,
}

#[derive(Debug, PartialEq)]
pub enum Error {
    Cancelled,
    /// The second field is untranslated detail (from Windows or from the converter).
    Failed(Failure, Option<String>),
}

fn io(failure: Failure) -> impl Fn(std::io::Error) -> Error {
    move |e| Error::Failed(failure, Some(e.to_string()))
}

fn fail(failure: Failure) -> Result<(), Error> {
    Err(Error::Failed(failure, None))
}

pub fn accepted_extension(file: &Path) -> bool {
    file.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSIONS.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

fn validate(r: &Request) -> Result<(), Error> {
    if !r.input.is_file() {
        return fail(Failure::GameMissing);
    }
    if !accepted_extension(&r.input) {
        return fail(Failure::Format);
    }
    if r.output.as_os_str().is_empty() {
        return fail(Failure::NoOutput);
    }
    if r.title.chars().count() > TITLE_MAX {
        return fail(Failure::TitleTooLong);
    }
    if r.external_converter.as_ref().is_some_and(|c| !c.is_file()) {
        return fail(Failure::ConverterMissing);
    }
    Ok(())
}

/// Arguments go straight to the process (no shell, so no command injection).
fn arguments(r: &Request, input: &Path, output: &Path, work: &Path) -> Vec<OsString> {
    let mut a: Vec<OsString> = vec![input.into(), "-o".into(), output.into()];
    let title = r.title.trim();
    if !title.is_empty() {
        a.extend(["-t".into(), title.into()]);
    }
    if r.rogue {
        a.extend(["-e".into(), "Rogue v1".into()]);
    }
    if r.native_resolution {
        a.extend(["-u".into(), "1x1".into()]);
    }
    if r.auto_art {
        a.push("--auto-art".into());
    }
    for (slot, _) in &r.images {
        a.extend([slot.flag().into(), work.join(slot.file_name()).into()]);
    }
    a
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn MultiByteToWideChar(
        page: u32,
        flags: u32,
        source: *const u8,
        len: i32,
        target: *mut u16,
        capacity: i32,
    ) -> i32;
}

/// With redirected output .NET writes in the OEM code page, not necessarily UTF-8.
fn decode(bytes: &[u8]) -> String {
    const CP_OEMCP: u32 = 1;
    if let Ok(text) = std::str::from_utf8(bytes) {
        return text.to_string();
    }
    let len = i32::try_from(bytes.len()).unwrap_or(0);
    let mut wide = vec![0u16; bytes.len()];
    // SAFETY: source and target have exactly the sizes passed; one byte never
    // produces more than one UTF-16 unit in an OEM code page.
    let n =
        unsafe { MultiByteToWideChar(CP_OEMCP, 0, bytes.as_ptr(), len, wide.as_mut_ptr(), len) };
    if n <= 0 {
        return String::from_utf8_lossy(bytes).into_owned();
    }
    String::from_utf16_lossy(&wide[..n as usize])
}

fn classify(message: &str) -> Error {
    let failure = if message.starts_with("could not detect a PS2 boot serial") {
        Failure::NoSerial
    } else if message.starts_with("no .iso found inside") {
        Failure::NoIso
    } else if message.starts_with("unknown option: --loading") {
        Failure::OldConverter
    } else {
        return Error::Failed(Failure::ConverterFailed, Some(message.to_string()));
    };
    Error::Failed(failure, None)
}

fn strip_ansi(line: &str) -> String {
    let mut clean = String::with_capacity(line.len());
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            chars.by_ref().find(|c| c.is_ascii_alphabetic());
        } else if c != '\r' && c != '\n' {
            clean.push(c);
        }
    }
    clean
}

/// Never overwrites a package that is already in the destination.
fn free_name(folder: &Path, name: &Path) -> PathBuf {
    let stem = name.file_stem().unwrap_or_default().to_string_lossy();
    let mut target = folder.join(name);
    let mut n = 2;
    while target.exists() {
        target = folder.join(format!("{stem} ({n}).pkg"));
        n += 1;
    }
    target
}

fn read_lines(source: impl Read + Send + 'static, tx: mpsc::Sender<String>) {
    thread::spawn(move || {
        let mut reader = BufReader::new(source);
        let mut bytes = Vec::new();
        loop {
            bytes.clear();
            match reader.by_ref().take(LINE_MAX).read_until(b'\n', &mut bytes) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    if tx.send(strip_ansi(&decode(&bytes))).is_err() {
                        break;
                    }
                }
            }
        }
    });
}

pub fn convert(
    r: &Request,
    cancel: &AtomicBool,
    mut report: impl FnMut(Progress),
) -> Result<PathBuf, Error> {
    validate(r)?;
    report(Progress::Stage(Stage::Preparing));
    let input = std::path::absolute(&r.input).map_err(io(Failure::InputPath))?;
    let output = std::path::absolute(&r.output).map_err(io(Failure::OutputPath))?;
    fs::create_dir_all(&output).map_err(io(Failure::CreateOutput))?;

    // Everything temporary (including what ps2fpkg creates) lives in these two
    // folders, removed on return: cancelling or failing leaves nothing behind.
    let work = tempfile::Builder::new()
        .prefix("ps2fpkg-gui-")
        .tempdir()
        .map_err(io(Failure::TempDir))?;
    let partial = tempfile::Builder::new()
        .prefix(".partial-")
        .tempdir_in(&output)
        .map_err(io(Failure::OutputAccess))?;

    for (slot, picture) in &r.images {
        picture
            .save(work.path().join(slot.file_name()))
            .map_err(|e| Error::Failed(Failure::PrepareImages, Some(e.to_string())))?;
    }

    let exe = match &r.external_converter {
        Some(external) => external.clone(),
        None => {
            let exe = work.path().join("ps2fpkg.exe");
            fs::write(&exe, CONVERTER).map_err(io(Failure::Extract))?;
            exe
        }
    };

    let mut child = Command::new(&exe)
        .args(arguments(r, &input, partial.path(), work.path()))
        .current_dir(work.path())
        .env("TEMP", work.path())
        .env("TMP", work.path())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(io(Failure::Start))?;

    let (tx, rx) = mpsc::channel();
    read_lines(child.stdout.take().expect("piped stdout"), tx.clone());
    read_lines(child.stderr.take().expect("piped stderr"), tx);

    let mut last_error = None;
    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Error::Cancelled);
        }
        match rx.recv_timeout(Duration::from_millis(100)) {
            Ok(line) => {
                if let Some(message) = line.strip_prefix("ERROR: ") {
                    last_error = Some(classify(message));
                }
                if let Some(stage) = Stage::from_line(&line) {
                    report(Progress::Stage(stage));
                }
                if !line.trim().is_empty() {
                    report(Progress::Line(line));
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }

    let status = child.wait().map_err(io(Failure::Wait))?;
    if !status.success() {
        return Err(last_error
            .unwrap_or_else(|| Error::Failed(Failure::ConverterFailed, Some(status.to_string()))));
    }

    let package = fs::read_dir(partial.path())
        .map_err(io(Failure::ReadResult))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .find(|p| p.extension().is_some_and(|e| e == "pkg"))
        .ok_or(Error::Failed(Failure::NoPackage, None))?;
    let target = free_name(
        &output,
        Path::new(package.file_name().expect("a file has a name")),
    );
    fs::rename(&package, &target).map_err(io(Failure::Move))?;
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_iso(folder: &Path, content: &[u8]) -> PathBuf {
        let iso = folder.join("test game (BR).iso");
        let mut bytes = vec![0u8; 2 * 1024 * 1024];
        bytes[0x8000..0x8000 + content.len()].copy_from_slice(content);
        fs::write(&iso, bytes).unwrap();
        iso
    }

    fn request(input: PathBuf, output: &Path) -> Request {
        Request {
            input,
            output: output.into(),
            ..Request::default()
        }
    }

    fn entries(folder: &Path) -> Vec<String> {
        fs::read_dir(folder)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect()
    }

    fn failure(result: Result<(), Error>) -> Failure {
        match result {
            Err(Error::Failed(f, _)) => f,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn builds_arguments_without_interpreting_special_characters() {
        let picture = Arc::new(image::RgbImage::new(1, 1));
        let r = Request {
            title: "  Game \" & del *  ".into(),
            rogue: true,
            native_resolution: true,
            auto_art: true,
            images: Slot::ALL.map(|s| (s, picture.clone())).to_vec(),
            ..Request::default()
        };
        let a = arguments(
            &r,
            Path::new(r"C:\a b\x.iso"),
            Path::new(r"C:\s"),
            Path::new(r"C:\w"),
        );
        let expected = [
            r"C:\a b\x.iso",
            "-o",
            r"C:\s",
            "-t",
            "Game \" & del *",
            "-e",
            "Rogue v1",
            "-u",
            "1x1",
            "--auto-art",
            "--icon",
            r"C:\w\icon0.png",
            "--bg",
            r"C:\w\pic1.png",
            "--loading",
            r"C:\w\pic0.png",
        ];
        assert_eq!(a, expected.map(OsString::from));
    }

    #[test]
    fn default_request_adds_no_options() {
        let a = arguments(
            &Request::default(),
            Path::new("a.iso"),
            Path::new("s"),
            Path::new("w"),
        );
        assert_eq!(a.len(), 3);
    }

    #[test]
    fn rejects_invalid_requests() {
        let folder = tempfile::tempdir().unwrap();
        let text = folder.path().join("a.txt");
        fs::write(&text, "x").unwrap();
        let iso = fake_iso(folder.path(), b"x");
        let missing = folder.path().join("missing.iso");
        assert_eq!(
            failure(validate(&request(missing, folder.path()))),
            Failure::GameMissing
        );
        assert_eq!(
            failure(validate(&request(text, folder.path()))),
            Failure::Format
        );
        assert_eq!(
            failure(validate(&request(iso.clone(), Path::new("")))),
            Failure::NoOutput
        );
        let mut long = request(iso, folder.path());
        long.title = "a".repeat(TITLE_MAX + 1);
        assert_eq!(failure(validate(&long)), Failure::TitleTooLong);
        assert!(accepted_extension(Path::new("GAME.ISO")));
    }

    #[test]
    fn reads_converter_output() {
        assert_eq!(strip_ansi("\u{1b}[1;31mERROR:\u{1b}[0m x\r\n"), "ERROR: x");
        assert_eq!(
            Stage::from_line("Building fpkg (streaming)"),
            Some(Stage::Building)
        );
        assert_eq!(Stage::from_line("anything"), None);
        assert_eq!(
            classify("unknown option: --loading"),
            Error::Failed(Failure::OldConverter, None)
        );
    }

    #[test]
    fn never_overwrites_a_package() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("A.pkg"), "1").unwrap();
        assert_eq!(
            free_name(folder.path(), Path::new("A.pkg")),
            folder.path().join("A (2).pkg")
        );
    }

    // The tests below run the embedded converter for real, on a synthetic ISO.
    // They need the emulator assets (otherwise the converter downloads ~109 MB):
    //   cargo test --release -- --ignored

    #[test]
    #[ignore = "runs the real converter"]
    fn converts_end_to_end_with_custom_images() {
        let input = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        let iso = fake_iso(input.path(), b"BOOT2 = cdrom0:\\SLUS_999.99;1");
        let mut r = request(iso, output.path());
        r.title = "Synthetic Test é".into();
        r.images = Slot::ALL
            .map(|s| {
                let (w, h) = s.size();
                (s, Arc::new(image::RgbImage::new(w, h)))
            })
            .to_vec();
        let mut stages = vec![];
        let mut log = String::new();
        let no = AtomicBool::new(false);
        let mut run = || {
            convert(&r, &no, |p| match p {
                Progress::Stage(s) => stages.push(s),
                Progress::Line(l) => {
                    log.push_str(&l);
                    log.push('\n');
                }
            })
        };
        let first = run().unwrap();
        let second = run().unwrap();
        assert!(fs::metadata(&first).unwrap().len() > 2 * 1024 * 1024);
        assert_ne!(first, second);
        assert!(log.contains("Synthetic Test é"), "broken accents: {log}");
        for applied in [
            "Custom icon applied",
            "Custom background applied",
            "Custom loading image applied",
        ] {
            assert!(log.contains(applied), "{applied} missing: {log}");
        }
        assert_eq!(entries(output.path()).len(), 2, "temporary files left over");
        assert!(stages.contains(&Stage::Building) && stages.contains(&Stage::Validating));
    }

    #[test]
    #[ignore = "runs the real converter"]
    fn disc_without_serial_fails_cleanly() {
        let input = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        let r = request(fake_iso(input.path(), b"nothing here"), output.path());
        let result = convert(&r, &AtomicBool::new(false), |_| {});
        assert_eq!(result, Err(Error::Failed(Failure::NoSerial, None)));
        assert!(entries(output.path()).is_empty());
    }

    #[test]
    #[ignore = "runs the real converter"]
    fn cancel_stops_and_leaves_nothing() {
        let input = tempfile::tempdir().unwrap();
        let output = tempfile::tempdir().unwrap();
        let r = request(
            fake_iso(input.path(), b"BOOT2 = cdrom0:\\SLUS_999.99;1"),
            output.path(),
        );
        let result = convert(&r, &AtomicBool::new(true), |_| {});
        assert_eq!(result, Err(Error::Cancelled));
        assert!(entries(output.path()).is_empty());
    }
}
