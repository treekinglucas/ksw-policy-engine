//! One policy card, read from <cards>/<vol>/<file>.json (the folder set by POLICY_CARDS).
//!
//! A card is written from one printed page of the user's own copy, and every quote in it is
//! machine-checked against the user's library.db. This program reads cards and never writes
//! one: no edit, no guess, no merge.

use crate::fails;
use crate::json::{self, Json};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default)]
pub struct Issue {
    pub kind: String,
    pub date: String,
    pub issue_no: Option<String>,
    pub revised: Option<String>,
    pub title: String,
    pub series: Vec<String>,
    pub vol: i64,
    pub printed_pages: Vec<i64>,
    pub library_pages: Vec<i64>,
    /// the library's name for the book this issue is in (books.rs)
    pub book: String,
    /// the short name this issue is cited by: "Vol 0", "OEC Vol 1" (books.rs)
    pub cite: String,
}

impl Issue {
    /// The line every output starts with: date, title, book and page.
    pub fn line(&self) -> String {
        let mut s = String::new();
        if !self.kind.is_empty() {
            s.push_str(&self.kind);
            s.push(' ');
        }
        s.push_str(&self.date);
        if let Some(no) = &self.issue_no {
            if !no.is_empty() {
                s.push(' ');
                s.push_str(no);
            }
        }
        s.push_str(" \u{2014} ");
        s.push_str(&self.title);
        let cite = if self.cite.is_empty() {
            format!("Vol {}", self.vol)
        } else {
            self.cite.clone()
        };
        s.push_str(&format!(" \u{2014} {}", cite));
        if let Some(p) = self.printed_pages.first() {
            s.push_str(&format!(" p. {}", p));
            if let Some(last) = self.printed_pages.get(1) {
                if last != p {
                    s.push_str(&format!("\u{2013}{}", last));
                }
            }
        }
        s
    }

    pub fn first_page(&self) -> i64 {
        self.printed_pages.first().copied().unwrap_or(0)
    }

    pub fn last_page(&self) -> i64 {
        self.printed_pages.last().copied().unwrap_or_else(|| self.first_page())
    }
}

#[derive(Debug, Clone, Default)]
pub struct Definition {
    pub term: String,
    pub text: String,
    pub page: i64,
}

#[derive(Debug, Clone, Default)]
pub struct Rule {
    pub id: String,
    pub when_: String,
    pub who: String,
    pub must: String,
    pub text: String,
    pub page: i64,
}

#[derive(Debug, Clone, Default)]
pub struct Step {
    pub n: i64,
    pub text: String,
    pub page: i64,
}

#[derive(Debug, Clone, Default)]
pub struct Procedure {
    pub name: String,
    pub steps: Vec<Step>,
    pub end: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Product {
    pub post: String,
    pub product: String,
    pub stat: Option<String>,
    pub page: i64,
}

#[derive(Debug, Clone, Default)]
pub struct Penalty {
    pub text: String,
    pub page: i64,
}

#[derive(Debug, Clone, Default)]
pub struct ProgramIdea {
    pub name: String,
    pub input: String,
    pub output: String,
}

#[derive(Debug, Clone, Default)]
pub struct Card {
    /// Path of the card under the cards folder, e.g. "vol0/0383-....json".
    pub file: String,
    pub issue: Issue,
    pub one_line: String,
    pub applies_to: Vec<String>,
    pub definitions: Vec<Definition>,
    pub rules: Vec<Rule>,
    pub procedures: Vec<Procedure>,
    pub products: Vec<Product>,
    pub penalties: Vec<Penalty>,
    pub program_ideas: Vec<ProgramIdea>,
}

/// The folder the policy cards are read from: POLICY_CARDS / POLICY_ENGINE_CARDS, else ./cards.
/// There is no private default: a checkout works from its own folder.
pub fn cards_dir() -> PathBuf {
    for key in ["POLICY_CARDS", "POLICY_ENGINE_CARDS"] {
        if let Ok(p) = std::env::var(key) {
            if !p.is_empty() {
                return PathBuf::from(p);
            }
        }
    }
    PathBuf::from("cards")
}

/// Every card file under the folder, in every subfolder (the cards live in one folder per book),
/// sorted by path. Hidden entries and anything deeper than three folders are not read.
pub fn card_files(dir: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    walk(dir, 0, &mut out);
    out.sort();
    out
}

fn walk(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 3 {
        return;
    }
    let rd = match std::fs::read_dir(dir) {
        Ok(r) => r,
        Err(_) => return,
    };
    for e in rd.flatten() {
        let name = e.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') {
            continue;
        }
        let p = e.path();
        if p.is_dir() {
            walk(&p, depth + 1, out);
        } else if p.extension().and_then(|x| x.to_str()) == Some("json") {
            out.push(p);
        }
    }
}

