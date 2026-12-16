# Contributing

Thanks for helping. This file covers how changes get in. For how the repository is organized, see the [README](README.md) and [docs/DESIGN.md](docs/DESIGN.md).

## Before you start

- Check [docs/ROADMAP.md](docs/ROADMAP.md) and the open issues. If what you want is not there, open an issue first.
- One topic per pull request. Small ones get reviewed faster.

## Branches

Work on a short lived branch from `main` with a plain name. Rebase on `main` before asking for review.

## Commits

Keep them short and plain, written like a person explaining the change to a colleague.

- Subject line in the imperative, under 60 characters, no period at the end. For example `Add NIF check digit validation` or `Fix stable id on cluster split`.
- If the change needs context, leave a blank line and write two or three sentences about why. Skip the body when the subject says it all.
- No prefixes, tags, emojis or generated summaries. No trailers except `Signed-off-by`.
- One logical change per commit. Squash fixup commits before merging.

## Checks

Run these before pushing a branch. CI runs the same, and also checks that `small` gives the same bytes on Linux, macOS and Windows.

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check
```

The end to end test needs a fita binary: `FITA_BIN=../fita/target/release/fita cargo test --release -p fita-bench-run -- --ignored`.

## Changing the generator

The numbers of fita improve by changing fita (its rules, its mapping suggestion, its packs), never the generator. A change to what the generator writes is fine when it makes the data more like real data; it raises `GEN_VERSION` in `crates/fita-bench-gen/src/lib.rs`, and fita's `bench/baseline.json` is taken again in a commit of its own that says why. Every random choice comes from the ChaCha8 streams seeded in `generate`: no `thread_rng`, no `HashMap` order, nothing that depends on the machine.

## Pull requests

The description answers three things in plain sentences. What changes, why, and how you tested it. A pull request merges when CI is green and a maintainer approves it. Only maintainers push to `main`.

## Data

Test data is synthetic. Never commit real company names, tax ids, emails, phones, addresses or credentials. Word lists in `crates/fita-bench-gen/data/words/` hold generic words, frequent surnames and given names, and real postcodes, which are not personal data; generated datasets are never committed.
