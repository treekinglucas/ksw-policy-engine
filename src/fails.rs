//! What failed, said where it can be found and never on stdout.
//!
//! The programs that call this engine are read-only and must never answer a person with an
//! error string: a bad card, a missing library page or a panic goes in the log, and the caller
//! gets what was found, short and true. The log is <temp>/policy-engine-failed.log unless
//! POLICY_FAILED_LOG / POLICY_ENGINE_FAILED_LOG says otherwise (the tests use a folder of their
//! own). The temp default keeps a checkout clean; nothing is written next to the source.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;

pub fn log_path() -> PathBuf {
    for key in ["POLICY_FAILED_LOG", "POLICY_ENGINE_FAILED_LOG"] {
        if let Ok(p) = std::env::var(key) {
            if !p.is_empty() {
                return PathBuf::from(p);
            }
        }
    }
    std::env::temp_dir().join("policy-engine-failed.log")
}

pub fn clock() -> String {
    let out = std::process::Command::new("/bin/date")
        .env("TZ", "America/Chicago")
        .arg("+%d%b%y-%H%M CT")
        .output();
    match out {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).trim().to_string(),
        _ => "? CT".to_string(),
    }
}

/// One line: the clock, what kind of failure, the cause with its line breaks taken out.
pub fn note(kind: &str, cause: &str) {
    note_to(&log_path(), kind, cause);
}

/// The same line, into a named file. The tests use it so no two tests share a log.
pub fn note_to(path: &std::path::Path, kind: &str, cause: &str) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let cause: String = cause
        .chars()
        .map(|c| if c == '\n' || c == '\r' { ' ' } else { c })
        .take(600)
        .collect();
    let row = format!("{} | {} | {}\n", clock(), kind, cause);
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = f.write_all(row.as_bytes());
    }
}

/// Run one command and catch any panic inside it. The cause goes to the log; the caller gets 2.
/// The top of every command runs through here, so a panic is never a trace on a person's screen.
pub fn guarded<F: FnOnce() -> i32 + std::panic::UnwindSafe>(f: F) -> i32 {
    guarded_to(log_path(), f)
}

/// The same, into a named log, so a test never writes beside the real data.
pub fn guarded_to<P: AsRef<std::path::Path>, F: FnOnce() -> i32 + std::panic::UnwindSafe>(
    path: P,
    f: F,
) -> i32 {
    std::panic::catch_unwind(f).unwrap_or_else(|_| {
        note_to(path.as_ref(), "panic", "a panic reached the top of a command");
        eprintln!("policy-engine: it failed inside; the cause is in the log, not on this line");
        2
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_lands_in_the_file_without_newlines() {
        let dir = std::env::temp_dir().join(format!("pe-fails-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("failed.log");
        note_to(&path, "card", "line one\nline two");
        let text = std::fs::read_to_string(&path).expect("the log exists");
        assert!(text.contains("| card | line one line two"));
        assert_eq!(text.lines().count(), 1);
    }

    #[test]
    fn a_panic_inside_is_caught_and_answers_two() {
        let dir = std::env::temp_dir().join(format!("pe-guarded-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("failed.log");
        assert_eq!(guarded_to(&path, || -> i32 { panic!("a deliberate panic in a test") }), 2);
        assert_eq!(guarded_to(&path, || 0), 0);
        assert!(std::fs::read_to_string(&path).map(|t| t.contains("panic")).unwrap_or(false));
    }
}
