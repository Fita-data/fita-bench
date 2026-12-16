# Roadmap

## What works today (0.1)

- Generator with a fixed seed and the same bytes on every platform: made-up Spanish companies and self-employed people with valid tax ids and IBANs, four sources (ERP, CRM, online shop, billing), twelve kinds of error in per-source profiles, in-source duplicates, look-alike companies and shared agency contacts as traps.
- Datasets `small`, `medium`, `large` and `xlarge`.
- Scorer: pair precision, recall and F1, B-cubed, entities rebuilt exactly, adjusted Rand index, splits and merges, traps joined, and review counted apart (unreviewed and perfect review).
- Runner: generates or reuses the dataset, makes the Fita project with `fita init --from`, runs, exports, scores, and writes the result with times, memory and machine.
- Gate in Fita's CI (`small` on pull requests, `medium` nightly) and speed check on `large`.
- Comparison with Splink 4.

## Later

- [ ] Zingg comparison (needs Spark).
- [ ] Datasets with other countries' data, starting with the United States pack.
- [ ] Suppliers with bank accounts and payment transactions for issue detectors.
- [ ] Materials dataset.
- [ ] Sizing guide inputs from `large` and `xlarge` on several machines.
