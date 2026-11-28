//! The end-to-end tests: fixtures of a few cards and a small library file, each test in its own
//! folder made with its own name. No test reads real cards or a real library.
//!
//! EVERY FIXTURE HERE IS INVENTED. The cards and the fixture libraries hold placeholder lines
//! ("Sample issue, sample line") and nothing from the policy materials: the engine's tests prove
//! the code, not the books. The books are the user's own, read at run time.

use crate::answer;
use crate::card;
use crate::gate;
use crate::index::{self, Engine, Entry};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

fn tmpdir(tag: &str) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let p = std::env::temp_dir().join(format!(
        "pe-suite-{}-{}-{}",
        std::process::id(),
        tag,
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&p);
    std::fs::create_dir_all(&p).expect("a folder of its own");
    p
}

const SAMPLE_ALPHA: &str = r#"{
 "issue":{"kind":"HCO PL","date":"1 JANUARY 2000","issue_no":null,"revised":null,
   "title":"SAMPLE ISSUE ALPHA","series":["SAMPLE SERIES 1"],"vol":0,
   "printed_pages":[383,384],"library_pages":[415,416],"refs":[]},
 "one_line":"Sample issue, sample line.",
 "applies_to":["sample alpha"],
 "definitions":[],
 "rules":[{"id":"r1","when":"a sample begins","who":"the sample member","must":"do","text":"Sample rule line one.","page":384}],
 "procedures":[{"name":"SAMPLE STEPS","steps":[
    {"n":1,"text":"Locate the sample record.","page":384},
    {"n":2,"text":"Sign the sample register.","page":384},
    {"n":3,"text":"File the sample copy.","page":384},
    {"n":4,"text":"Send the sample notice.","page":384}],"end":null}],
 "products_and_stats":[{"post":"the sample member","product":"a produced sample","stat":null,"page":383}],
 "penalties_or_ethics":[],
 "program_ideas":[]
}"#;

const SAMPLE_BETA: &str = r#"{
 "issue":{"kind":"HCO PL","date":"2 FEBRUARY 2000","issue_no":null,"revised":null,
   "title":"SAMPLE ISSUE BETA","series":["SAMPLE FINANCE SERIES"],"vol":0,
   "printed_pages":[380,382],"library_pages":[412,414],"refs":[]},
 "one_line":"Sample accounts line.",
 "applies_to":["sample accounts","sample finance"],
 "definitions":[],
 "rules":[{"id":"r1","when":"a sample invoice is due","who":"the sample treasury","must":"do","text":"Sample finance rule.","page":381}],
 "procedures":[{"name":"SAMPLE ACCOUNTS STEPS","steps":[
    {"n":1,"text":"Sample finance step.","page":380}],"end":null}],
 "products_and_stats":[],
 "penalties_or_ethics":[{"text":"Sample penalty line.","page":382}],
 "program_ideas":[]
}"#;

fn write_card(dir: &Path, vol: &str, name: &str, body: &str) {
    let d = dir.join(vol);
    std::fs::create_dir_all(&d).expect("a volume folder");
    std::fs::write(d.join(name), body).expect("a card file");
}

fn build_engine(tag: &str, cards: &[(&str, &str, &str)]) -> Engine {
    let dir = tmpdir(tag);
    for (vol, name, body) in cards {
        write_card(&dir, vol, name, body);
    }
    let mut entries: Vec<Entry> = Vec::new();
    for path in card::card_files(&dir) {
        if let Some(c) = card::load_file(&dir, &path) {
            entries.push(Entry::from_card(&c));
        }
    }
    Engine::new(dir, entries)
}

#[test]
fn find_returns_the_sample_alpha_issue_first() {
    let engine = build_engine(
        "find",
        &[
            ("vol0", "0383-alpha.json", SAMPLE_ALPHA),
            ("vol0", "0380-beta.json", SAMPLE_BETA),
        ],
    );
    let hits = answer::find(&engine, "sample alpha", 5);
    assert!(!hits.is_empty());
    assert!(
        hits[0].issue.to_uppercase().contains("SAMPLE ISSUE ALPHA"),
        "first hit was: {}",
        hits[0].issue
    );
    assert!(!hits[0].rules.is_empty());
    let text = answer::find_text("sample alpha", &hits);
    assert!(text.contains("\"Sample rule line one.\" (p. 384)"));
}

