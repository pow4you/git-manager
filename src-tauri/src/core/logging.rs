//! The app's log: leveled records written to rotating files in the app's config folder.
//!
//! Every module logs through the [`log`] crate macros (`log::info!`, `log::debug!`, …). This
//! module installs the one logger that receives them:
//!
//! - **Where**: `<config dir>/logs/git-manager.log` for the app, and `git-manager-queue.log`
//!   for the queue runner that Windows Task Scheduler starts while the app is closed (separate
//!   files, so two processes never rotate the same file). The config dir is the one shown in
//!   Settings › About.
//! - **Rotation**: a file that would grow past [`MAX_FILE_BYTES`] is renamed to `.1.log`, the
//!   older ones move up to `.2.log` … and the oldest beyond [`KEEP_FILES`] is deleted.
//! - **Levels**: `error` (failures the user sees, panics), `warn` (something went wrong but the
//!   app carried on), `info` (app start, settings, operations that change a repository),
//!   `debug` (every git invocation with its duration and exit code, every IPC command), and
//!   `trace` (git output). The level comes from the `GIT_MANAGER_LOG` environment variable when
//!   set, else from the `logLevel` setting; see [`set_level`]. Other crates log at `warn` and
//!   above only, unless the app's level is lower.
//! - **Panics**: [`install_panic_hook`] logs every panic, with its location and a backtrace,
//!   before the default hook runs. Release builds abort on panic, so this is the only trace one
//!   leaves.
//! - **Secrets**: callers mask credentials with [`crate::core::redact`] before logging; the git
//!   wrapper does this for every command line and output it logs.
//!
//! Debug builds also echo every record to stderr.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use log::{Level, LevelFilter, Log, Metadata, Record};

/// A log file is rotated before it grows past this many bytes.
pub const MAX_FILE_BYTES: u64 = 5 * 1024 * 1024;

/// How many rotated files are kept next to the current one.
pub const KEEP_FILES: usize = 4;

/// The environment variable that overrides the `logLevel` setting (`error` … `trace`).
pub const LEVEL_ENV: &str = "GIT_MANAGER_LOG";

/// The level used when neither the environment nor the settings name one.
pub const DEFAULT_LEVEL: LevelFilter = if cfg!(debug_assertions) {
    LevelFilter::Debug
} else {
    LevelFilter::Info
};

/// Records from targets outside this crate pass only up to this level (unless the app's own
/// level is stricter), so that webview and runtime chatter does not drown the app's records.
const OTHER_CRATES_MAX: LevelFilter = LevelFilter::Warn;

/// Which process writes the log, which picks the file name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Process {
    /// The desktop app.
    App,
    /// The headless queue runner (`--run-queue`).
    Queue,
}

impl Process {
    /// The log file name without `.log`.
    fn file_stem(self) -> &'static str {
        match self {
            Process::App => "git-manager",
            Process::Queue => "git-manager-queue",
        }
    }
}

/// The open log file and how many bytes it holds.
struct Sink {
    /// The log folder.
    dir: PathBuf,
    /// The file name without `.log`.
    stem: &'static str,
    /// The current file; None when it could not be opened.
    file: Option<File>,
    /// Bytes in the current file.
    size: u64,
}

impl Sink {
    /// The path of file `n`: 0 is the current one, 1 the newest rotated one.
    fn path(&self, n: usize) -> PathBuf {
        if n == 0 {
            self.dir.join(format!("{}.log", self.stem))
        } else {
            self.dir.join(format!("{}.{n}.log", self.stem))
        }
    }

    /// Open (or create) the current file for appending.
    fn open(&mut self) {
        let path = self.path(0);
        self.file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .ok();
        self.size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    }

    /// Shift `.log` → `.1.log` → `.2.log` …, dropping the oldest, and start a new file.
    fn rotate(&mut self) {
        self.file = None;
        let _ = fs::remove_file(self.path(KEEP_FILES));
        for n in (0..KEEP_FILES).rev() {
            let _ = fs::rename(self.path(n), self.path(n + 1));
        }
        self.open();
    }

