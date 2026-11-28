//! Reading the user's own library, read-only, one page at a time, with a deadline.
//!
//! /usr/bin/sqlite3 is run as a child with -readonly and one select. This program never writes
//! the library and never opens it with a writable flag.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The default name of the book `page` reads when POLICY_BOOK / POLICY_ENGINE_BOOK is unset.
/// Set it (or the environment variable) to whatever your own library.db calls the book.
pub const DEFAULT_BOOK: &str = "Management Series";

/// The path to the user's own library.db. Resolution order:
///   1. POLICY_LIBRARY   (the public setting)
///   2. POLICY_ENGINE_DB (the historical name, still accepted)
///   3. ./library.db     (relative to the working directory; there is no private default)
pub fn library_path() -> PathBuf {
    for key in ["POLICY_LIBRARY", "POLICY_ENGINE_DB"] {
        if let Ok(p) = std::env::var(key) {
            if !p.is_empty() {
                return PathBuf::from(p);
            }
        }
    }
    PathBuf::from("library.db")
}

pub fn book_name() -> String {
    for key in ["POLICY_BOOK", "POLICY_ENGINE_BOOK"] {
        if let Ok(b) = std::env::var(key) {
            if !b.is_empty() {
                return b;
            }
        }
    }
    DEFAULT_BOOK.to_string()
}

/// One select, read-only, killed at its deadline. The answer is the program's stdout.
pub fn query(db: &Path, sql: &str, timeout: Duration) -> Result<String, String> {
    run(db, sql, timeout, false)
}

/// The same, as one JSON array of row objects (`sqlite3 -json`). Used by the quote gate, which
/// reads a whole book and needs the rows split for it: a page's text has line breaks of its own.
pub fn query_json(db: &Path, sql: &str, timeout: Duration) -> Result<String, String> {
    run(db, sql, timeout, true)
}

fn run(db: &Path, sql: &str, timeout: Duration, as_json: bool) -> Result<String, String> {
    let mut command = Command::new("/usr/bin/sqlite3");
    command.arg("-readonly");
    if as_json {
        command.arg("-json");
    }
    let mut child = command
        .arg(db)
        .arg(sql)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("could not start sqlite3: {}", e))?;
    // The pipes are read WHILE the child runs. A whole book is megabytes: read after it exits, the
    // pipe fills, the child blocks on its own output and the deadline kills a query that was fine.
    let mut out_pipe = child.stdout.take();
    let mut err_pipe = child.stderr.take();
    let out_reader = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(p) = out_pipe.as_mut() {
            let _ = p.read_to_string(&mut s);
        }
        s
    });
    let err_reader = std::thread::spawn(move || {
        let mut s = String::new();
        if let Some(p) = err_pipe.as_mut() {
            let _ = p.read_to_string(&mut s);
        }
        s
    });
    let deadline = Instant::now() + timeout;
    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    timed_out = true;
                    break None;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(_) => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    let out = out_reader.join().unwrap_or_default();
    let err = err_reader.join().unwrap_or_default();
    if timed_out {
        return Err("the library did not answer in time".to_string());
    }
    match status {
        Some(st) if st.success() => Ok(out),
        Some(_) => Err(format!("sqlite3 said: {}", err.trim())),
        None => Err("the library could not be watched".to_string()),
    }
}

/// The text of one library page (the library's own page number, not the printed one).
pub fn page_text(db: &Path, book: &str, page: i64) -> Result<String, String> {
    let book_sql = book.replace('\'', "''");
    let sql = format!(
        "select content from lib where book='{}' and page={} limit 1;",
        book_sql, page
    );
    let text = query(db, &sql, Duration::from_secs(10))?;
    if text.trim().is_empty() {
        return Err(format!("the library holds no page {} of {}", page, book));
    }
    Ok(text)
}

/// A page found by the printed number at the top of the library text, for the pages no card covers.
pub fn page_by_printed(db: &Path, book: &str, printed: i64) -> Result<(i64, String), String> {
    let book_sql = book.replace('\'', "''");
    let sql = format!(
        "select page, content from lib where book='{}' and (content='{}' or content like '{}' || char(10) || '%') limit 1;",
        book_sql, printed, printed
    );
    let text = query(db, &sql, Duration::from_secs(20))?;
    let mut lines = text.lines();
    let first = lines.next().unwrap_or("").trim();
    let page: i64 = first
        .parse()
        .map_err(|_| format!("no page of {} begins with the printed number {}", book, printed))?;
    Ok((page, text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_library_is_an_err_not_a_panic() {
        let p = std::env::temp_dir().join("no-such-library-policy-engine.db");
        let _ = std::fs::remove_file(&p);
        assert!(page_text(&p, DEFAULT_BOOK, 415).is_err());
    }
}