#[test]
fn for_send_invoice_maps_through_the_synonym_table() {
    let engine = build_engine(
        "for",
        &[
            ("vol0", "0383-alpha.json", SAMPLE_ALPHA),
            ("vol0", "0380-beta.json", SAMPLE_BETA),
        ],
    );
    let r = answer::for_action(&engine, "send the invoice");
    assert!(!r.hits.is_empty());
    assert!(
        r.hits[0].issue.contains("SAMPLE ISSUE BETA"),
        "first governing issue was: {}",
        r.hits[0].issue
    );
    let expanded: Vec<String> = r.synonyms.clone();
    assert!(expanded.iter().any(|s| s == "finance" || s == "accounts"));
    assert!(r.steps.iter().any(|s| s.text.contains("Sample finance step.")));
    assert!(!r.out_policy.is_empty());
    let text = answer::for_text(&r);
    assert!(text.contains("synonym table used (ours):"));
    assert!(text.contains("(ours)"));
}

#[test]
fn check_marks_met_and_open() {
    let engine = build_engine("check", &[("vol0", "0383-alpha.json", SAMPLE_ALPHA)]);
    let r = answer::check(&engine, "TESTER", "locate the sample record");
    assert!(r.issue.is_some());
    assert_eq!(r.steps.len(), 4);
    assert!(r.steps[0].met, "step 1 should be MET");
    assert!(!r.steps[1].met, "step 2 (sign the register) should be OPEN");
    let text = answer::check_text(&r);
    assert!(text.contains("[MET]"));
    assert!(text.contains("[OPEN]"));
    assert!(text.contains("Settle any disagreement on these pages, not by argument. (ours)"));
}

#[test]
fn a_malformed_card_is_kept_marked_and_logged_never_a_crash() {
    // No reference is eliminated. The file keeps its index line.
    let dir = tmpdir("badcard");
    write_card(&dir, "vol0", "0001-good.json", SAMPLE_ALPHA);
    write_card(&dir, "vol0", "0002-bad.json", "{ this is not json ");
    let log = dir.join("failed.log");
    std::env::set_var("POLICY_ENGINE_FAILED_LOG", &log);
    let (text, kept, total) = index::build(&dir);
    assert_eq!(total, 2);
    assert_eq!(kept, 2, "the unreadable card keeps its line");
    assert_eq!(text.lines().count(), 2);
    let entries: Vec<Entry> = text.lines().filter_map(Entry::parse).collect();
    let bad = entries.iter().find(|e| e.file == "vol0/0002-bad.json").expect("the bad card is in the index");
    assert_eq!(bad.status, crate::index::Status::Unreadable);
    assert!(!bad.note.is_empty());
    let logged = std::fs::read_to_string(&log).expect("the log was written");
    assert!(logged.contains("card-skip"));
}

#[test]
fn page_returns_the_fixture_text() {
    let engine = build_engine("page", &[("vol0", "0383-alpha.json", SAMPLE_ALPHA)]);
    let dir = tmpdir("library");
    let db = dir.join("library.db");
    let book = "Management Series";
    let sql = format!(
        "create table lib(book text, page int, section text, content text); \
         insert into lib values('{}',415,'','383' || char(10) || 'Sample page line.');",
        book.replace('\'', "''")
    );
    let status = std::process::Command::new("/usr/bin/sqlite3")
        .arg(&db)
        .arg(&sql)
        .status()
        .expect("sqlite3 runs");
    assert!(status.success(), "the fixture library was made");
    std::env::set_var("POLICY_ENGINE_DB", &db);
    std::env::set_var("POLICY_ENGINE_BOOK", book);
    let text = answer::page(&engine, 0, 383).expect("the page is found");
    assert!(text.contains("Vol 0 printed p. 383"), "{}", text);
    assert!(text.contains("library page 415"), "{}", text);
    assert!(text.contains("Sample page line."), "{}", text);
}

#[test]
fn the_index_round_trips_and_loads_under_a_second() {
    let dir = tmpdir("index");
    write_card(&dir, "vol0", "0383-alpha.json", SAMPLE_ALPHA);
    write_card(&dir, "vol0", "0380-beta.json", SAMPLE_BETA);
    let (text, kept, total) = index::build(&dir);
    assert_eq!((kept, total), (2, 2));
    let path = dir.join("index.tsv");
    index::write_file(&path, &text).expect("the index is written");
    let t = std::time::Instant::now();
    let entries = index::read_file(&path).expect("the index reads");
    assert!(t.elapsed().as_secs_f64() < 1.0);
    assert_eq!(entries.len(), 2);
    assert!(entries.iter().any(|e| e.title.contains("SAMPLE ISSUE ALPHA")));
}

