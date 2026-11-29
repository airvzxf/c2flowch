# Contributing to c2flowch

Bug reports, ideas and pull requests are welcome. For a security problem,
follow [SECURITY.md](./SECURITY.md) instead of opening a public issue.

## Bug reports

Include the C code (the smallest piece that shows the problem), the
command you ran, the level of detail, and what you expected to see. The
output of `c2flowch --version` helps too.

## Build and test

You need Rust 1.88 or later (`rust-version` in `Cargo.toml`).

```bash
cargo build
cargo test                      # unit, snapshot and CLI tests
cargo insta review              # review changed snapshots
bash scripts/pipeline.bash      # render every file of resources/c
```

The WebAssembly build needs `clang` and `wasm-bindgen-cli`; see the
WebAssembly section of the [README](./README.md#webassembly).

## Before a pull request

Run the same checks as CI:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
RUSTDOCFLAGS='-D warnings' cargo doc -p c2flowch -p c2flowch-core -p c2flowch-wasm --no-deps --locked
cargo test --workspace --locked
bash scripts/pipeline.bash      # then look at the drawings it writes in resources/
```

- **New C samples:** a file added to `resources/c` becomes a test case.
  Accept its snapshots with `cargo insta review` and commit them with the
  C file. The drawings that `pipeline.bash` writes in `resources/` are
  ignored by git.
- **Changed drawings:** if a snapshot changes, explain why in the pull
  request; a drawing that changes by accident is a bug.
- **Public API:** every public item of `c2flowch-core` needs a doc
  comment; the crate warns on missing docs and CI treats warnings as
  errors.
- **CLI help:** the doc comments of the CLI are also its `--help` text.
  Write placeholders like `<name>` in backticks, or rustdoc reads them as
  HTML tags.
- **CHANGELOG:** add a line to the `Unreleased` section of
  [CHANGELOG.md](./CHANGELOG.md) for every change a user can notice.
- **Commit messages:** follow [Conventional Commits](https://www.conventionalcommits.org/)
  (`feat:`, `fix:`, `docs:`, `ci:`, `chore:`...). Pull requests are
  squash merged, so the title of the pull request becomes the commit
  message.

## Dependencies

Dependabot proposes updates every week. `tree-sitter` and
`tree-sitter-language` are pinned on purpose for the WebAssembly build;
[PROJECT.md](./PROJECT.md#pinned-dependencies) explains when to update
them.

## Releases

Maintainers release from `main`:

1. Set the new version in `Cargo.toml`, both in `[workspace.package]` and
   in the `c2flowch-core` dependency (CI fails if they differ), then run
   `cargo update -w`.
2. Rename the `Unreleased` section of the CHANGELOG to the version.
3. Merge that change as `chore(release): X.Y.Z` and wait for CI.
4. Push a signed tag `vX.Y.Z` and create the GitHub release with the
   CHANGELOG section as notes. The release workflow builds the binaries
   and the WebAssembly package, publishes the crates to crates.io and
   deploys the demo.

## License

By contributing you agree that your contribution is licensed under the
[AGPL-3.0-or-later](./LICENSE), like the rest of the project.
