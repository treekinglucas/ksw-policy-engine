# ksw-policy-engine

## Keeping Scientology Working

One: Having the correct technology.
Two: Knowing the technology.
Three: Knowing it is correct.
Four: Teaching correctly the correct technology.
Five: Applying the technology.
Six: Seeing that the technology is correctly applied.
Seven: Hammering out of existence incorrect technology.
Eight: Knocking out incorrect applications.
Nine: Closing the door on any possibility of incorrect technology.
Ten: Closing the door on incorrect application.

— HCO PL 7 Feb. 65, Keeping Scientology Working Series 1, Management Series Vol 0 p. 12.
This program serves KSW (Keeping Scientology Working) .5 (Applying the technology) and .6 (Seeing that the technology is correctly applied).

A small, dependency-free Rust program that puts the administrative policy of Scientology — the
HCO Policy Letters, HCO Bulletins, Organization Executive Course and Management Series — into
software: **indexed, found, applied and checked**, from one binary with **no model, no network and
no AI inside it**. It runs on your own machine and reads **your own, lawfully obtained copies** of
the materials. It ships no policy text of its own.

The program works on two things you supply:

1. **Policy cards** — one small JSON file per issue, holding that issue's title, date, volume and
   printed pages, and the lines it is built from (rules, procedure steps, products, penalties),
   each line with its page. The card format is in [`docs/CARD-FORMAT.md`](docs/CARD-FORMAT.md).
2. **Your library** — a SQLite database of the books' pages (a `lib` table: `book`, `page`,
   `section`, `content`). The `page` command reads a whole printed page from it; the quote gate
   checks every quoted line against it, so a card can never quietly alter the issue it cites.

## What it does

```
policy-engine index                                  build index.tsv from every card, quote-gated
policy-engine find "<words>" [--n 5]                 the issues that best match
policy-engine for "<post or action>"                 what policy governs it: issues, steps, product, out-policy
policy-engine check --who <name> --act "<what>"       each required step MET or OPEN against the act
policy-engine card <file|issue words>                the whole card, readable
policy-engine page <Vol> <printed page>               the whole printed page from your library
policy-engine serve [--port 7717] [--bind 127.0.0.1]  a local HTTP door: /health /find /for /check /card /page
```

It is built for a person at a desk and for a program that needs to ask "what does policy say about
this, and were all its steps done?". Every answer quotes the card's own line with its printed page;
anything that is the program's own judgment (the synonym table, the MET/OPEN test) is labelled
`(ours)`. The engine **refers to** the issues and never replaces them: open the cited page.

## Use cases

- **An agent about to act on a post.** It asks `policy-engine for "<its action>"` and gets the issues that govern it, their steps and the product, before it acts.
- **An agent or executive checking work done.** `policy-engine check --act "<what was done>"` lists each required step MET or OPEN, so an omitted step is seen before it becomes a problem.
- **A Qual or ethics terminal.** Someone carries out a non-policy; it finds the governing issue and refers the person to the page, never to a summary.
- **A student or staff member.** Find which issue covers a subject and open the whole printed page in their own copy.
- **A program builder.** Another program calls the local HTTP door (`/for`, `/check`) so its own actions carry the issue they apply.

## About the books

The books are not included, to respect their copyright. If you already have your own copy, use it.

Where to get them, in this order:

1. **Bridge Publications**, the official publisher. This is the best place to get new books, and buying there supports the Church. https://www.bridgepub.com · 1-888-885-5005 · info@bridgepub.com
2. **Your local Church of Scientology bookstore.** Most churches sell the books.
3. **If money is truly tight**, used printed copies are sold on secondary markets such as eBay and Amazon, often for about the price of a coffee. Buying a used printed copy is legal. If you can afford it, please buy new from Bridge or your local church.

This software is free. We sell nothing, and earn no commission or referral from Bridge, eBay, Amazon or anyone else. We built it to lower the barriers to the technology: for people far from a church, people without a supervisor nearby, and people short on money.

## Settings (all optional; no private defaults)

Resolution order: command-line flag, then environment variable, then a relative default.

| flag | environment | default | what it is |
|---|---|---|---|
| `--library` | `POLICY_LIBRARY` (or `POLICY_ENGINE_DB`) | `./library.db` | your own library.db, opened read-only |
| `--cards` | `POLICY_CARDS` (or `POLICY_ENGINE_CARDS`) | `./cards` | the folder of policy cards |
| `--index` | `POLICY_INDEX` (or `POLICY_ENGINE_INDEX`) | `./index.tsv` | the index file |
| `--book` | `POLICY_BOOK` (or `POLICY_ENGINE_BOOK`) | `Management Series` | the book `page` reads by default |
| | `POLICY_NOT_INDEXED` | `QUOTE-NOT-FOUND.md` beside the index | the quote gate's report |
| | `POLICY_JOINED` | `joined-keys.txt` beside the index | the issue-label joins, written out |
| | `POLICY_FAILED_LOG` | `<temp>/policy-engine-failed.log` | every skip and failure, one line each |

There is no path pointing at anyone's machine. You point `--library` at your database and
`--cards` at your cards, or put them at `./library.db` and `./cards`.

## How the quote gate works

For every line a card quotes, the gate looks for that line in the book's pages in your library, on
the stated page. If it finds the line, the card is `ok`. If it does not, the card is **kept** in the
index and marked `quote not found`, and the failing line is written to the report — it is never
dropped and never silently corrected. A card marked that way must not be cited as the issue's own
words until a reader fixes it. This is the program's central rule: nothing is deleted; problems are
shown, not hidden.

## Privacy: no telemetry, ever

This software collects no data. No telemetry, no analytics, no tracking, no account, nothing about you or your machine is sent to us or anyone. It makes no network calls; its HTTP door listens only on your own machine (127.0.0.1) unless you choose otherwise. If you see a program sending data out, it is not from this project.

Found a bug? Tell us: open an issue on this repository with what you did and what happened. We read every report. We never ask for your private data.

## Credits and citation

The policy this program indexes was written by **L. Ron Hubbard**. The engine itself ships none of
it; it names and cites the issues by title, date and volume/page — for example HCO PL 23 September
1967, "Non-Existence Formula", *Management Series* Vol 0 p. 383, or HCO PL 14 March 1968,
"Corrected Table of Conditions", *Management Series* Vol 0 p. 437 — and reads the full text at run
time from the user's own library. Any short key quote a card holds is quoted from that copy, with
its page, and checked against it.

ksw-policy-engine — a Neo-Animism project by Lucas Cavazos.

## Build and run

Standard library only; no crates; builds offline. Needs the `sqlite3` command-line program on your PATH (preinstalled on macOS; `apt install sqlite3` on Debian/Ubuntu).

```
cargo build --release
cargo test                     # each test in its own temp folder; fixtures are synthetic
```

A twenty-second demo on the synthetic fixtures in `examples/` (invented text — no policy):

```
./scripts/make-fixture-library.sh                    # writes examples/library.db (synthetic)
./target/release/policy-engine --cards examples/cards --library examples/library.db index
./target/release/policy-engine --cards examples/cards --library examples/library.db find "sample alpha"
./target/release/policy-engine --cards examples/cards --library examples/library.db page 0 383
```

Then point it at your own library and your own cards.

## Licence

MIT — see [`LICENSE`](LICENSE). See [`NOTICE.md`](NOTICE.md) for the trademarks.