pub fn rel_name(dir: &Path, path: &Path) -> String {
    path.strip_prefix(dir)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

/// Read one card file. On any failure: Err with the cause, and the cause is in the log. The
/// caller KEEPS the file in the index (marked unreadable): no card is ever dropped.
pub fn load_file_result(dir: &Path, path: &Path) -> Result<Card, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            let cause = format!("could not be read: {}", e);
            fails::note("card-read", &format!("{}: {}", path.display(), e));
            return Err(cause);
        }
    };
    match Card::from_json(&rel_name(dir, path), &text) {
        Ok(c) => Ok(c),
        Err(e) => {
            fails::note("card-skip", &format!("{}: {}", path.display(), e));
            Err(e)
        }
    }
}

/// Read one card file. On any failure: None, and the cause is in the log.
pub fn load_file(dir: &Path, path: &Path) -> Option<Card> {
    load_file_result(dir, path).ok()
}

pub fn load_by_file(dir: &Path, file: &str) -> Option<Card> {
    let path = dir.join(file);
    if !path.starts_with(dir) {
        fails::note("card-path", "a card path was asked for outside the cards folder");
        return None;
    }
    load_file(dir, &path)
}

impl Card {
    pub fn from_json(file: &str, text: &str) -> Result<Card, String> {
        let j = json::parse(text)?;
        if !matches!(j, Json::Obj(_)) {
            return Err("the card is not a JSON object".to_string());
        }
        let issue_j = j.get("issue").ok_or("no issue")?;
        let vol = issue_j.get("vol").and_then(|v| v.as_i64()).unwrap_or(0);
        let title = s(issue_j.get("title"));
        if title.is_empty() {
            return Err("the issue has no title".to_string());
        }
        // the card's folder is the book it came from; a folder the table does not know is left to
        // the index to report, and cites by its Vol as before.
        let folder = file.split('/').next().unwrap_or("");
        let (book, cite) = match crate::books::for_folder(folder) {
            Some(b) => (b.name.to_string(), b.cite.to_string()),
            None => (crate::books::MANAGEMENT.to_string(), format!("Vol {}", vol)),
        };
        let issue = Issue {
            kind: s(issue_j.get("kind")),
            date: s(issue_j.get("date")),
            issue_no: opt_s(issue_j.get("issue_no")),
            revised: opt_s(issue_j.get("revised")),
            title,
            series: str_list(issue_j.get("series")),
            vol,
            printed_pages: int_list(issue_j.get("printed_pages")),
            library_pages: int_list(issue_j.get("library_pages")),
            book,
            cite,
        };
        let mut card = Card {
            file: file.to_string(),
            issue,
            one_line: s(j.get("one_line")),
            applies_to: str_list(j.get("applies_to")),
            ..Card::default()
        };
        if let Some(arr) = j.get("definitions").and_then(|v| v.as_arr()) {
            for d in arr {
                card.definitions.push(Definition {
                    term: s(d.get("term")),
                    text: s(d.get("text")),
                    page: d.get("page").and_then(|p| p.as_i64()).unwrap_or(0),
                });
            }
        }
        if let Some(arr) = j.get("rules").and_then(|v| v.as_arr()) {
            for r in arr {
                card.rules.push(Rule {
                    id: s(r.get("id")),
                    when_: s(r.get("when")),
                    who: s(r.get("who")),
                    must: s(r.get("must")),
                    text: s(r.get("text")),
                    page: r.get("page").and_then(|p| p.as_i64()).unwrap_or(0),
                });
            }
        }
        if let Some(arr) = j.get("procedures").and_then(|v| v.as_arr()) {
            for p in arr {
                let mut proc = Procedure {
                    name: s(p.get("name")),
                    end: opt_s(p.get("end")),
                    ..Procedure::default()
                };
                if let Some(steps) = p.get("steps").and_then(|v| v.as_arr()) {
                    for st in steps {
                        proc.steps.push(Step {
                            n: st.get("n").and_then(|x| x.as_i64()).unwrap_or(0),
                            text: s(st.get("text")),
                            page: st.get("page").and_then(|x| x.as_i64()).unwrap_or(0),
                        });
                    }
                }
                card.procedures.push(proc);
            }
        }
        if let Some(arr) = j.get("products_and_stats").and_then(|v| v.as_arr()) {
            for p in arr {
                card.products.push(Product {
                    post: s(p.get("post")),
                    product: s(p.get("product")),
                    stat: opt_s(p.get("stat")),
                    page: p.get("page").and_then(|x| x.as_i64()).unwrap_or(0),
                });
            }
        }
        if let Some(arr) = j.get("penalties_or_ethics").and_then(|v| v.as_arr()) {
            for p in arr {
                card.penalties.push(Penalty {
                    text: s(p.get("text")),
                    page: p.get("page").and_then(|x| x.as_i64()).unwrap_or(0),
                });
            }
        }
        if let Some(arr) = j.get("program_ideas").and_then(|v| v.as_arr()) {
            for p in arr {
                card.program_ideas.push(ProgramIdea {
                    name: s(p.get("name")),
                    input: s(p.get("input")),
                    output: s(p.get("output")),
                });
            }
        }
        Ok(card)
    }

