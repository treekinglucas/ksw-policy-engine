# Set up the Policy Engine with an AI assistant

This file is written for an AI agent — for example, Claude Code or another assistant that can
run commands on the human's computer. The human can paste the prompt in the next section and
hand the work over.

## For the human: the prompt to paste

Copy this into your AI coding assistant:

```
Please set up ksw-policy-engine on my computer by following the file SETUP-WITH-AI.md at https://github.com/treekinglucas/ksw-policy-engine. Explain each step to me in plain words, and stop and ask me before installing anything or changing my system settings.
```

If your assistant is already working inside a copy of this repository, tell it: "Follow
SETUP-WITH-AI.md in this repository."

## For the AI agent: read this first

You are setting up a small, dependency-free Rust program on the human's own computer. The
program indexes policy cards and reads the human's own library database. It puts policy into
software: **indexed, found, applied and checked**, with no model, no network and no AI inside it.
It ships no policy text of its own.

Follow the steps in order. Before each step, say in plain words what you are about to do and
why. If a step fails, stop, show the exact error, and explain it plainly. Never report success
for something you did not see work.

### Safety rules (do not skip)

1. **Only this computer.** Work on the human's own machine. Do not connect to any other machine,
   server or account.
2. **Ask before installing.** Ask the human before installing Rust, git, sqlite3, a compiler or
   anything else, and before changing any system setting.
3. **Never use `sudo` unless the human explicitly agrees.** On Windows, do not change system
   settings without agreement.
4. **Send nothing anywhere.** The program has no telemetry and makes no network calls. Do not add
   analytics, accounts, crash reporting, or any "phone home" step. Do not upload the human's
   cards or library.
5. **Do not edit the source or the cards.** Your job is to install, build and run them. If the
   human wants a change, that is a separate task.
6. **Do not invent policy text.** The demo uses synthetic, invented cards from `examples/`. Never
   present them as real policy. Real use reads the human's own cards and their own library.
7. **Tell the truth about the result.** If the build, a test or the demo fails, say so with the
   exact output.

### Platform limit — check this before anything else

This program runs on **macOS and Linux**. It runs on Windows only inside **WSL** (Windows
Subsystem for Linux), because it calls the `sqlite3` program at `/usr/bin/sqlite3`.

If the human is on Windows without WSL, stop and tell them plainly: this program is not
supported in native Windows yet; it can run in WSL if they already use it. Do not try to fake a
Windows path or edit the program.

### What the program is

`policy-engine` reads two things the human supplies:

1. **Cards:** one small JSON file per issue, holding the issue's title, date, volume, printed
   pages, and the lines it is built from, each with its page.
2. **A library:** a SQLite database of the books' pages (a `lib` table with `book`, `page`,
   `section`, `content`).

It can index the cards, find the issues that match words, say what policy governs an action,
check a described action against the required steps (MET or OPEN), read a whole printed page,
and open a local HTTP door on 127.0.0.1. Every quote it prints is the card's own line with its
printed page, and the quote gate checks each quoted line against the human's library.

## Steps

### 1. Ask the human two things

- Which operating system is this: macOS, Linux, or Windows (and if Windows, is WSL already
  installed)?
- Where should the program live? A folder in their home folder is fine. If they do not care,
  use `~/Projects` on macOS/Linux or inside WSL.

### 2. Check the operating system and the tools

Run and record:

- macOS: `sw_vers` and `uname -m`
- Linux/WSL: `uname -a`
- Windows PowerShell: `$PSVersionTable.PSVersion` and `[System.Environment]::OSVersion`

If this is native Windows (not WSL), stop here and explain the platform limit above.

Then check:

```
sqlite3 --version
git --version
cargo --version
rustc --version
```

`sqlite3` must be present. If it is missing:

- macOS: `xcode-select --install` should provide it; ask first.
- Ubuntu/Debian/WSL: ask, then `sudo apt update && sudo apt install sqlite3`.

### 3. Install what is missing (ask first)

If git is missing:

- macOS: `xcode-select --install` (this also installs the C compiler Rust needs).
- Ubuntu/Debian/WSL: ask, then `sudo apt install git build-essential`.
- Windows (only inside WSL): use the Ubuntu command above.

If Rust is missing, ask the human, then:

- macOS/Linux/WSL: `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh`, then accept
  the default. Or point the human at <https://rustup.rs>.
- Native Windows: stop; this program is not supported there.

After installing, **open a new shell** and check `cargo --version` again. Tell the human what was
installed and where.

### 4. Get the program

Choose the folder from step 1, then:

```
git clone https://github.com/treekinglucas/ksw-policy-engine.git
cd ksw-policy-engine
```

If the human downloaded a ZIP instead, unzip it, `cd` into the unzipped folder, and continue.
The folder must contain `Cargo.toml`, `examples` and `scripts`. Check with `ls`.

### 5. Build it

```
cargo build --release
```

The first build takes one to two minutes. This program has no outside libraries, so the build
does not need the package registry. Show the last few lines to the human.

