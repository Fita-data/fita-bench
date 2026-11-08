# Design

## Generator

1. Create N true entities with a fixed seed. Each has a legal name, legal form, a valid tax id (NIF, NIE or CIF computed with the real algorithm but not belonging to anyone), address, phone, email and bank account.
2. For each source, sample the entities it knows about and write one or more records per entity.
3. Apply errors from the source's profile with known rates.

Errors to model, based on what real Spanish master data looks like:

- abbreviations and legal form variants (S.L., SL, Sociedad Limitada)
- typos, swapped letters, missing accents, uppercase and lowercase
- addresses in Catalan, Galician or Basque, street type variants, missing postcode
- phones with and without +34, with spaces or dots, shared switchboard numbers
- tax ids with dashes, ES prefix, wrong check digit or empty
- empty fields and fields in the wrong column
- in-source duplicates, not only cross-source ones
- hard negatives, different companies with very similar names in the same city

The truth file maps every record to its entity id.

## Scorer

Metrics at pair level (precision, recall, F1 over all record pairs in the same predicted cluster) and at cluster level (exact cluster match rate, split and merge counts). Results go to JSON with Fita version, dataset, seed, machine and timings.

## Gate rules

- small runs on every Fita pull request and blocks the merge if precision drops more than 0.5 points.
- medium runs nightly and tracks time and peak memory.
- large runs before a release.

## Comparisons

Run Splink and Zingg on the same datasets with a reasonable configuration and store their results next to Fita's. Document the configuration used so the comparison is fair.
