# Design

## Generator

`fita-bench-gen --dataset small [--seed 42] --out <dir> [--profile <file>]`

1. Create true entities with a fixed seed until the dataset's number of records is reached. Each has a name (from the word lists in `crates/fita-bench-gen/data/words/`), a legal form (SL 70 %, SA 8 %, SLU 10 %, self-employed with a person's name 10 %, cooperatives and comunidades de bienes 2 %), a tax id (CIF, DNI or NIE with the real check digit algorithm, never a filler number like `00000000`), an address with a real postcode of its city, a mobile and a landline, an email on an `.example` domain or a made-up free provider, and an IBAN with valid national and IBAN check digits at a bank of the public register.
2. Some entities get traps: a twin with almost the same name, the same city and another tax id (`name_collisions`), or an agency whose email and phone they give (`shared_contacts`). Some move (`company_moves`).
3. Each source takes each entity with its own probability (the online shop takes more self-employed people), and about 5 % twice with another id.
4. Each record gets the errors of its source's profile, each with its probability.
5. Each source is shuffled so its order says nothing, and written the way its system would: `erp.csv` with `;` in windows-1252, `crm.xlsx`, `ecommerce.csv` and `billing.csv` in UTF-8. Next to them, `truth.csv` (`source,source_id,entity_id`), `traps.csv` (`kind,left_entity,right_entity`) and `manifest.json` with the generator version and the sha256 of every file.

The world and each source draw from their own ChaCha8 stream of the seed, so the same files come out on every platform.

Errors modelled, based on what real Spanish master data looks like:

- abbreviations and legal form variants (S.L., SL, Sociedad Limitada, none)
- typos on a Spanish keyboard, upper and lower case, missing accents, text decoded with the wrong encoding
- street type variants in Spanish and Catalan, number before or after a comma, floor and door, missing postcode
- phones with and without +34 or 0034, with spaces or dots, a landline instead of a mobile, shared agency numbers
- tax ids with dashes, spaces or an ES prefix, without their letter, in lower case, without leading zeros, placeholders, or another company's
- empty fields, emails on another domain of the company, with an alias or in upper case
- in-source duplicates, not only cross-source ones
- hard negatives: different companies with very similar names in the same city

Earlier drafts named a spreadsheet source and Parquet files; 0.1 has an online shop instead, which brings people and missing tax ids, and CSV and Excel, which is what Fita users have.

## Scorer

`fita-bench-score --truth truth.csv --predicted crossref.csv [--traps traps.csv] [--review review.csv] [--output json]`

The prediction is any CSV with `source`, `source_id` and `cluster_id` (or `master_id`, as `fita export --format dbt --csv` writes its crossref), so other tools are scored by the same code. A record of the truth that the prediction leaves out counts as a group of its own; a record the truth does not know is ignored. Both are counted in the output.

Let N be the number of records, n(e, g) the records of entity e in group g, |e| and |g| the sizes of an entity and a group, and C(n) = n(n − 1)/2 the pairs among n records.

- **Pairs.** True positives TP = Σ C(n(e, g)); pairs put together P = Σ C(|g|); pairs of the same entity A = Σ C(|e|). Precision = TP / P, recall = TP / A, F1 their harmonic mean. With no pairs put together precision is 1; with no pairs of the same entity recall is 1.
- **B-cubed.** For each record r in entity e and group g, precision(r) = n(e, g) / |g| and recall(r) = n(e, g) / |e|; both are averaged over all records, so precision = Σ n(e, g)² / |g| / N. F1 is their harmonic mean.
- **Entities rebuilt exactly.** Share of entities whose records are exactly one group: n(e, g) = |e| = |g|.
- **Adjusted Rand index.** (TP − E) / (M − E), with E = P · A / C(N) and M = (P + A) / 2; 1 when M = E.
- **Splits and merges.** Splits: for each entity, the groups it is in minus one. Merges: for each group, the entities in it minus one.
- **Traps.** `traps.csv` lists pairs of different entities made to look alike: `name_collisions` (twins with almost the same name and another tax id) and `shared_contacts` (clients of one agency that give its email and phone). A trap pair is joined when some group holds records of both. The count must be 0.
- **Review.** `--review` takes the pairs a tool leaves for people (`left,right` as `source/source_id`). The metrics are given twice: *unreviewed*, the prediction as it is (review means not joined), and *perfect review*, the prediction after joining the groups of every review pair of the same entity (review decided right). The output also gives the review pairs, how many are of the same entity, and the share of records in at least one.

The JSON output has `schema_version` 1. Results of a benchmark run go to JSON with Fita version, dataset, seed, machine and timings.

## Gate rules

- `small` runs on every Fita pull request (job `bench`) and fails if pair F1 drops more than 0.5 points from Fita's `bench/baseline.json` or if any trap pair is joined: `fita-bench check`.
- `medium` runs nightly in Fita with the same rule and opens an issue when it fails. `large` runs nightly for time and memory (`acceptance/perf.sh` in Fita: 150 s and 2.5 GB on a CI runner).
- `large` runs before a release for the numbers in Fita's README.
- To publish 0.1, `small` needed pair precision of at least 0.92 and recall of at least 0.85 without review, and no trap pair joined. When Fita falls short, its starting rules and mapping suggestion change, never the generator.

## Comparisons

Splink runs on the same datasets with a tutorial configuration, `comparisons/splink/run.py`, and is scored by the same code (`fita-bench run --compare splink`). [RESULTS.md](RESULTS.md) has the numbers and what the comparison does not measure. Zingg needs Spark and is left for later.