#[test]
fn a_card_written_after_the_index_is_never_hidden() {
    let dir = tmpdir("stale");
    write_card(&dir, "vol0", "0383-alpha.json", SAMPLE_ALPHA);
    let (text, _, _) = index::build(&dir);
    let path = dir.join("index.tsv");
    index::write_file(&path, &text).expect("the index is written");
    std::thread::sleep(std::time::Duration::from_millis(20));
    write_card(&dir, "vol0", "0380-beta.json", SAMPLE_BETA);
    std::env::set_var("POLICY_ENGINE_CARDS", &dir);
    std::env::set_var("POLICY_ENGINE_INDEX", &path);
    let engine = Engine::open().expect("the engine opens");
    assert_eq!(engine.len(), 2, "the newer card must be read even though the index is older");
    assert!(engine.entries.iter().any(|e| e.title.contains("SAMPLE ISSUE BETA")));
}

fn get(addr: std::net::SocketAddr, target: &str) -> (u16, String) {
    let mut s = TcpStream::connect(addr).expect("connect");
    let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(5)));
    write!(s, "GET {} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n", target)
        .expect("write the request");
    let mut raw = String::new();
    s.read_to_string(&mut raw).expect("read the answer");
    let (head, body) = raw.split_once("\r\n\r\n").expect("a header and a body");
    let code: u16 = head
        .split(' ')
        .nth(1)
        .and_then(|c| c.parse().ok())
        .unwrap_or(0);
    (code, body.to_string())
}

#[test]
fn serve_answers_health_and_find_the_same_as_the_cli() {
    let engine = Arc::new(build_engine(
        "serve",
        &[
            ("vol0", "0383-alpha.json", SAMPLE_ALPHA),
            ("vol0", "0380-beta.json", SAMPLE_BETA),
        ],
    ));
    let listener = TcpListener::bind("127.0.0.1:0").expect("a free port");
    let addr = listener.local_addr().expect("its address");
    let e = Arc::clone(&engine);
    std::thread::spawn(move || {
        crate::server::serve_on(listener, e);
    });

    let (code, body) = get(addr, "/health");
    assert_eq!(code, 200);
    assert!(body.contains("ok"), "{}", body);
    assert!(body.contains('2'), "{}", body);

    let (code, body) = get(addr, "/find?q=sample+alpha");
    assert_eq!(code, 200);
    let hits = answer::find(&engine, "sample alpha", 5);
    assert_eq!(body, answer::find_text("sample alpha", &hits));

    let (code, body) = get(addr, "/find?q=sample+alpha&json=1");
    assert_eq!(code, 200);
    assert!(body.starts_with('{') && body.contains("\"issues\""));
}

// ---------- the book on every citation, the quote gate, one issue many cards ----------

const BETA_VOL0: &str = r#"{
 "issue":{"kind":"HCO PL","date":"2 FEBRUARY 2000","issue_no":null,"revised":null,
   "title":"SAMPLE ISSUE BETA","series":["SAMPLE FINANCE SERIES"],"vol":0,
   "printed_pages":[1,1],"library_pages":[1,1],"refs":[]},
 "one_line":"Sample accounts line.",
 "applies_to":["sample accounts"],
 "definitions":[],
 "rules":[{"id":"r1","when":"a sample invoice is due","who":"the sample treasury","must":"do","text":"Sample finance rule.","page":1}],
 "procedures":[],"products_and_stats":[],"penalties_or_ethics":[],"program_ideas":[]
}"#;

const BETA_OEC: &str = r#"{
 "issue":{"kind":"HCO PL","date":"2 FEBRUARY 2000","issue_no":null,"revised":null,
   "title":"SAMPLE ISSUE BETA","series":["SAMPLE FINANCE SERIES"],"vol":1,
   "printed_pages":[2,8],"library_pages":[2,8],"refs":[]},
 "one_line":"Sample accounts line.",
 "applies_to":["sample accounts"],
 "definitions":[],
 "rules":[{"id":"r1","when":"a sample invoice is due","who":"the sample treasury","must":"do","text":"Sample finance rule.","page":3}],
 "procedures":[],"products_and_stats":[],"penalties_or_ethics":[],"program_ideas":[]
}"#;

