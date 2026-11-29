# Set up the Policy Engine by hand

This guide is for someone who has never used a terminal. You will install one tool (Rust), make
sure a small database program is present, download the program, build it, and run a short demo
with invented sample cards. It takes about 15 minutes.

If you would rather let an AI assistant do it, use [SETUP-WITH-AI.md](SETUP-WITH-AI.md) instead.

**One limit, stated first:** this program runs on **macOS and Linux**. On Windows it runs only
inside WSL (Windows Subsystem for Linux), not in PowerShell, because it looks for the `sqlite3`
program at the standard Unix location. If you are on Windows without WSL, stop here.

## 1. What a terminal is

A terminal is a text window where you type a command and press Enter. The command runs on your
own computer. That is all it is: a place to type instructions instead of clicking buttons.

You will copy one line at a time from this page, paste it into the terminal, and press Enter.
Wait for the line to finish before you paste the next one.

How to paste into the terminal:

- **Mac:** Command-V.
- **Linux:** Control-Shift-V (plain Control-V often does something else in a terminal).
- **WSL on Windows:** right-click inside the window, or Control-Shift-V.

Words used in this guide:

- **Command:** a line of text you type and run.
- **Folder** and **directory** mean the same thing.
- **Path:** the address of a file or folder, such as `target/release`.
- **`cargo`:** the Rust building tool. It turns the program's source code into a program your
  computer can run.
- **`sqlite3`:** a small program that reads SQLite database files. This program uses it,
  read-only, to read your library. It is already on macOS. On Linux you may need to install it.
- **Card:** a small JSON file describing one policy issue: its title, date, pages, and the lines
  it is built from.
- **Library:** your own SQLite database of book pages. The demo uses a tiny synthetic one, made
  of invented text, so you can try the program before you have your own.

If a command asks for your password, type it and press Enter. Nothing appears on screen while
you type a password. That is normal.

## 2. Open the terminal

- **Mac:** open Finder, then Applications, then Utilities, then Terminal. Or press Command-Space,
  type `Terminal`, and press Enter.