    /// Append a line, rotating first if it would push the file past [`MAX_FILE_BYTES`].
    fn write(&mut self, line: &str) {
        if self.size > 0 && self.size + line.len() as u64 > MAX_FILE_BYTES {
            self.rotate();
        }
        if let Some(f) = self.file.as_mut()
            && f.write_all(line.as_bytes()).is_ok()
        {
            self.size += line.len() as u64;
        }
    }
}

/// The global logger: filters by level and writes formatted lines to the [`Sink`].
struct FileLogger {
    /// Where records go; None without a config dir.
    sink: Mutex<Option<Sink>>,
    /// Also print records to stderr (debug builds).
    echo: bool,
}

impl FileLogger {
    /// Records of this crate pass at any level; other crates' only up to `warn`.
    fn allows(&self, metadata: &Metadata) -> bool {
        let own = metadata.target().starts_with(env!("CARGO_CRATE_NAME"));
        own || metadata.level() <= OTHER_CRATES_MAX.min(log::max_level())
    }
}

impl Log for FileLogger {
    fn enabled(&self, metadata: &Metadata) -> bool {
        metadata.level() <= log::max_level() && self.allows(metadata)
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line = format_line(
            now_millis(),
            record.level(),
            std::thread::current().name().unwrap_or("?"),
            record.target(),
            &record.args().to_string(),
        );
        if self.echo {
            eprint!("{line}");
        }
        if let Ok(mut sink) = self.sink.lock()
            && let Some(sink) = sink.as_mut()
        {
            sink.write(&line);
        }
    }

    fn flush(&self) {
        if let Ok(mut sink) = self.sink.lock()
            && let Some(f) = sink.as_mut().and_then(|s| s.file.as_mut())
        {
            let _ = f.flush();
        }
    }
}

/// The installed logger.
static LOGGER: OnceLock<FileLogger> = OnceLock::new();

/// The folder the log files go to, given the app's config dir.
pub fn log_dir(config_dir: &Path) -> PathBuf {
    config_dir.join("logs")
}

/// Install the logger, writing to `<config_dir>/logs`. Safe to call more than once: later calls
/// only change the level. Without a config dir the logger still runs (stderr echo in debug
/// builds, nothing on disk), so log calls never fail.
pub fn init(config_dir: Option<&Path>, process: Process, setting: Option<&str>) {
    let sink = config_dir.and_then(|dir| {
        let dir = log_dir(dir);
        fs::create_dir_all(&dir).ok()?;
        let mut sink = Sink {
            dir,
            stem: process.file_stem(),
            file: None,
            size: 0,
        };
        sink.open();
        Some(sink)
    });
    let logger = LOGGER.get_or_init(|| FileLogger {
        sink: Mutex::new(sink),
        echo: cfg!(debug_assertions),
    });
    // Fails only when a logger is already installed, which is ours.
    let _ = log::set_logger(logger);
    set_level(setting);
    log::info!(
        "{} {} started ({:?}, {} {}), log level {}",
        env!("CARGO_PKG_NAME"),
        env!("CARGO_PKG_VERSION"),
        process,
        std::env::consts::OS,
        std::env::consts::ARCH,
        log::max_level()
    );
}

/// Apply a log level: the `GIT_MANAGER_LOG` environment variable wins, then `setting` (the
/// `logLevel` setting), then [`DEFAULT_LEVEL`]. Unknown names fall through to the next source.
pub fn set_level(setting: Option<&str>) {
    let level = std::env::var(LEVEL_ENV)
        .ok()
        .and_then(|v| parse_level(&v))
        .or_else(|| setting.and_then(parse_level))
        .unwrap_or(DEFAULT_LEVEL);
    let before = log::max_level();
    log::set_max_level(level);
    // The first call (from `init`) is reported by the start line instead.
    if before != LevelFilter::Off && before != level {
        log::info!("log level changed from {before} to {level}");
    }
}