fn engine_from(dir: &Path) -> Engine {
    let mut entries: Vec<Entry> = Vec::new();
    for path in card::card_files(dir) {
        if let Some(c) = card::load_file(dir, &path) {
            entries.push(Entry::from_card(&c));
        }
    }
    Engine::new(dir.to_path_buf(), entries)
}

/// A fixture library holding one page of one book, made fresh for one test.
fn fixture_library(dir: &Path, book: &str, page: i64, text: &str) -> PathBuf {
    let db = dir.join("library.db");
    let sql = format!(
        "create table lib(book text, page int, section text, content text);\
         insert into lib values('{}',{},'', '{}' || char(10) || '{}');",
        book.replace('\'', "''"),
        page,
        page,
        text.replace('\'', "''")
    );
    let st = std::process::Command::new("/usr/bin/sqlite3")
        .arg(&db)
        .arg(&sql)
        .status()
        .expect("sqlite3 runs");
    assert!(st.success(), "the fixture library was made");
    db
}

#[test]
fn a_card_in_a_non_vol_folder_is_indexed_and_cited_with_its_book() {
    let dir = tmpdir("bookcite");
    write_card(
        &dir,
        "organization-executive-course-vol-1-s-copy",
        "0002-beta.json",
        BETA_OEC,
    );
    let (text, kept, total) = index::build(&dir);
    assert_eq!((kept, total), (1, 1));
    let path = dir.join("index.tsv");
    index::write_file(&path, &text).expect("written");
    let entries = index::read_file(&path).expect("read");
    let e = &entries[0];
    assert_eq!(e.book, "Organization Executive Course Vol 1");
    assert_eq!(e.cite, "OEC Vol 1");
    assert!(
        e.issue_line().contains("OEC Vol 1 p. 2"),
        "a citation must name its book: {}",
        e.issue_line()
    );

    // and through an engine: the card's own line names the book, not a bare "Vol 1"
    let engine = engine_from(&dir);
    let hits = answer::find(&engine, "sample accounts invoice", 3);
    assert!(!hits.is_empty());
    assert!(
        hits[0].issue.contains("OEC Vol 1"),
        "the citation was: {}",
        hits[0].issue
    );
}

#[test]
fn the_index_gate_marks_an_altered_quote_and_keeps_the_card() {
    // The gate must not DROP a card out of the index. It stays, marked "quote not found".
    let dir = tmpdir("gated");
    write_card(&dir, "vol0", "0001-good.json", BETA_VOL0);
    let altered = BETA_VOL0.replace("Sample finance rule.", "Sample finance rule at once.");
    write_card(&dir, "vol0", "0002-bad.json", &altered);
    let lib = fixture_library(&dir, "Management Series", 1, "Sample finance rule.");
    let (text, kept, total, stats, left) = index::build_gated(&dir, &lib);
    assert_eq!(total, 2);
    assert_eq!(kept, 2, "no card is dropped");
    assert_eq!(stats.cards_quote_not_found, 1);
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].file, "vol0/0002-bad.json");
    assert_eq!(left[0].label, "rules.text");
    assert!(left[0].line.contains("at once"));
    assert_eq!(text.lines().count(), 2);
    assert!(text.contains("0002-bad"), "the card is still in the index");

    let entries: Vec<Entry> = text.lines().filter_map(Entry::parse).collect();
    let bad = entries.iter().find(|e| e.file == "vol0/0002-bad.json").expect("in the index");
    assert_eq!(bad.status, crate::index::Status::QuoteNotFound);
    assert!(bad.note.contains("at once"), "the failing line is carried: {}", bad.note);
    let good = entries.iter().find(|e| e.file == "vol0/0001-good.json").expect("in the index");
    assert_eq!(good.status, crate::index::Status::Ok);

    let report = dir.join("QUOTE-NOT-FOUND.md");
    gate::write_not_indexed(&report, &dir, &stats, &left).expect("written");
    let md = std::fs::read_to_string(&report).expect("read");
    assert!(md.contains("vol0/0002-bad.json"));
    assert!(md.contains("at once"));
}

