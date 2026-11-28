//! Which book each card folder is: the library's own name for it, and the short citation it is
//! given on every line this engine prints.
//!
//! One table, in code. A folder that is not in the table is not guessed at: the index reports it
//! and leaves its cards in, un-gated. The names on the right are the `book` values in the user's
//! own library.db (as `select book, count(*) from lib group by book` returns them); change them
//! here, or set POLICY_BOOK for the single-book `page` command, to match your own copy.

/// The library's name for the Management Series, the book the vol0-vol3 folders are.
pub const MANAGEMENT: &str = "Management Series";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Book {
    /// the book's name in library.db
    pub name: &'static str,
    /// the short name printed in a citation: "Vol 0", "OEC Vol 1", "TB 1970-71"
    pub cite: &'static str,
}

const TABLE: &[(&str, &str, &str)] = &[
    // the cards folder, the library's book, the short citation
    ("vol0", MANAGEMENT, "Vol 0"),
    ("vol1", MANAGEMENT, "Vol 1"),
    ("vol2", MANAGEMENT, "Vol 2"),
    ("vol3", MANAGEMENT, "Vol 3"),
    (
        "organization-executive-course-vol-0-basic-staff-vo",
        "Organization Executive Course Vol 0, Basic Staff Volume",
        "OEC Vol 0",
    ),
    (
        "organization-executive-course-vol-1-s-copy",
        "Organization Executive Course Vol 1",
        "OEC Vol 1",
    ),
    (
        "organization-executive-course-vol-2-s-copy",
        "Organization Executive Course Vol 2",
        "OEC Vol 2",
    ),
    (
        "organization-executive-course-vol-3-s-copy",
        "Organization Executive Course Vol 3",
        "OEC Vol 3",
    ),
    (
        "organization-executive-course-vol-4-s-copy",
        "Organization Executive Course Vol 4",
        "OEC Vol 4",
    ),
    (
        "organization-executive-course-vol-5-s-copy",
        "Organization Executive Course Vol 5",
        "OEC Vol 5",
    ),
    (
        "organization-executive-course-vol-6-s-copy",
        "Organization Executive Course Vol 6",
        "OEC Vol 6",
    ),
    (
        "organization-executive-course-vol-7-s-copy",
        "Organization Executive Course Vol 7",
        "OEC Vol 7",
    ),
    (
        "management-series-1970-1974-vol-1-older-edition-s-",
        "Management Series 1970-1974 Vol 1, older edition",
        "Mgmt Vol 1 (older)",
    ),
    (
        "lrh-executive-directives-series-one-and-two-s-copy",
        "LRH Executive Directives, Series One and Two",
        "LRH EDs 1-2",
    ),
    (
        "lrh-executive-directives-series-three-s-copy",
        "LRH Executive Directives, Series Three",
        "LRH EDs 3",
    ),
    (
        "introduction-to-scientology-ethics-1968-first-edit",
        "Introduction to Scientology Ethics, 1968 first edition",
        "Ethics 1968",
    ),
    (
        "technical-bulletins-1954-56-s-copy",
        "Technical Bulletins 1954-56",
        "TB 1954-56",
    ),
    (
        "technical-bulletins-1957-59-s-copy",
        "Technical Bulletins 1957-59",
        "TB 1957-59",
    ),
    (
        "technical-bulletins-1960-61-s-copy",
        "Technical Bulletins 1960-61",
        "TB 1960-61",
    ),
    (
        "technical-bulletins-1962-64-s-copy",
        "Technical Bulletins 1962-64",
        "TB 1962-64",
    ),
    (
        "technical-bulletins-1965-69-s-copy",
        "Technical Bulletins 1965-69",
        "TB 1965-69",
    ),
    (
        "technical-bulletins-1970-71-s-copy",
        "Technical Bulletins 1970-71",
        "TB 1970-71",
    ),
    (
        "technical-bulletins-1972-76-s-copy",
        "Technical Bulletins 1972-76",
        "TB 1972-76",
    ),
    (
        "technical-bulletins-1976-78-s-copy",
        "Technical Bulletins 1976-78",
        "TB 1976-78",
    ),
    (
        "technical-bulletins-1978-79-s-copy",
        "Technical Bulletins 1978-79",
        "TB 1978-79",
    ),
    (
        "technical-bulletins-1980-s-copy",
        "Technical Bulletins 1980",
        "TB 1980",
    ),
    (
        "technical-bulletins-1981-82-s-copy",
        "Technical Bulletins 1981-82",
        "TB 1981-82",
    ),
    (
        "technical-bulletins-auditing-series-1965-75-s-copy",
        "Technical Bulletins, Auditing Series 1965-75",
        "TB Auditing 1965-75",
    ),
    (
        "technical-bulletins-case-supervisor-series-1970-75",
        "Technical Bulletins, Case Supervisor Series 1970-75",
        "TB Case Supervisor 1970-75",
    ),
];

