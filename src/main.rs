//! policy-engine — the Scientology policy engine.
//!
//!   policy-engine index                                  build the index of every card, quote-gated
//!   policy-engine find "<words>" [--n 5]                 the issues that best match
//!   policy-engine for "<post or action>"                 what policy governs it
//!   policy-engine check --who <name> --act "<what>"      each required step MET or OPEN
//!   policy-engine card <file|issue words>                the whole card
//!   policy-engine page <Vol> <printed page>              the whole printed page
//!   policy-engine page --book "<name or cite>" <page>    the same, in any book of the library
//!   policy-engine serve [--port 7717]                    a local HTTP door, 127.0.0.1 only
//!
//! Global settings, accepted before or after the command:
//!   --library <path>   the user's own library.db            (env POLICY_LIBRARY)
//!   --cards <path>     the folder of policy cards           (env POLICY_CARDS)
//!   --index <path>     the index file                       (env POLICY_INDEX)
//!   --book <name>      the book `page` reads by default      (env POLICY_BOOK)
//!
//! No model, no network, no AI. The cards are read, never written. Every quote printed is the
//! card's line with its printed page; everything of ours is labelled "(ours)".
//! Everything this program does is in lib.rs; this file is only the command line.

use policy_engine::answer;
use policy_engine::card;
use policy_engine::db;
use policy_engine::fails;
use policy_engine::gate;
use policy_engine::group;
use policy_engine::index;
use policy_engine::server;
use std::time::Instant;

fn main() {
    std::process::exit(fails::guarded(run));
}

/// Pull the global `--library/--cards/--index/--book <path>` pairs out of the arguments, set the
/// matching environment variable, and give back what is left for the subcommand.
fn take_global_flags(args: Vec<String>) -> Vec<String> {
    let mut rest: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let key = match args[i].as_str() {
            "--library" => Some("POLICY_LIBRARY"),
            "--cards" => Some("POLICY_CARDS"),
            "--index" => Some("POLICY_INDEX"),
            "--book" => Some("POLICY_BOOK"),
            _ => None,
        };
        if let Some(var) = key {
            if let Some(value) = args.get(i + 1) {
                std::env::set_var(var, value);
                i += 2;
                continue;
            }
        }
        rest.push(args[i].clone());
        i += 1;
    }
    rest
}

fn run() -> i32 {
    let args = take_global_flags(std::env::args().skip(1).collect());
    let first = match args.first() {
        Some(a) => a.as_str(),
        None => {
            usage();
            return 2;
        }
    };
    match first {
        "index" => cmd_index(),
        "find" => cmd_find(&args[1..]),
        "for" => cmd_for(&args[1..]),
        "check" => cmd_check(&args[1..]),
        "card" => cmd_card(&args[1..]),
        "page" => cmd_page(&args[1..]),
        "serve" => server::serve_cmd(&args[1..]),
        "-h" | "--help" | "help" => {
            usage();
            0
        }
        other => {
            eprintln!("policy-engine: no such command '{}'", other);
            usage();
            2
        }
    }
}

fn usage() {
    println!("policy-engine \u{2014} the Scientology policy engine (no model, no network, no AI)");
    println!("  policy-engine index");
    println!("  policy-engine find \"<words>\" [--n 5]");
    println!("  policy-engine for \"<post or action>\"");
    println!("  policy-engine check --who <name> --act \"<what was done>\"");
    println!("  policy-engine card <file|issue words>");
    println!("  policy-engine page <Vol> <printed page>");
    println!("  policy-engine page --book \"<library book or cite>\" <printed page>");
    println!("  policy-engine serve [--port 7717] [--bind 127.0.0.1]");
    println!();
    println!("settings (flags or environment):");
    println!("  --library <path>  / POLICY_LIBRARY   the user's own library.db (default ./library.db)");
    println!("  --cards <path>    / POLICY_CARDS     the policy cards (default ./cards)");
    println!("  --index <path>    / POLICY_INDEX     the index file (default ./index.tsv)");
    println!("  --book <name>     / POLICY_BOOK      the book `page` reads (default {})", db::DEFAULT_BOOK);
    println!("quote-not-found report: POLICY_NOT_INDEXED (default QUOTE-NOT-FOUND.md beside the index)");
    println!("joined keys: POLICY_JOINED (default joined-keys.txt beside the index)");
}

fn engine_or_exit() -> Option<index::Engine> {
    match index::Engine::open() {
        Ok(e) => Some(e),
        Err(cause) => {
            fails::note("engine", &cause);
            eprintln!("policy-engine: {}", cause);
            None
        }
    }
}