    /// Every word-bearing field, tagged so the index can weigh title above body.
    pub fn tagged_words(&self) -> Vec<(char, String)> {
        let mut out: Vec<(char, String)> = Vec::new();
        let add = |tag: char, text: &str, out: &mut Vec<(char, String)>| {
            for w in crate::search::content_words(text) {
                out.push((tag, w));
            }
        };
        add('T', &self.issue.title, &mut out);
        add('T', &self.issue.series.join(" "), &mut out);
        add('O', &self.one_line, &mut out);
        for a in &self.applies_to {
            add('A', a, &mut out);
        }
        for d in &self.definitions {
            add('D', &d.term, &mut out);
            add('D', &d.text, &mut out);
        }
        for r in &self.rules {
            add('R', &r.text, &mut out);
            add('R', &r.when_, &mut out);
        }
        for p in &self.procedures {
            add('R', &p.name, &mut out);
            for s in &p.steps {
                add('R', &s.text, &mut out);
            }
        }
        for p in &self.products {
            add('A', &p.post, &mut out);
            add('A', &p.product, &mut out);
        }
        for p in &self.penalties {
            add('R', &p.text, &mut out);
        }
        out.sort();
        out.dedup();
        out
    }
}

fn s(v: Option<&Json>) -> String {
    v.and_then(|x| x.as_str()).unwrap_or("").to_string()
}

fn opt_s(v: Option<&Json>) -> Option<String> {
    match v {
        Some(Json::Str(t)) if !t.is_empty() => Some(t.clone()),
        _ => None,
    }
}

fn str_list(v: Option<&Json>) -> Vec<String> {
    v.and_then(|x| x.as_arr())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(|t| t.to_string())).collect())
        .unwrap_or_default()
}

fn int_list(v: Option<&Json>) -> Vec<i64> {
    v.and_then(|x| x.as_arr())
        .map(|a| a.iter().filter_map(|x| x.as_i64()).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    // Synthetic fixture: invented placeholder text only ("Sample issue, sample line").
    const SIMPLE: &str = r#"{
      "issue": {"kind":"HCO PL","date":"1 JANUARY 2000","issue_no":null,"revised":null,
        "title":"SAMPLE ISSUE ALPHA","series":["SAMPLE SERIES 1"],
        "vol":0,"printed_pages":[383,387],"library_pages":[415,419],"refs":[]},
      "one_line":"Sample issue, sample line.",
      "applies_to":["the sample member"],
      "definitions":[{"term":"sample term","text":"Sample definition line.","page":384}],
      "rules":[{"id":"r1","when":"a sample begins","who":"the sample member","must":"do","text":"Sample rule line one.","page":384}],
      "procedures":[{"name":"SAMPLE STEPS","steps":[{"n":1,"text":"Sample step one.","page":384}],"end":null}],
      "products_and_stats":[],"penalties_or_ethics":[],"program_ideas":[]
    }"#;

    #[test]
    fn a_card_parses_with_its_pages() {
        let c = Card::from_json("vol0/x.json", SIMPLE).expect("parses");
        assert_eq!(c.issue.vol, 0);
        assert_eq!(c.issue.first_page(), 383);
        assert_eq!(c.procedures[0].name, "SAMPLE STEPS");
        assert_eq!(c.procedures[0].steps[0].page, 384);
        assert!(c.issue.line().contains("Vol 0 p. 383"));
    }

    #[test]
    fn a_card_with_no_title_or_bad_json_is_an_error_not_a_panic() {
        assert!(Card::from_json("x", "{}").is_err());
        assert!(Card::from_json("x", "not json").is_err());
        assert!(Card::from_json("x", "[1,2]").is_err());
    }

    #[test]
    fn tagged_words_carry_the_field() {
        let c = Card::from_json("vol0/x.json", SIMPLE).expect("parses");
        let w = c.tagged_words();
        assert!(w.iter().any(|(t, x)| *t == 'T' && x == "alpha"));
        assert!(w.iter().any(|(t, x)| *t == 'A' && x == "member"));
        assert!(w.iter().any(|(t, x)| *t == 'R' && x == "rule"));
    }
}