pub fn for_folder(folder: &str) -> Option<Book> {
    TABLE
        .iter()
        .find(|(f, _, _)| *f == folder)
        .map(|(_, name, cite)| Book { name, cite })
}

pub fn cite_for_book(name: &str) -> Option<&'static str> {
    TABLE
        .iter()
        .find(|(_, b, _)| *b == name)
        .map(|(_, _, cite)| *cite)
}

pub fn name_for_cite(cite: &str) -> Option<&'static str> {
    TABLE
        .iter()
        .find(|(_, _, c)| *c == cite)
        .map(|(_, name, _)| *name)
}

/// Every book the table names, once each, in table order.
pub fn books() -> Vec<Book> {
    let mut out: Vec<Book> = Vec::new();
    for (_, name, cite) in TABLE {
        let b = Book { name, cite };
        if !out.contains(&b) {
            out.push(b);
        }
    }
    out
}

/// True for the Management Series folders: their copy of an issue is shown first because it is
/// the newer edition, with the R revisions.
pub fn is_management_folder(folder: &str) -> bool {
    matches!(folder, "vol0" | "vol1" | "vol2" | "vol3")
}

pub fn is_management_book(name: &str) -> bool {
    name == MANAGEMENT
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_folder_in_the_cards_folder_is_in_the_table() {
        let dir = crate::card::cards_dir();
        let mut missing: Vec<String> = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                if e.path().is_dir() {
                    if let Some(n) = e.file_name().to_str() {
                        if for_folder(n).is_none() {
                            missing.push(n.to_string());
                        }
                    }
                }
            }
        }
        // The real cards folder may not be on a build machine; then there is nothing to check.
        if dir.is_dir() {
            assert!(missing.is_empty(), "folders with no book: {:?}", missing);
        }
    }

    #[test]
    fn a_folder_maps_to_its_library_book_and_its_citation() {
        let b = for_folder("organization-executive-course-vol-1-s-copy").expect("mapped");
        assert_eq!(b.name, "Organization Executive Course Vol 1");
        assert_eq!(b.cite, "OEC Vol 1");
        assert_eq!(for_folder("vol0").map(|b| b.cite), Some("Vol 0"));
        assert!(for_folder("no-such-folder").is_none());
    }

    #[test]
    fn the_table_is_one_to_one() {
        let mut names: Vec<&str> = TABLE.iter().map(|(_, n, _)| *n).collect();
        names.sort();
        names.dedup();
        let folders: Vec<&str> = TABLE.iter().map(|(f, _, _)| *f).collect();
        let mut f2 = folders.clone();
        f2.sort();
        f2.dedup();
        assert_eq!(folders.len(), f2.len(), "a folder is listed twice");
        // a book may own several folders (the Management Series), a citation may not.
        let mut cites: Vec<&str> = TABLE.iter().map(|(_, _, c)| *c).collect();
        cites.sort();
        cites.dedup();
        assert_eq!(cites.len(), TABLE.len(), "a citation is used for two books");
    }
}
