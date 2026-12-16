# Results

Fita 0.1.0 and Splink 4.0.17 on the fita-bench datasets, generator version 1, seed 42. Every number comes from the JSON files in [`results/0.1.0/`](../results/0.1.0), written by `fita-bench run` and scored by `fita-bench-score`, the same code for both tools.

Machine: Apple M4 Pro, 14 cores, 24 GB, macOS. Fita built from the `v0.1` branch.

## Matching

Pair metrics count the pairs of records put in the same group; the definitions are in [DESIGN.md](DESIGN.md#scorer). Fita leaves some pairs for review: "unreviewed" treats them as not joined, which is how fita's output is used until someone looks at them, and "perfect review" as if each were decided right. Splink has no review step at a single threshold.

| Dataset | Tool | Pair precision | Pair recall | Pair F1 | B-cubed F1 | Entities rebuilt exactly | Trap pairs joined |
| --- | --- | --- | --- | --- | --- | --- | --- |
| small (10,003 records) | fita, unreviewed | 0.9732 | 0.9482 | 0.9605 | 0.9781 | 0.9201 | 0 of 896 |
| small | fita, perfect review | 0.9721 | 0.9711 | 0.9716 | 0.9846 | 0.9440 | — |
| small | Splink | 0.9720 | 0.9701 | 0.9710 | 0.9858 | 0.9445 | 37 of 896 |
| medium (200,002 records) | fita, unreviewed | 0.9766 | 0.9515 | 0.9639 | 0.9796 | 0.9239 | 0 of 10,013 |
| medium | fita, perfect review | 0.9764 | 0.9716 | 0.9740 | 0.9857 | 0.9464 | — |
| medium | Splink | 0.9535 | 0.9674 | 0.9604 | 0.9840 | 0.9406 | 625 of 10,013 |
| large (1,000,001 records) | fita, unreviewed | 0.9765 | 0.9521 | 0.9641 | 0.9798 | 0.9249 | 1 of 49,978 |
| large | fita, perfect review | 0.9761 | 0.9720 | 0.9740 | 0.9858 | 0.9471 | — |

Fita leaves 3.0 % of records of `small`, 3.4 % of `medium` and 4.8 % of `large` in at least one review pair. Deciding them right adds recall and costs a little precision, as joining two groups also joins their mistakes.

On `small`, Splink has a better F1 than fita without review: it finds more of the true pairs (recall 0.970 against 0.948) at about the same precision. It also joins 37 trap pairs, different companies with almost the same name and another tax id, that fita keeps apart. On `medium` the traps weigh more: Splink joins 625 trap pairs and its precision is 0.954, against fita's 0.977 with none; its F1 (0.9604) is just below fita's (0.9639). Splink's numbers depend on the random sample it estimates u from: the script fixes its seed, and runs before that was fixed gave on `medium` an F1 of 0.947 with 1,421 trap pairs joined.

## Time and memory

| Dataset | Tool | Seconds | Peak memory |
| --- | --- | --- | --- |
| small | fita `run` | 0.38 | 79 MiB |
| small | fita `init`, `run`, `export`, `review list` | 0.75 | 79 MiB |
| small | Splink (read, train, predict, cluster) | 1.84 | 549 MiB |
| medium | fita `run` | 3.30 | 361 MiB |
| medium | fita `init`, `run`, `export`, `review list` | 8.98 | 906 MiB |
| medium | Splink (read, train, predict, cluster) | 40.33 | 4,616 MiB |
| large | fita `run` | 13.25 | 1,580 MiB |
| large | fita `init`, `run`, `export`, `review list` | 40.31 | 4,333 MiB |

Fita's `export --format dbt --csv` takes longer and more memory than `run` on the larger datasets (16.7 s and 4.2 GB on `large`).

## What this comparison does not measure

- Splink is probabilistic and gets better with tuning: more comparison levels, term frequency adjustments, other blocking rules, a threshold chosen on labelled pairs, more pairs to estimate u (it warns that the tutorial's one million may be too few). Here it runs with a tutorial configuration: Jaro-Winkler on the name, exact tax id, postcode and email, blocking on tax id, postcode and the first four letters of the name, u estimated from one million random pairs with seed 42, expectation maximisation blocked on tax id and on postcode, and a match probability of 0.9 ([`comparisons/splink/run.py`](../comparisons/splink/run.py)). Its input was cleaned the way its tutorials do (upper case, trimmed, signs out of tax ids), not with a Spanish normalizer.
- Fita runs with its starting rules and the Spain pack: tax id check digits, legal forms, abbreviations, addresses and phones normalized for Spain. The pack is part of fita, so the comparison is fita as it comes against Splink as its tutorial sets it up, not one algorithm against another.
- The data is synthetic, made by this repository, with errors written by the people who wrote fita. Real data has errors no generator thought of.
- One machine and one run each. Times and memory vary between runs: fita's by about 10 %, Splink's more (its peak memory on `medium` was 2.4 GB in one run and 4.6 GB in the next).
- Zingg is not compared in 0.1: it needs Spark.

## Run it

```sh
python3 -m venv .venv && .venv/bin/pip install -r comparisons/splink/requirements.txt
FITA_BENCH_PYTHON=.venv/bin/python cargo run --release -p fita-bench-run -- \
  run --dataset medium --fita ../fita/target/release/fita --compare splink
```