#[test]
fn every_card_file_is_in_the_index_and_reachable_good_altered_or_unreadable() {
    let dir = tmpdir("reachable");
    write_card(&dir, "vol0", "0001-good.json", BETA_VOL0);
    let altered = BETA_VOL0.replace("Sample finance rule.", "Sample finance rule at once.");
    write_card(&dir, "vol0", "0002-altered.json", &altered);
    write_card(&dir, "vol0", "0003-broken.json", "{ this is not json ");
    let lib = fixture_library(&dir, "Management Series", 1, "Sample finance rule.");
    let (text, kept, total, stats, _left) = index::build_gated(&dir, &lib);
    let files: Vec<String> = card::card_files(&dir)
        .iter()
        .map(|p| card::rel_name(&dir, p))
        .collect();
    assert_eq!(total, 3);
    assert_eq!(kept, total, "every card file keeps its index line");
    assert_eq!(text.lines().count(), total);
    assert_eq!(stats.cards_unreadable, 1);
    let path = dir.join("index.tsv");
    index::write_file(&path, &text).expect("written");
    let entries = index::read_file(&path).expect("the index reads");
    assert_eq!(entries.len(), files.len(), "every file is reachable from the index");
    for f in &files {
        assert!(entries.iter().any(|e| e.file == *f), "{} is not reachable from the index", f);
    }
    assert!(entries.iter().all(|e| dir.join(&e.file).is_file()), "every line names a card that is on disk");
}

#[test]
fn every_card_file_has_a_line_and_every_line_names_a_card_on_disk() {
    let dir = tmpdir("reach");
    write_card(&dir, "vol0", "0001-good.json", BETA_VOL0);
    write_card(&dir, "vol0", "0002-broken.json", "{ not json ");
    let (text, kept, total) = index::build(&dir);
    assert_eq!((kept, total), (2, 2));
    let entries: Vec<Entry> = text.lines().filter_map(Entry::parse).collect();
    let r = index::reach(&dir, &entries);
    assert_eq!(r.reachable, total, "every card file on disk has an index line");
    assert_eq!(r.named_on_disk, entries.len(), "every index line names a card on disk");
    assert!(r.files_without_a_line.is_empty());
    assert!(r.lines_naming_no_file.is_empty());
    // and a line whose file is gone is reported, never quietly kept
    std::fs::remove_file(dir.join("vol0/0002-broken.json")).expect("removed");
    let r = index::reach(&dir, &entries);
    assert_eq!(r.reachable, 1);
    assert_eq!(r.lines_naming_no_file, vec!["vol0/0002-broken.json".to_string()]);
}

#[test]
fn a_revised_issue_and_its_original_are_both_reachable_never_merged_latest_first() {
    // Three printings of one issue: original, R, RA.
    let dir = tmpdir("revisions");
    write_card(&dir, "vol0", "0001-original.json", BETA_VOL0);
    let r = BETA_VOL0.replace("\"date\":\"2 FEBRUARY 2000\"", "\"date\":\"2 FEBRUARY 2000R\"");
    write_card(&dir, "vol0", "0002-r.json", &r);
    let ra = BETA_VOL0.replace("\"date\":\"2 FEBRUARY 2000\"", "\"date\":\"2 FEBRUARY 2000RA\"");
    write_card(&dir, "vol0", "0003-ra.json", &ra);

    let engine = engine_from(&dir);
    assert_eq!(engine.len(), 3, "all three printings are in the index");
    for f in ["vol0/0001-original.json", "vol0/0002-r.json", "vol0/0003-ra.json"] {
        assert!(engine.card(f).is_some(), "{} is reachable by its own file", f);
    }

    let hits = answer::find(&engine, "sample accounts invoice", 5);
    assert_eq!(hits.len(), 1, "one issue is one result");
    assert_eq!(hits[0].places.len(), 1, "the printing shown is not merged with the others");
    // the LATEST printing is shown FIRST, as the governing printing
    assert_eq!(hits[0].file, "vol0/0003-ra.json", "the latest revision governs");
    // and every earlier printing is listed, none hidden and none merged
    assert_eq!(hits[0].archive.len(), 2);
    assert_eq!(hits[0].archive[0].file, "vol0/0002-r.json");
    assert_eq!(hits[0].archive[1].file, "vol0/0001-original.json", "the original is listed");

    let text = answer::find_text("sample accounts invoice", &hits);
    assert!(text.contains("latest printing of this issue"), "{}", text);
    assert!(text.contains("earlier issues (archive):"), "{}", text);
    assert!(text.contains("0001-original.json"));
    assert!(text.contains("0002-r.json"));
    assert!(text.contains("0003-ra.json"));
}