fn cmd_index() -> i32 {
    let dir = card::cards_dir();
    let path = index::index_path();
    let db_path = db::library_path();
    let t0 = Instant::now();
    let (text, kept, total, stats, left) = index::build_gated(&dir, &db_path);
    let built = t0.elapsed();
    if kept == 0 {
        fails::note("index", &format!("no card could be read from {}", dir.display()));
        eprintln!("policy-engine: no card could be read from {}", dir.display());
        return 2;
    }
    if let Err(cause) = index::write_file(&path, &text) {
        fails::note("index-write", &cause);
        eprintln!("policy-engine: {}", cause);
        return 2;
    }
    let report = gate::not_indexed_path(&path);
    if let Err(cause) = gate::write_not_indexed(&report, &dir, &stats, &left) {
        fails::note("not-indexed-write", &cause);
        eprintln!("policy-engine: {}", cause);
        return 2;
    }
    let t1 = Instant::now();
    let entries = index::read_file(&path).unwrap_or_default();
    let loaded = entries.len();
    let load_time = t1.elapsed();
    let reach = index::reach(&dir, &entries);
    let missing = total.saturating_sub(kept);
    println!(
        "policy-engine index \u{2014} {}/{} cards indexed \u{2014} {} reachable from the index \u{2014} {} ({} lines, {:.0} KB) \u{2014} built in {:.0} ms, loads in {:.0} ms",
        kept,
        total,
        loaded,
        path.display(),
        loaded,
        text.len() / 1024,
        built.as_secs_f64() * 1000.0,
        load_time.as_secs_f64() * 1000.0
    );
    println!(
        "quote gate \u{2014} {} book(s) read, {} quoted lines checked, {} marked \"quote not found\" (kept in the index), {} unreadable (kept in the index), {} lines found away from their stated page; report: {}",
        stats.books_gated,
        stats.quotes_checked,
        stats.cards_quote_not_found,
        stats.cards_unreadable,
        stats.quotes_off_page,
        report.display()
    );
    let fault = reach.reachable != total || reach.named_on_disk != loaded;
    println!(
        "reachability \u{2014} {} card file(s) on disk, {} line(s) in the index, {} file(s) reachable from the index, {} line(s) naming a card that is on disk{}",
        total,
        loaded,
        reach.reachable,
        reach.named_on_disk,
        if fault || missing > 0 { "  \u{2014} FAULT: a card is not reachable (nothing may be dropped)" } else { "" }
    );
    for f in reach.files_without_a_line.iter().take(20) {
        println!("  no index line: {}", f);
    }
    for f in reach.lines_naming_no_file.iter().take(20) {
        println!("  index line names no card on disk: {}", f);
    }
    if missing > 0 {
        println!(
            "  {} card file(s) of {} are NOT in the index. No card may be dropped: this is a fault to fix.",
            missing,
            total
        );
    }
    for b in &stats.not_gated {
        println!("  not gated (library unreadable), cards kept: {}", b);
    }
    for f in &stats.unmapped {
        println!("  not gated (no book in books.rs), cards kept: {}", f);
    }
    // what joining the text layer's two spellings of one label did: counted, and every key written
    // out for a person to read
    let (before, after, joined) = group::joins(&entries);
    let joined_path = joined_path(&path);
    match group::write_joins(&joined_path, before, after, &joined, &now_ct()) {
        Ok(()) => println!(
            "issue labels \u{2014} {} issue famil(ies) as the cards' own labels read, {} after reading two spellings of one label as one; {} newly joined key(s), every one and every card under it listed in {}",
            before,
            after,
            joined.len(),
            joined_path.display()
        ),
        Err(cause) => {
            fails::note("joined-keys", &cause);
            println!(
                "issue labels \u{2014} {} issue famil(ies) as the cards' own labels read, {} after; {} newly joined key(s); the list could not be written: {}",
                before,
                after,
                joined.len(),
                cause
            );
        }
    }
    0
}

/// Where joined-keys.txt goes: POLICY_JOINED (or POLICY_ENGINE_JOINED), else beside the index.
fn joined_path(index: &std::path::Path) -> std::path::PathBuf {
    for key in ["POLICY_JOINED", "POLICY_ENGINE_JOINED"] {
        if let Ok(p) = std::env::var(key) {
            if !p.is_empty() {
                return std::path::PathBuf::from(p);
            }
        }
    }
    let dir = index.parent().unwrap_or_else(|| std::path::Path::new("."));
    dir.join("joined-keys.txt")
}

/// The clock, Texas time (factor 5). `/bin/date` is the machine's own clock; no model, no service.
fn now_ct() -> String {
    std::process::Command::new("/bin/date")
        .env("TZ", "America/Chicago")
        .arg("+%d%b%y-%H%M")
        .output()
        .ok()
        .and_then(|o| {
            if o.status.success() {
                String::from_utf8(o.stdout).ok()
            } else {
                None
            }
        })
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "(the clock could not be read)".to_string())
}

fn cmd_find(args: &[String]) -> i32 {
    let mut question = String::new();
    let mut n = 5usize;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--n" => {
                i += 1;
                n = args.get(i).and_then(|x| x.parse().ok()).unwrap_or(5);
            }
            other => {
                if !question.is_empty() {
                    question.push(' ');
                }
                question.push_str(other);
            }
        }
        i += 1;
    }
    if question.trim().is_empty() {
        eprintln!("policy-engine find \"<words>\" [--n 5]");
        return 2;
    }
    let engine = match engine_or_exit() {
        Some(e) => e,
        None => return 2,
    };
    let hits = answer::find(&engine, &question, n);
    print!("{}", answer::find_text(&question, &hits));
    0
}