/// Parse a level name (`off`, `error`, `warn`, `info`, `debug`, `trace`), any case.
pub fn parse_level(name: &str) -> Option<LevelFilter> {
    name.trim().parse().ok()
}

/// Log every panic (thread, location, message, backtrace) at `error`, write a crash file for a
/// report ([`crate::services::app::feedback::record_crash`]), then run the previous hook. Call once, after
/// [`init`].
pub fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        let message = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| (*s).to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "(no message)".into());
        let location = info
            .location()
            .map(|l| format!("{}:{}", l.file(), l.line()))
            .unwrap_or_else(|| "?".into());
        let backtrace = std::backtrace::Backtrace::force_capture().to_string();
        let name = thread.name().unwrap_or("?");
        log::error!(
            "panic on thread {name} at {location}: {}\n{backtrace}",
            crate::core::redact::secrets(&message),
        );
        log::logger().flush();
        // Kept for a report at the next start (release builds abort right after this hook).
        crate::services::app::feedback::record_crash(name, &location, &message, &backtrace);
        previous(info);
    }));
}

/// Milliseconds since the Unix epoch, now.
pub fn now_millis() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

/// One log line: `2026-12-14T13:09:27.123Z INFO  [thread] target: message\n`. Continuation
/// lines of a multi-line message are indented so each record stays easy to find.
fn format_line(millis: u128, level: Level, thread: &str, target: &str, message: &str) -> String {
    let message = message.trim_end().replace('\n', "\n    ");
    format!(
        "{} {level:<5} [{thread}] {target}: {message}\n",
        utc_timestamp(millis)
    )
}

/// Format milliseconds since the epoch as an ISO 8601 UTC timestamp.
pub fn utc_timestamp(millis: u128) -> String {
    let secs = (millis / 1000) as i64;
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{:03}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60,
        millis % 1000
    )
}

/// Days since 1970-01-01 to (year, month, day), after Howard Hinnant's `civil_from_days`.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_utc_timestamps() {
        assert_eq!(utc_timestamp(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(utc_timestamp(1_797_253_767_123), "2026-12-14T13:09:27.123Z");
        assert_eq!(utc_timestamp(951_782_400_000), "2000-02-29T00:00:00.000Z");
    }

    #[test]
    fn formats_lines_and_indents_continuations() {
        assert_eq!(
            format_line(0, Level::Warn, "main", "git_manager_lib::git", "a\nb\n"),
            "1970-01-01T00:00:00.000Z WARN  [main] git_manager_lib::git: a\n    b\n"
        );
    }

    #[test]
    fn parses_levels() {
        assert_eq!(parse_level("TRACE"), Some(LevelFilter::Trace));
        assert_eq!(parse_level(" info "), Some(LevelFilter::Info));
        assert_eq!(parse_level("loud"), None);
    }

    #[test]
    fn rotates_files_and_keeps_a_few() {
        let dir = std::env::temp_dir().join(format!("gm-log-test-{}", now_millis()));
        fs::create_dir_all(&dir).unwrap();
        let mut sink = Sink {
            dir: dir.clone(),
            stem: "t",
            file: None,
            size: 0,
        };
        sink.open();
        let line = "x".repeat(1024 * 1024) + "\n";
        for _ in 0..(5 * (KEEP_FILES + 3)) {
            sink.write(&line);
        }
        let mut names: Vec<String> = fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(names.len(), KEEP_FILES + 1, "{names:?}");
        assert!(names.contains(&"t.log".to_string()));
        assert!(fs::metadata(dir.join("t.log")).unwrap().len() <= MAX_FILE_BYTES);
        fs::remove_dir_all(&dir).unwrap();
    }
}