Success is a line such as:

```
Finished `release` profile [optimized] target(s) in 46.53s
```

The program is now at `target/release/policy-engine`.

If the build fails with a linker error, see "Common errors" below. Do not continue past a
failed build.

### 6. Run the tests

```
cargo test
```

Success is every summary line saying `test result: ok.` with `0 failed`. Show the human one
summary line. If any test fails, stop and report the failure with its output.

### 7. Run the twenty-second demo and show the result

The demo uses two synthetic cards and a synthetic library made of invented placeholder text. Say
this plainly to the human before you run it: **the demo text is not policy.**

```
./scripts/make-fixture-library.sh
./target/release/policy-engine --cards examples/cards --library examples/library.db index
./target/release/policy-engine --cards examples/cards --library examples/library.db find "sample alpha"
./target/release/policy-engine --cards examples/cards --library examples/library.db page 0 383
./target/release/policy-engine --cards examples/cards --library examples/library.db check --who "a beginner" --act "send the sample notice"
```

Show the human the output of all five commands. Explain in plain words:

- **make-fixture-library.sh** made a tiny SQLite database of invented sample lines.
- **index** read the two sample cards and checked every quoted line against that database. The
  `quote gate` line says 9 quoted lines were checked and 0 were marked `quote not found`.
- **find** matched the words "sample alpha" and listed the issues, with each quote's printed page.
- **page** read one whole printed page from the synthetic library.
- **check** listed each required step as MET or OPEN against the described action; the last step
  is MET because the action uses its words.

If `index` says `no card could be read from ...`, or says `0/2 cards indexed`, stop: the
`--cards` path is wrong. If it says a card is `quote not found`, that is the quote gate working;
in this demo it should be 0.

### 8. Explain what each step did

Keep it short and plain:

- **Rust / cargo** is the tool that builds the program from source.
- **`cargo build --release`** made an optimised program in the `target` folder.
- **`cargo test`** ran the program's own checks.
- **Cards** are the human's notes about issues; the program reads them, never writes them.
- **The library** is the human's own database of book pages, opened read-only.
- **The quote gate** checks every quoted line against the stated page; a card whose quote is not
  found is kept and marked, never silently corrected or dropped.
- **Nothing was installed system-wide.** Everything is inside the downloaded folder.

### 9. Tell the human where files live and how to use it later

- Program folder: the cloned or unzipped folder.
- Built program: `target/release/policy-engine` inside that folder.
- Demo library: `examples/library.db`; index working files: `index.tsv`,
  `QUOTE-NOT-FOUND.md`, `joined-keys.txt` in the program folder. All are safe to delete; they are
  regenerated by `index`.
- Real use:
  `./target/release/policy-engine --cards /path/to/cards --library /path/to/library.db index`,
  then `find`, `for`, `check`, `card` or `page` with the same flags.
- Local HTTP door: `serve` listens on 127.0.0.1:7717; stop it with Control-C.
- The card format is in `docs/CARD-FORMAT.md`.

### 10. Uninstall

1. Delete the program's folder. That removes the program, the demo library and the index files.
2. Optionally, if the human does not need Rust for anything else, run `rustup self uninstall`.
   Ask first; it removes Rust for every project.
3. If `sqlite3` was installed only for this program, ask before removing it. It is small and
   common; it can stay without harm.

### 11. Common errors and what to do

| Error | Plain meaning | Fix |
|---|---|---|
| `cargo: command not found` / `not recognized` | Rust is not installed, or this terminal predates the install | Open a new terminal; if it still fails, install Rust (step 3) |
| `sqlite3: command not found` | The database program is missing | macOS: `xcode-select --install`; Ubuntu/Debian/WSL: `sudo apt install sqlite3` (ask first) |
| `could not start sqlite3` or `sqlite3 said: ...` | The database program is present but the file could not be read | Check the `--library` path and that it has a `lib` table; rerun `make-fixture-library.sh` for the demo |
| `linker 'cc' not found` or an `xcrun` error | The computer has no C compiler for the final link | macOS: `xcode-select --install`; Ubuntu/Debian: `sudo apt install build-essential` (ask first) |
| `no card could be read from ...` or `0/2 cards indexed` | The `--cards` path is wrong | Run from the program's folder, or pass the full path to `examples/cards` |
| `find` returns nothing | No card holds all the words, or `--cards` is wrong | Try fewer words; check the `--cards` folder and the card count in the `index` line |
| `permission denied` | Wrong path, or the program was typed without `./` | Run `./target/release/policy-engine ...` from the program's folder |

## What to report to the human at the end

- The operating system and the Rust version.
- The `sqlite3` version.
- The folder where the program was installed.
- The build result and the test result, with the summary lines you saw.
- The demo output: the `index` line, the `find` result, the `page` result, and one `check` line.
- How to run it later with the human's own cards and library, and how to uninstall it.

Only say "it works" if you saw the demo's `find` print its issue list in front of you.
