# Changelog

## Unreleased

### Fixed

- A `break` with nothing drawn below it goes straight down to the exit of
  its loop or `switch`: in `for (;;) if (a--) continue; else break;`, and
  in the last case of a `switch`, `default: break;`. Before, its line made
  a detour to the side and back (a zigzag).
- A `default` that is not the last case is labeled "True" like the other
  cases, and its line comes back up on the right to the start of its body.
  Before, it had no label, started with a stub (`( default )|`) and crossed
  the chain of cases on the left.
- A `continue` in a case of a `switch` inside a `for`, `case 0: continue;`,
  goes down on the right of the cases to the update of the loop. Before, its
  line came back across the chain of cases and went down on the left.

## 2.7.1

### Fixed

- An always-true loop whose body ends with `break`, `for (;;) { x++; break; }`,
  is drawn without a back edge, since it runs once. `for (;;) { break; }`
  adds nothing to the flowchart. Before, it showed a loop that never repeats.
- An always-true loop without `continue` whose body never reaches its end,
  `for (;;) { if (x) break; return 0; }`, is drawn without a back edge too.
  Before, the back edge started below the `Return` symbol.
- In a `switch`, a `break` inside an `if` joins the exit line of the last
  case instead of crossing it.
- Two `goto`, `break` or `continue` lines that run side by side keep a
  blank column between them. Before, they could touch (`||`).
- A `while` or `for` loop whose body never reaches its end,
  `while (a--) if (b) continue; else break;`, has no empty rows below the
  body. Before, its exit line was up to four rows too long.
- A second `goto` to a label that another `goto` already reaches joins
  that one's line. Before, it ended in a short line that went nowhere.
- A `goto`, `break` or `continue` line with no free column beside a
  branch or a loop's back edge opens one, so the lines never touch (`||`).
- A branch that is only a `goto`, `break` or `continue`, `if (x > 9) goto
  retry;`, starts its line at the corner beside the decision. Before, it
  went down three rows first and could turn back up beside itself.
- The exit line of a `do … while` without `break` leaves right below the
  condition, like any decision. Before, it was two rows longer.
- `render file.c` says that the file is C source and that `parse` comes
  first. Before, it only said that the YAML was not a program.
- A `switch` without braces, `switch (c) case 7: return 7;`, is drawn as a
  `switch` with one case. Before, it was a syntax error: the label came out
  as plain text and took the statements after the `switch` with it.

## 2.7.0

### Changed

- `#if`, `#ifdef`, `#ifndef` and `#elif` inside a function are drawn as
  decisions that keep the directive, such as `#ifdef DEBUG`, with the
  `#elif` and `#else` code in the False branch. Before, only the first
  branch was drawn, with a warning.
- A conditional expression used as a statement, `ok ? puts("yes") :
  puts("no");`, is drawn as a decision with one branch for each side.
- `longjmp(env, 1)` and `siglongjmp(env, 1)` end the flow like `exit(1)`:
  nothing follows them.

### Fixed

- A function that returns a function pointer, `int (*pick(int w))(int)`,
  keeps its parameters: `Start: pick(w)`, not `Start: pick()`.
- An empty function, `void f(void) {}`, has one line between its Start and
  Return, not three.

## 2.6.0

### Changed

- A loop whose condition is always true (`for (;;)`, `while (1)`,
  `while (true)`, `do ... while (1)`) is drawn without a decision symbol:
  the body runs straight down, the back edge goes up on the right and each
  `break` leaves through a line on the left. Before, `for (;;)` showed a
  decision "true" with a "False" exit that is never taken. A loop without
  a `break` has no exit.
- `return` from `main` shows its value, as `End: f(x)`, unless it is `0`
  or `EXIT_SUCCESS`. Before, a call in it was lost from the drawing.
- Taking an address keeps its `&`: `p = &d` reads `p <- &d` and
  `swap(&a, &b)` reads as written. A variable that `scanf` fills still
  reads without it (`Read n`); `*p` and casts are still dropped.
- `do { ... } while (0)` is drawn as the body run once, without a
  decision symbol; a `break` or `continue` in it leaves through a line on
  the left.

### Fixed

- `exit(...)`, `_Exit(...)`, `quick_exit(...)` and `abort()` end the flow
  as a terminal symbol, so the code after them is no longer drawn as
  reached from them.
- `render -o main.svg` and `-o main.png` without `-f` write an SVG or a
  PNG, chosen by the extension. Before, they wrote the text drawing into
  the image file. `-f` still wins over the extension.
- A call through a function pointer, `(*fp)(3, 4)`, reads `fp(3, 4)`
  instead of `(fp)(3, 4)`.
- A line break inside a string, `printf("Hello\nWorld")`, reads as a space
  (`"Hello World"`) instead of joining the words.
- A GNU case range, `case 1 ... 5:`, keeps its whole label and no longer
  warns of a syntax error. Before, only its first value was kept.
