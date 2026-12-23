//! # A note of what went wrong
//!
//! A Rust program that meets a broken assumption *panics*: it prints a message to the
//! terminal and stops. A player who started the game with a double click has no terminal and
//! sees it vanish. [`install`] therefore adds a **panic hook**, a function the standard
//! library calls first, that writes the same message and the calls that led to it into
//! `crash.log` in the user data folder.

use std::path::{Path, PathBuf};

/// The file, in the user data folder.
pub const FILE: &str = "crash.log";

/// Writes every panic from now on to `dir`/`crash.log`, as well as to the terminal.
pub fn install(dir: PathBuf) {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        before(info);
        let trace = std::backtrace::Backtrace::force_capture();
        // (Nothing can be done about a failure here: the program is already stopping.)
        if let Ok(path) = write(&dir, &format!("{info}\n\n{trace}")) {
            eprintln!("written to {}", path.display());
        }
    }));
}

/// Writes one report, in place of the last one.
fn write(dir: &Path, what: &str) -> std::io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let path = dir.join(FILE);
    let seconds = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let version = env!("CARGO_PKG_VERSION");
    std::fs::write(&path, format!("OpenInterceptor {version}, Unix time {seconds}\n{what}\n"))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_report_replaces_the_last_one() {
        let dir = std::env::temp_dir().join(format!("oi-crash-{}", std::process::id()));
        super::write(&dir, "first").unwrap();
        let path = super::write(&dir, "second").unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(text.starts_with("OpenInterceptor ") && text.contains("second") && !text.contains("first"));
    }
}