const SAMPLE_GAMMA: &str = r#"{
 "issue":{"kind":"HCOB","date":"17 DECEMBER 1991R","issue_no":null,"revised":"Revised 30 March 1994",
   "title":"SAMPLE ISSUE GAMMA","series":["SAMPLE GAMMA SERIES 15"],"vol":0,
   "printed_pages":[102,106],"library_pages":[131,135],"refs":[]},
 "one_line":"Sample gamma line.",
 "applies_to":["the sample gamma"],
 "definitions":[],
 "rules":[{"id":"r1","when":"a sample gamma is run","who":"the sample auditor","must":"do","text":"Sample gamma rule line.","page":102}],
 "procedures":[],"products_and_stats":[],"penalties_or_ethics":[],"program_ideas":[]
}"#;

#[test]
fn a_re_revision_line_is_read_to_its_latest_date_and_governs_the_answer() {
    // "Revised ..." and "REVISED ... RE-REVISED ...": the re-revision must be shown as the
    // governing printing, and the earlier printings listed as earlier issues.
    let dir = tmpdir("rerevised");
    write_card(&dir, "sample-1994", "0315-gamma.json", SAMPLE_GAMMA);
    let bracketed = SAMPLE_GAMMA
        .replace("\"revised\":\"Revised 30 March 1994\"", "\"revised\":\"(Revised 30 March 1994)\"");
    write_card(&dir, "sample-cs", "0102-gamma.json", &bracketed);
    let newer = SAMPLE_GAMMA.replace(
        "\"revised\":\"Revised 30 March 1994\"",
        "\"revised\":\"REVISED 30 MARCH 1994 RE-REVISED 2 SEPTEMBER 1998\"",
    );
    write_card(&dir, "sample-1998", "0131-gamma.json", &newer);
    let engine = engine_from(&dir);
    assert_eq!(engine.len(), 3, "every printing stays in the index");

    let hits = answer::find(&engine, "sample gamma", 5);
    assert_eq!(hits.len(), 1, "one issue is one result");
    assert_eq!(
        hits[0].file, "sample-1998/0131-gamma.json",
        "the 1998 re-revision governs, not the 1994 revision written first: {}",
        hits[0].issue
    );
    assert!(hits[0].issue.contains("1998"), "{}", hits[0].issue);
    assert_eq!(hits[0].archive.len(), 2, "both 1994 copies are listed, none merged");
    assert!(hits[0].archive.iter().all(|p| !p.tied), "1994 is earlier than 1998, not tied");

    let text = answer::find_text("sample gamma", &hits);
    assert!(text.contains("earlier issues (archive):"), "{}", text);
    assert!(text.contains("0315-gamma.json"));
    assert!(text.contains("0102-gamma.json"));
    assert!(!text.contains("((Revised"), "one pair of brackets, never two: {}", text);
    assert!(text.contains("(Revised 30 March 1994)"), "{}", text);
}

#[test]
fn the_same_revision_date_written_two_ways_is_headed_same_date_also_printed() {
    // two printings with the same revised serial are not "earlier" than each other
    let dir = tmpdir("tied");
    write_card(&dir, "zzz-1994", "0315-gamma.json", SAMPLE_GAMMA);
    let tied = SAMPLE_GAMMA.replace(
        "\"revised\":\"Revised 30 March 1994\"",
        "\"revised\":\"Revised 30 March 1994 (only change is signature)\"",
    );
    write_card(&dir, "aaa-1994", "0050-gamma.json", &tied);
    let engine = engine_from(&dir);

    let hits = answer::find(&engine, "sample gamma", 5);
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].file, "aaa-1994/0050-gamma.json", "same serial: the file order decides");
    assert_eq!(hits[0].archive.len(), 1);
    assert!(hits[0].archive[0].tied, "the same date, printed again, is a tie");

    let text = answer::find_text("sample gamma", &hits);
    assert!(text.contains("same date, also printed:"), "{}", text);
    assert!(
        !text.contains("earlier issues (archive):"),
        "nothing here is earlier than the printing shown: {}",
        text
    );
    assert!(text.contains("0315-gamma.json"));
}