- The parameters of an old style (K&R) definition, `int add(a, b) int a;
  int b; { ... }`, are no longer lost.
- The body of a `do ... while` that always returns no longer draws a line
  from the terminal symbol into the condition.

### Added

- Samples `resources/c/loop_forever.c`, `resources/c/program_exit.c`,
  `resources/c/do_while_once.c` and `resources/c/functions_kr.c`.

## 2.5.8

### Fixed

- A loop whose body never reaches its end (for example
  `while (n--) continue;`) no longer draws a piece of the back edge that
  hangs below the last `continue`.
- `(void)name;`, which only silences an "unused" warning, is no longer
  drawn as a process symbol.
- `-o -` writes to standard output in `parse` and `render`, instead of
  creating a file named `-`.

### Added

- A warning for an `#if`/`#ifdef` without `#else` inside a function: its
  code is drawn as if the condition were true.
- Sample `resources/c/while_continue.c`.

## 2.5.7

### Fixed

- The documentation of the `c2flowch` crate builds again: a `--help` text
  had `<function>` and `<ext>`, which rustdoc read as HTML tags.

### Added

- `CONTRIBUTING.md`: how to build, the checks a pull request needs and
  how a release is made.
- CI also builds the documentation of the `c2flowch` crate.
- Issue forms for bug reports and ideas, a link to private security
  reports, and a pull request checklist.

## 2.5.6

### Fixed

- Two links in the documentation of the `layout` module pointed to
  private items and were broken on docs.rs.

### Added

- CI builds the library documentation with warnings as errors and checks
  that the `c2flowch-core` dependency follows the workspace version.
- README badges for crates.io, docs.rs and CI.
- API documentation for every public item of `c2flowch-core`; the crate
  warns on missing docs, so the CI documentation check keeps it complete.

## 2.5.5

### Added

- The `c2flowch` and `c2flowch-core` crates are published to crates.io
  by the release workflow (`cargo install --locked c2flowch`).
- `SECURITY.md`: how to report a vulnerability privately and how to check
  a download.
- CodeQL scans the Rust sources and the workflows.

### Changed

- The embedded IBM Plex Mono fonts moved from `resources/fonts` to
  `crates/cli/fonts`, with the text of their license (`OFL.txt`).

## 2.5.4

### Added

- Release archives carry a build provenance attestation:
  `gh attestation verify <file> -R airvzxf/c2flowch` checks that the
  release workflow of this repository built them. The README has a new
  "Install" section that shows how.
- `rust-version = "1.88"`: Cargo reports the minimum Rust version
  instead of a compile error, and CI tests the workspace with it.

### Security

- The workflows pin every GitHub Action to a commit SHA; Dependabot
  keeps the SHAs up to date.

## 2.5.3

### Changed

- PNG output uses resvg 0.50, which shapes and reads fonts with
  harfrust and skrifa instead of the unmaintained rustybuzz and
  ttf-parser (RUSTSEC-2026-0206, RUSTSEC-2026-0192). The 36 samples
  render to the same PNG bytes as with resvg 0.47.

### Security

- memmap2 0.9.12 and rustix 1.1.6 fix RUSTSEC-2026-0186 and
  RUSTSEC-2026-0486.
- CI runs `cargo audit --deny warnings` on every pull request, on
  `main` and once a week.

## 2.5.2

### Added

- Links to the demo show a preview image: a C program next to its
  flowchart.

### Security

- The demo sends a Content-Security-Policy and other security headers
  (`web/src/_headers`): it runs only its own scripts and WebAssembly,
  fetches only its own files and cannot be framed.

### Changed

- Dependencies updated: anyhow 1.0.105, clap 4.6.10, serde 1.0.229,
  unicode-width 0.2.3, assert_cmd 2.2.2 and tempfile 3.27.0.
- Dependabot opens weekly pull requests for GitHub Actions and Cargo
  dependencies.

## 2.5.1

### Added

- `scripts/cloudflare-build.bash` builds the browser demo on a machine
  that only has `cc`, `curl` and `tar`, such as the Cloudflare Pages
  build image. The demo is online at <https://c2flowch.rovisoft.net/>.
- The demo has an icon, a description and Open Graph tags for link
  previews, and a "Page not found" page for unknown paths.
- The release workflow checks that <https://c2flowch.rovisoft.net/>
  serves the released version.

### Fixed

- Browsers and caches no longer keep old files of the demo after a
  deployment: every asset URL carries `?v=<version>-<commit>`.

## 2.5.0

### Added

- WebAssembly: the new `c2flowch-wasm` crate exposes `parse`,
  `parseFiles`, `render` (ASCII or SVG), `validate` and `version` to
  JavaScript through wasm-bindgen. They work on the YAML text of a
  program, like the command line. `scripts/build-wasm.bash` builds the
  package for the web, Node.js or bundlers, and every release attaches
  `c2flowch-wasm-vX.Y.Z.tar.gz`.