- **Linux:** press Control-Alt-T, or open your applications menu and choose Terminal.
- **Windows with WSL:** open the Start menu, type `Ubuntu` (or your WSL distribution's name), and
  press Enter. Run every command below inside that window.

Keep the window open. You will use it for every step.

## 3. Check for sqlite3

```
sqlite3 --version
```

What success looks like: a line such as `3.45.1 2024-01-30 ...`. Any version is fine.

If you see `command not found`:

- **macOS:** this should not happen; `sqlite3` comes with macOS. If it does, install the Xcode
  Command Line Tools with `xcode-select --install` and try again.
- **Ubuntu or Debian (including WSL):** ask before using `sudo`, then run:

  ```
  sudo apt update
  sudo apt install sqlite3
  ```

  Then run `sqlite3 --version` again.

## 4. Install Rust

Rust is the tool that builds this program. You install it once.

Check whether it is already there:

```
cargo --version
```

What success looks like: a line such as `cargo 1.89.0 (abcdef 2025-01-01)`. Any recent version
works for this program.

If you see `command not found` or `not recognized`, install Rust:

- **Mac and Linux:** run this line. It downloads the small official installer from rustup.rs and
  runs it.

  ```
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
  ```

  When it asks, press Enter to accept the default installation. If you would rather read the
  instructions first, open <https://rustup.rs> in a browser and follow them there.

- **Windows with WSL:** run the same Mac/Linux command inside the Ubuntu window.

After installing, **close the terminal and open a new one**. A new window is needed so it can
find the new tool. Then check again:

```
cargo --version
```

## 5. Get the program

Pick one of these two ways.

**Way A — download a ZIP (easiest if you do not have git):**

1. Open <https://github.com/treekinglucas/ksw-policy-engine> in a browser.
2. Click the green **Code** button, then **Download ZIP**.
3. Unzip the file. On a Mac, double-click it.
4. A folder appears, usually named `ksw-policy-engine-main`.

**Way B — use git:**

```
git clone https://github.com/treekinglucas/ksw-policy-engine.git
```

Now go into the program's folder. In the command below, replace the name with the folder you
actually have:

```
cd ksw-policy-engine
```

`cd` means "change directory": go into that folder.

Check that you are in the right place:

- **Mac and Linux:** `ls`
- **WSL:** `ls`

You should see `README.md`, `Cargo.toml`, and folders named `src`, `examples` and `scripts`.
If you do not, use `cd` again with the correct folder name.

## 6. Build it

```
cargo build --release
```

This turns the source code into a program. The first build takes about one to two minutes. This
program has no outside libraries, so the build does not need the package registry. You will see
lines beginning `Compiling`, then a final line.

What success looks like:

```
Finished `release` profile [optimized] target(s) in 46.53s
```

The program is now at `target/release/policy-engine` on Mac and Linux.

If the build stops with an error about a linker or `cc`, your computer is missing a C compiler.
The fix is in the Troubleshooting section below.

## 7. Check it (optional, about one minute)

```
cargo test
```

This runs the program's own tests. You will see many lines, ending with a summary.

What success looks like: every summary line says `test result: ok.` and `0 failed`.

If any test fails, stop and read the Troubleshooting section.

## 8. Run the twenty-second demo

The `examples` folder has two sample cards and a script that makes a tiny synthetic library. The
text in it is invented placeholders, not policy.

Make the synthetic library:

```
./scripts/make-fixture-library.sh
```

What success looks like:

```
wrote .../examples/library.db (synthetic fixture; invented text only)
```

Build the index from the two sample cards:

```
./target/release/policy-engine --cards examples/cards --library examples/library.db index
```

What success looks like: a line beginning `policy-engine index — 2/2 cards indexed`, then a
`quote gate — ... 0 marked "quote not found"` line, then a reachability line.

Run your first search:

```
./target/release/policy-engine --cards examples/cards --library examples/library.db find "sample alpha"
```

What success looks like:

```
policy-engine find "sample alpha" — 2 issue(s); every quote is the card's verbatim line with its printed page.

1. HCO PL 1 JANUARY 2000 — SAMPLE ISSUE ALPHA — Vol 0 p. 383–384
   one line (ours): Sample issue, sample line.
   • "Sample rule line one." (p. 384)
   card: vol0/0383-sample-alpha.json
...
```

Read a whole printed page from the synthetic library:

```
./target/release/policy-engine --cards examples/cards --library examples/library.db page 0 383
```

What success looks like: a line `Vol 0 printed p. 383 (library page 415) — Management Series`,
then the three invented lines on that page.

Check a described action against the steps in a card:

```
./target/release/policy-engine --cards examples/cards --library examples/library.db check --who "a beginner" --act "send the sample notice"
```

What success looks like: one line for each required step, marked `[MET]` or `[OPEN]`. In this
demo the last step is `[MET]` because the act uses its words.

That is the whole demo. The `index` command also wrote three small files in the program folder:
`index.tsv` (the index), `QUOTE-NOT-FOUND.md` (a report; empty of problems here) and
`joined-keys.txt`. They are the program's working files and are ignored by git.

## 9. Use it with your own cards and your own library

The demo proves the program runs. Real use needs two things you supply:

1. **Your cards**, one JSON file per issue, in the format described in
   [`docs/CARD-FORMAT.md`](docs/CARD-FORMAT.md). Put them in a folder.
2. **Your library**, a SQLite database with a `lib(book, page, section, content)` table, holding
   the pages of books you lawfully own.

Then point the flags at them:

```
./target/release/policy-engine --cards /path/to/your/cards --library /path/to/your/library.db index
./target/release/policy-engine --cards /path/to/your/cards --library /path/to/your/library.db find "the words you want"
```

The quote gate checks every quoted line in every card against the stated page in your library. A
card whose quote is not found is **kept** in the index and marked `quote not found`; it is never
dropped. That report tells you which cards need correcting before anyone cites them.

## 10. The local HTTP door (optional)

```
./target/release/policy-engine --cards examples/cards --library examples/library.db serve
```

It listens on `127.0.0.1:7717` only. Another program on the same computer can ask it:

```
curl "http://127.0.0.1:7717/health"
curl "http://127.0.0.1:7717/find?q=sample+alpha"
```

Press Control-C in the terminal to stop it. Control-C means "stop this program"; it is safe.

## 11. Where your files live

- The program and its source are in the folder you downloaded.
- The built program is inside that folder at `target/release/policy-engine`.
- The demo's synthetic library is `examples/library.db`; the index working files are in the same
  folder. All of them are inside the program folder and can be deleted without touching anything
  else.
- Nothing was installed system-wide. No account, no telemetry, no network calls. The HTTP door
  listens only on your own machine.

## 12. Troubleshooting

**`cargo: command not found` or `cargo is not recognized`.**
Rust is not installed, or the terminal was open before Rust was installed. Close the terminal,
open a new one, and run `cargo --version` again. If it still fails, repeat step 4.

**`sqlite3: command not found`.**
The database program is missing. On Ubuntu or Debian (including WSL), ask before using `sudo`,
then run `sudo apt install sqlite3`. On macOS it should be present; if not, run
`xcode-select --install`.

**`could not start sqlite3` or `sqlite3 said: ...`.**
The program found the database program but could not read the file. Check that the path after
`--library` points at a real `.db` file, and that it has a table named `lib`. The demo's
`examples/library.db` is made by `./scripts/make-fixture-library.sh`; if you deleted it, run that
script again.

**The build stops with `linker 'cc' not found` or an `xcrun` error.**
The computer has no C compiler, which Rust needs for the final link.
On a Mac, run `xcode-select --install` and accept the install.
On Ubuntu or Debian, ask before using `sudo`, then run `sudo apt install build-essential`.

**`permission denied` when you run the program.**
You are probably in the wrong folder, or you typed the program's name without `./`. Use exactly
`./target/release/policy-engine ...` from the program's folder.

**`find` returns nothing.**
No card holds all the words you typed. Try fewer words, or a word from a card's title or text.
Check that `--cards` points at the folder that holds your `.json` cards; the `index` command's
first line also says how many cards it could read.

## 13. How to uninstall

1. Delete the program's folder. That removes the program, the source, the demo library and the
   index working files.
2. If you also want to remove Rust, run `rustup self uninstall`. Only do this if you do not need
   Rust for another project.
3. If you installed `sqlite3` only for this program and want it gone, ask before removing it:
   `sudo apt remove sqlite3`. It is a small, common program and can stay without harm.

There is no system service, no login item, and no hidden folder.