#[test]
fn for_and_check_hand_the_latest_revision_as_the_governing_issue() {
    // the same fault, in `for` and `check`: a superseded original handed as the governing issue
    let dir = tmpdir("forlatest");
    write_card(&dir, "vol0", "0001-original.json", BETA_VOL0);
    let r = BETA_VOL0.replace("\"date\":\"2 FEBRUARY 2000\"", "\"date\":\"2 FEBRUARY 2000R\"");
    write_card(&dir, "vol0", "0002-r.json", &r);
    let ra = BETA_VOL0.replace("\"date\":\"2 FEBRUARY 2000\"", "\"date\":\"2 FEBRUARY 2000RA\"");
    write_card(&dir, "vol0", "0003-ra.json", &ra);
    let engine = engine_from(&dir);

    let f = answer::for_action(&engine, "send the invoice");
    assert!(!f.hits.is_empty());
    assert!(f.hits[0].issue.contains("2000RA"), "governing was: {}", f.hits[0].issue);
    assert_eq!(f.hits[0].archive.len(), 2, "both earlier printings are listed");
    let text = answer::for_text(&f);
    assert!(text.contains("earlier issues (archive):"), "{}", text);
    assert!(text.contains("0001-original.json"), "the original is listed: {}", text);

    let c = answer::check(&engine, "TESTER", "send the invoice to the customer");
    let issue = c.issue.as_ref().expect("a governing issue");
    assert!(issue.contains("2000RA"), "check governing was: {}", issue);
    assert_eq!(c.archive.len(), 2);
    let text = answer::check_text(&c);
    assert!(text.contains("earlier issues (archive):"), "{}", text);
}

#[test]
fn the_ranker_scores_exactly_as_the_plain_walk() {
    // the reach proof asks thousands of questions of one engine, so the word walk is indexed; the
    // index must score exactly the same or an answer changes
    let engine = build_engine(
        "rank",
        &[
            ("vol0", "0383-alpha.json", SAMPLE_ALPHA),
            ("vol0", "0380-beta.json", SAMPLE_BETA),
            ("vol0", "0001-beta.json", BETA_VOL0),
            (
                "organization-executive-course-vol-1-s-copy",
                "0002-beta.json",
                BETA_OEC,
            ),
        ],
    );
    for q in [
        "sample alpha",
        "send the invoice",
        "sample accounts",
        "post",
        "q and a",
        "zzzqqq",
    ] {
        assert_eq!(
            engine.rank(q),
            crate::search::rank_plain(&engine.entries, q),
            "the index and the plain walk disagree on {:?}",
            q
        );
    }
}

#[test]
fn two_cards_of_one_issue_come_back_as_one_result_with_two_places() {
    let dir = tmpdir("dupes");
    write_card(&dir, "vol0", "0001-beta.json", BETA_VOL0);
    write_card(
        &dir,
        "organization-executive-course-vol-1-s-copy",
        "0002-beta.json",
        BETA_OEC,
    );
    let engine = engine_from(&dir);
    let hits = answer::find(&engine, "sample accounts invoice", 5);
    assert_eq!(hits.len(), 1, "one issue is one result");
    assert_eq!(hits[0].places.len(), 2, "both places are listed");
    assert!(
        hits[0].file.starts_with("vol0/"),
        "the Management Series copy is shown first, was: {}",
        hits[0].file
    );
    let text = answer::find_text("sample accounts invoice", &hits);
    assert!(text.contains("also in:"), "{}", text);
    assert!(text.contains("OEC Vol 1"));
    let json = answer::find_json("sample accounts invoice", &hits);
    assert!(json.contains("\"places\""));
    assert!(json.matches("\"issue\":").count() >= 3);
}

#[test]
fn page_reads_a_second_book() {
    let dir = tmpdir("pagebook");
    write_card(
        &dir,
        "organization-executive-course-vol-1-s-copy",
        "0002-beta.json",
        BETA_OEC,
    );
    let engine = engine_from(&dir);
    let lib = fixture_library(
        &dir,
        "Organization Executive Course Vol 1",
        3,
        "Sample accounts line on page three.",
    );
    for name in ["OEC Vol 1", "Organization Executive Course Vol 1"] {
        let text = answer::page_in_db(&engine, &lib, Some(name), 0, 3).expect("the page is found");
        assert!(text.contains("OEC Vol 1 printed p. 3"), "{}", text);
        assert!(text.contains("Sample accounts line"), "{}", text);
    }
    // the Management Series is still what a bare Vol means, and a page it has not got is an Err
    assert!(answer::page_in_db(&engine, &lib, None, 0, 3).is_err());
}

#[test]
fn page_takes_the_offset_of_the_card_that_owns_the_page() {
    // two cards cover printed page 3; the wide one carries a wrong offset and must not win
    let wide = BETA_OEC.replace("\"printed_pages\":[2,8],\"library_pages\":[2,8]", "\"printed_pages\":[2,50],\"library_pages\":[50,50]");
    let dir = tmpdir("pageowner");
    write_card(&dir, "organization-executive-course-vol-1-s-copy", "0002-wide.json", &wide);
    write_card(&dir, "organization-executive-course-vol-1-s-copy", "0003-narrow.json", BETA_OEC);
    let engine = engine_from(&dir);
    let lib = fixture_library(
        &dir,
        "Organization Executive Course Vol 1",
        3,
        "Sample accounts line on page three.",
    );
    let text = answer::page_in_db(&engine, &lib, Some("OEC Vol 1"), 0, 3).expect("the page is found");
    assert!(text.contains("library page 3"), "the narrow card owns page 3: {}", text);
}