- A browser demo in `web/`: type C code, choose the level of detail and
  the language, see the flowchart as SVG or text, edit the YAML, and
  download the result. Everything runs in the browser.
- CI builds the WebAssembly package and checks that it draws every
  sample in `resources/c` exactly like the command line.

### Changed

- tree-sitter-c 0.24.2, which builds for `wasm32-unknown-unknown`.

## 2.4.0

### Added

- Multiple files: `parse main.c list.c util.c` reads several C files of
  one program into a single YAML. A call to a function defined in any
  of the files is a call symbol, every function gets its own flowchart
  (`main` first, then what it calls, then the rest in file order), and
  the global variables of every file are drawn in `main`. Warnings name
  the file they belong to. When two files define a function with the
  same name, the first one is kept, with a warning. The YAML goes next
  to the first file unless `-o` is given; its title lists the files.
  The library adds `parse_files` and `Source`, and `Warning` gains a
  `file` field.

### Changed

- `extern` variable declarations are no longer drawn as globals: they
  only refer to a variable defined elsewhere.

## 2.3.0

### Added

- Colored text output: `render --color auto|always|never`. Symbol
  outlines are colored by kind (terminators green, processes blue,
  calls cyan, input/output magenta, preparations red, decisions
  yellow); arrows and branch labels are bold. `auto`, the default,
  colors only when the text goes to a terminal and `NO_COLOR` is not
  set; `always` also colors into a file. Without color the output is
  byte for byte the same as before. The library adds
  `render_ascii_color`.

## 2.2.0

### Added

- Global variables: declarations outside of any function are kept in a
  new optional `globals` list of the YAML and drawn at the start of
  `main`, right after its start terminator. They follow `--level` like
  local declarations: a global with a value is a process from level 3,
  one without a value is a preparation from level 4. Function prototypes
  are still ignored, and YAML files without `globals` read as before.

## 2.1.0

### Added

- Long conditions wrap: a decision whose condition is wider than 30
  cells splits it at spaces into up to three lines, on the middle row and
  the rows above and below it, instead of growing one very wide diamond.
  Text and SVG output both wrap the same way; a condition without spaces
  stays on one line.

### Fixed

- `render --help` described the text format as Unicode box drawing; it is
  plain ASCII since 2.0.0.

## 2.0.1

### Changed

- The project is licensed `AGPL-3.0-or-later`: the crates declare it and
  every source file carries an SPDX header.
- YAML is read and written with `serde_norway`, a maintained fork of the
  unmaintained `serde_yaml`; the YAML format does not change.

### Added

- Continuous integration: formatting, Clippy and tests on Linux, macOS and
  Windows for every pull request.
- Release binaries for Linux (x86_64, aarch64), macOS (aarch64) and
  Windows (x86_64), attached to each GitHub release.

## 2.0.0

A rewrite of the parser, the intermediate representation and the layout.

### Breaking changes

- The YAML format changed: it is now a tree of statements per function
  (`functions: [{name, body: [...]}]`) instead of a graph of nodes and
  edges. YAML files written by 0.x must be generated again with `parse`.
- The library API changed: `parse`, `render_ascii`, `render_svg`,
  `validate` and `layout::layout` replace `parser::parse_source`,
  `render::render_flowchart` and `render::render_svg`.
- `--lang` accepts only `en` and `es`; other values are an error instead of
  falling back to English.
- Status messages go to standard error, so standard output carries only the
  drawing.
- The text output and the labels use only ASCII characters, so they look
  the same in every terminal, editor and font: lines are `-`, `|` and `+`,
  arrowheads are `v ^ < >`, decisions are drawn with `/ \ < >`, and labels
  write `<-`, `!=`, `<=` and `>=` instead of Unicode symbols.

### Fixed

- Statements in bodies without braces (`if (x) y = 0;`, `while (c) i++;`)
  were dropped.
- `continue` was ignored and left duplicated edges.
- An `if` whose branches end in `return` got an extra "False" edge and an
  unreachable end symbol.
- `goto` and labels were dropped, together with the statement after the
  label.
- A function was drawn as a subroutine when its name ended another name
  (`sum` inside `checksum(`).
- Without `main`, the function drawn was chosen at random.
- Text inside string literals was taken for code (`"printf("`).
- Levels 1–3 and 4–5 gave the same result.
- Renaming a node id in the YAML collapsed the whole drawing without an
  error.

### Added

- `switch`: grouped `case` labels, `default` anywhere, `break` inside nested
  statements.
- `strcmp`/`strncmp` comparisons, `&&`/`||`/`!` as words, casts and pointer
  syntax removed from labels.
- Warnings for syntax errors, `#if/#else` inside functions and anything that
  cannot be drawn.
- Junction dots in SVG; crossings drawn without a junction.
- Snapshot tests for every file in `resources/c`, layout invariant tests and
  CLI tests.
