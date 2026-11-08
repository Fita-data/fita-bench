# fita-bench

> Private repository. Do not copy its contents to public repositories, issues or docs.

Synthetic data generator and benchmark for Fita. It measures matching precision, recall and speed on data where the truth is known, so every engine change can be judged with numbers.

It never contains customer data.

## Layout

```
crates/
  generator      creates fictitious Spanish companies and spreads them across sources with controlled errors
  scorer         compares Fita output with the truth and computes pair and cluster metrics
  runner         runs Fita on a dataset, times it and writes a result file
profiles/        error profiles (YAML) describing how dirty each source is
results/         committed result files (JSON), one per Fita version and machine
docs/
  DESIGN.md
  ROADMAP.md
```

## Datasets

| Name | Records | When it runs |
| --- | --- | --- |
| small | 50,000 | every pull request in fita |
| medium | 1,000,000 | nightly |
| large | 10,000,000 | before each release |

All three are split across four sources (billing, CRM, ERP, spreadsheet) and generated from a fixed seed, so the same command always gives the same data.

## Use

```sh
cargo run -p generator -- --size small --seed 42 --out out/small
cargo run -p runner -- --fita ../fita/target/release/fita --data out/small
cargo run -p scorer -- --truth out/small/truth.parquet --result out/small/result.parquet
```