// ---------- every index line reached by a search ----------

#[test]
fn a_card_with_no_title_is_reached_by_its_file_name() {
    // a card the library could not read has no title; its file name is how it is found
    let dir = tmpdir("byname");
    write_card(&dir, "vol0", "0001-good.json", BETA_VOL0);
    write_card(&dir, "vol0", "0002-broken.json", "{ this is not json ");
    let (text, kept, total) = index::build(&dir);
    assert_eq!((kept, total), (2, 2));
    let entries: Vec<Entry> = text.lines().filter_map(Entry::parse).collect();
    let engine = Engine::new(dir.clone(), entries);
    let fams = answer::Families::build(&engine);
    let i = engine
        .entries
        .iter()
        .position(|e| e.file == "vol0/0002-broken.json")
        .expect("the unreadable card is in the index");
    assert!(fams.matched_has(&engine, "0002-broken", &fams.fam_of[i]));
    // a query that is not a card name does not reach it that way
    assert!(!fams.matched_has(&engine, "broken", &fams.fam_of[i]));
}

#[test]
fn a_title_of_short_words_is_reached_by_the_title_itself() {
    // "Q AND A": every word is a stop word or one letter, so the word search cannot find it; the
    // title typed as printed does
    let qa = BETA_VOL0.replace("SAMPLE ISSUE BETA", "Q AND A");
    let dir = tmpdir("shorttitle");
    write_card(&dir, "vol0", "0001-qa.json", &qa);
    let engine = engine_from(&dir);
    let fams = answer::Families::build(&engine);
    assert!(fams.matched_has(&engine, "Q AND A", &fams.fam_of[0]));
    assert!(fams.matched_has(&engine, "q and a", &fams.fam_of[0]), "case is not the question");
}

/// The index the reach proof reads: POLICY_REACH_INDEX / POLICY_ENGINE_REACH_INDEX, else this
/// crate's out/index.tsv. Read-only; no test writes it.
fn reach_index() -> Option<PathBuf> {
    for key in ["POLICY_REACH_INDEX", "POLICY_ENGINE_REACH_INDEX"] {
        if let Ok(p) = std::env::var(key) {
            let p = PathBuf::from(p);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    let here = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("out/index.tsv");
    if here.is_file() {
        return Some(here);
    }
    None
}

#[test]
fn every_index_line_is_found_by_a_search_for_its_title() {
    // For every line of the index, a search for the card's own title (or its file name, for a
    // card the library could not read) must bring that card back. Nothing is written.
    let path = match reach_index() {
        Some(p) => p,
        None => {
            println!("reach by search \u{2014} SKIPPED: no index at POLICY_REACH_INDEX or ./out/index.tsv");
            return;
        }
    };
    let entries = index::read_file(&path).expect("the index reads");
    // the engine's dir is only used to READ a card; this proof never asks for one
    let engine = Engine::new(std::env::temp_dir(), entries);
    let fams = answer::Families::build(&engine);
    let n = engine.entries.len();
    let mut found = 0usize;
    let mut by_title = 0usize;
    let mut misses: Vec<String> = Vec::new();
    for i in 0..n {
        let e = &engine.entries[i];
        let title = e.title.trim().to_string();
        let q = if title.is_empty() {
            e.file
                .rsplit('/')
                .next()
                .unwrap_or(&e.file)
                .trim_end_matches(".json")
                .to_string()
        } else {
            title.clone()
        };
        if fams.matched_has(&engine, &q, &fams.fam_of[i]) {
            found += 1;
            if !title.is_empty() {
                by_title += 1;
            }
        } else if misses.len() < 20 {
            misses.push(format!("{}\t{}", e.file, title));
        }
    }
    println!(
        "reach by search \u{2014} {} == {} found by search ({} by its title, {} by its file name)",
        n,
        found,
        by_title,
        n - by_title
    );
    assert_eq!(
        found, n,
        "{} index line(s) are not reached by a search for their own title: {:?}",
        n - found,
        misses
    );
}