fn cmd_for(args: &[String]) -> i32 {
    let question = args.join(" ");
    if question.trim().is_empty() {
        eprintln!("policy-engine for \"<post or action>\"");
        return 2;
    }
    let engine = match engine_or_exit() {
        Some(e) => e,
        None => return 2,
    };
    let r = answer::for_action(&engine, &question);
    print!("{}", answer::for_text(&r));
    0
}

fn cmd_check(args: &[String]) -> i32 {
    let mut who = String::new();
    let mut act = String::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--who" => {
                i += 1;
                who = args.get(i).cloned().unwrap_or_default();
            }
            "--act" => {
                i += 1;
                act = args.get(i).cloned().unwrap_or_default();
            }
            other => {
                if act.is_empty() {
                    act.push_str(other);
                } else {
                    act.push(' ');
                    act.push_str(other);
                }
            }
        }
        i += 1;
    }
    if who.is_empty() {
        who = "(no name given)".to_string();
    }
    let engine = match engine_or_exit() {
        Some(e) => e,
        None => return 0,
    };
    let r = answer::check(&engine, &who, &act);
    print!("{}", answer::check_text(&r));
    // check answers a question; a missing match is an answer, not a failure.
    0
}

fn cmd_card(args: &[String]) -> i32 {
    let arg = args.join(" ");
    let engine = match engine_or_exit() {
        Some(e) => e,
        None => return 2,
    };
    let direct = engine.dir.join(&arg);
    let found = if direct.is_file() {
        card::load_by_file(&engine.dir, &arg)
    } else {
        let by_name = engine.entries.iter().find(|e| {
            e.file.to_lowercase().contains(&arg.to_lowercase())
                || e.title.to_lowercase().contains(&arg.to_lowercase())
        });
        match by_name {
            Some(e) => engine.card(&e.file),
            None => answer::find(&engine, &arg, 1)
                .first()
                .and_then(|h| engine.card(&h.file)),
        }
    };
    match found {
        Some(c) => {
            if let Some(e) = engine.entries.iter().find(|e| e.file == c.file) {
                if !e.status_is_ok() {
                    println!(
                        "MARKED {} \u{2014} kept in the index; not cited as the issue's own words until it is corrected",
                        e.mark()
                    );
                }
            }
            print!("{}", answer::card_text(&c));
            0
        }
        None => {
            // a card file that cannot be read is still in the index, kept and marked: show its line
            let entry = engine.entries.iter().find(|e| {
                e.file.to_lowercase().contains(&arg.to_lowercase())
            });
            if let Some(e) = entry {
                println!("{}", e.issue_line());
                println!("file: {}", e.file);
                println!("index status: {}", e.status.as_str());
                if !e.note.is_empty() {
                    println!("note: {}", e.note);
                }
                return 0;
            }
            fails::note("card", &format!("nothing found for '{}'", arg));
            eprintln!("policy-engine: no card for '{}'", arg);
            2
        }
    }
}

fn cmd_page(args: &[String]) -> i32 {
    let mut book: Option<String> = None;
    let mut rest: Vec<&String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--book" => {
                i += 1;
                match args.get(i) {
                    Some(b) => book = Some(b.clone()),
                    None => {
                        eprintln!("policy-engine page --book \"<library book or cite>\" <printed page>");
                        return 2;
                    }
                }
            }
            _ => rest.push(&args[i]),
        }
        i += 1;
    }
    let engine = match engine_or_exit() {
        Some(e) => e,
        None => return 2,
    };
    let result = match (&book, rest.len()) {
        // page --book "<name>" <printed>
        (Some(b), 1) => {
            let printed: i64 = match rest[0].parse() {
                Ok(v) => v,
                Err(_) => {
                    eprintln!("policy-engine page --book \"<book>\" <printed page> \u{2014} the page is a number");
                    return 2;
                }
            };
            answer::page_in(&engine, Some(b.as_str()), 0, printed)
        }
        // page <Vol> <printed>
        (None, 2) => {
            let vol: i64 = match rest[0].parse() {
                Ok(v) => v,
                Err(_) => {
                    eprintln!("policy-engine page <Vol> <printed page> \u{2014} the Vol is a number");
                    return 2;
                }
            };
            let printed: i64 = match rest[1].parse() {
                Ok(v) => v,
                Err(_) => {
                    eprintln!("policy-engine page <Vol> <printed page> \u{2014} the page is a number");
                    return 2;
                }
            };
            answer::page(&engine, vol, printed)
        }
        _ => {
            eprintln!("policy-engine page <Vol> <printed page>");
            eprintln!("policy-engine page --book \"<library book or cite>\" <printed page>");
            return 2;
        }
    };
    match result {
        Ok(text) => {
            println!("{}", text);
            0
        }
        Err(cause) => {
            eprintln!("policy-engine: {}", cause);
            2
        }
    }
}
