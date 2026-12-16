# fita-bench

[![CI](https://github.com/Fita-data/fita-bench/actions/workflows/ci.yml/badge.svg)](https://github.com/Fita-data/fita-bench/actions) [![License](https://img.shields.io/badge/license-Apache--2.0-blue)](LICENSE) [![Docs](https://img.shields.io/badge/docs-fita-243554)](https://fita-data.github.io/fita-docs/)

The benchmark of [fita](https://github.com/Fita-data/fita). It makes up Spanish companies, spreads them over four sources with the errors real master data has, runs fita on them and scores the result against the truth, so every change to matching is judged with numbers.

Every company, tax id, email, phone and account here is invented. Tax ids and IBANs have valid check digits but belong to no one; emails use `.example` domains.

## Run it

With Rust and a fita binary:

```sh
cargo run --release -p fita-bench-run -- run --dataset small --fita path/to/fita
```

It generates the dataset (or takes it from `~/.cache/fita-bench`), makes a fita project with `fita init --from` for each source without touching the suggested mapping, copies the starting rules in [`projects/default/rules.yaml`](projects/default/rules.yaml), runs `fita run`, exports the groups, scores them and writes `results/<fita version>/small.json` with the metrics, the time of each phase, the peak memory and the machine.

| Dataset | Records | Entities | Runs |
| --- | --- | --- | --- |
| `small` | 10,000 | about 4,100 | on every fita pull request |
| `medium` | 200,000 | about 82,000 | nightly in fita |
| `large` | 1,000,000 | about 409,000 | nightly for speed, and before each release |
| `xlarge` | 5,000,000 | about 2,000,000 | by hand |

Each dataset is a file in [`datasets/`](datasets) and the seed is fixed, so the same command always gives the same bytes, on any machine: CI checks it on Linux, macOS and Windows.

## What it measures

The generator writes four sources:

| Source | File | Like |
| --- | --- | --- |
| `erp` | `erp.csv`, `;` separated, windows-1252 | the system of record, upper case, few errors |
| `crm` | `crm.xlsx` | typed by sales people, missing fields, English column names |
| `ecommerce` | `ecommerce.csv` | customers typing their own data, many self-employed people, tax id often missing |
| `billing` | `billing.csv` | tax ids and bank accounts checked, names less so |

An entity is in one to four of them, and about 5 % are twice in the same source. Each source has an error profile in [`profiles/`](profiles): typos, legal form variants (`S.L.`, `SL`, `Sociedad Limitada`), abbreviations, case and accents (and text decoded with the wrong encoding), address formats, tax id noise (dashes, missing letter, placeholders like `B00000000`, the tax id of another company), missing values, phone formats, email changes, contacts shared through an agency, look-alike companies and companies that moved.

Two of those are traps: companies made to look alike that are not the same. `name_collisions` are twins with almost the same name and another tax id; `shared_contacts` are clients of one agency that give the agency's email and phone. The count of trap pairs joined must be 0.

The scorer gives pair precision, recall and F1, B-cubed, the share of entities rebuilt exactly, the adjusted Rand index, splits, merges and traps joined. Pairs fita leaves for review are counted twice: as not joined ("unreviewed") and as decided right ("perfect review"), so manual work is not hidden. The definitions are in [docs/DESIGN.md](docs/DESIGN.md#scorer).

## Results of fita 0.1

On `medium` (200,002 records), on an Apple M4 Pro:

| Tool | Pair precision | Pair recall | Pair F1 | Trap pairs joined | `run` seconds | Peak memory |
| --- | --- | --- | --- | --- | --- | --- |
| fita 0.1.0, unreviewed | 0.9766 | 0.9515 | 0.9639 | 0 | 3.3 | 361 MiB |
| Splink 4.0.17, tutorial setup | 0.9535 | 0.9674 | 0.9604 | 625 | 40.3 | 4.6 GB |

On `small` Splink has the better F1 (0.9710 against 0.9605) and joins 37 trap pairs. All the numbers, `large` included, and what the comparison does not measure are in [docs/RESULTS.md](docs/RESULTS.md).

## Score another tool

The scorer reads any CSV with `source`, `source_id` and `cluster_id`, so other tools are scored by the same code:

```sh
cargo run --release -p fita-bench-gen -- --dataset small --out small
# run your tool on small/*.csv and small/crm.xlsx, write groups.csv
cargo run --release -p fita-bench-score -- --truth small/truth.csv \
  --predicted groups.csv --traps small/traps.csv
```

Add `--review pairs.csv` (`left,right` as `source/source_id`) if the tool leaves pairs for people, and `--output json` for the JSON. [`comparisons/splink/run.py`](comparisons/splink/run.py) is an example, run with `fita-bench run --compare splink`.

## Add an error profile

A profile is a YAML file in `profiles/` with a probability for each of the twelve errors:

```yaml
name: erp
errors:
  typos: 0.02
  legal_form_variants: 0.30
  # …the other ten
```

Point a source of a dataset at it with `profile:` in `datasets/<name>.yaml`, or try it once with `fita-bench-gen --dataset small --profile my-profile.yaml --out out`, which replaces the profile of the same name. A new kind of error goes in `crates/fita-bench-gen/src/noise.rs`. Changing what the generator writes raises `GEN_VERSION`, and the baseline in fita is taken again: the numbers improve by changing fita, never the generator.

## Layout

```
crates/
  fita-bench-gen     the generator, binary fita-bench-gen
  fita-bench-score   the scorer, binary fita-bench-score
  fita-bench-run     the runner, binary fita-bench
datasets/            sizes, sources and traps of each dataset
profiles/            error profiles
projects/default/    the starting rules fita runs with
comparisons/splink/  the Splink script and its fixed requirements
results/             results by fita version
docs/                DESIGN.md, RESULTS.md, ROADMAP.md
```

## License

Apache-2.0. See [LICENSE](LICENSE).
