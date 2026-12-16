"""Splink on a fita-bench dataset, with a tutorial configuration.

Reads the four sources the generator wrote, cleans them the way the Splink
tutorials do (upper case, trimmed, tax ids without signs, emails in lower
case), trains a model with expectation maximisation and writes the groups
at a match probability of 0.9 as source,source_id,cluster_id, so that
fita-bench-score scores them with the same code as fita.

    python run.py --data <dataset folder> --out <groups.csv> [--meta <meta.json>]
"""

import argparse
import json
import re
import time
from pathlib import Path

import pandas as pd
import splink
import splink.comparison_library as cl
from splink import DuckDBAPI, Linker, SettingsCreator, block_on

THRESHOLD = 0.9

# Columns of each source, as the generator writes them, mapped by hand.
SOURCES = {
    "erp": ("erp.csv", {"codigo": "source_id", "razon_social": "name", "nif": "tax_id",
                        "cp": "postcode", "email": "email"}),
    "crm": ("crm.xlsx", {"Account ID": "source_id", "Account Name": "name", "Tax ID": "tax_id",
                         "Billing Postal Code": "postcode", "Email": "email"}),
    "ecommerce": ("ecommerce.csv", {"customer_id": "source_id", "full_name": "name",
                                    "vat_number": "tax_id", "zip": "postcode", "email": "email"}),
    "billing": ("billing.csv", {"id_cliente": "source_id", "nombre_fiscal": "name",
                                "cif_nif": "tax_id", "codigo_postal": "postcode",
                                "email_facturacion": "email"}),
}


def read_source(folder: Path, source: str) -> pd.DataFrame:
    name, columns = SOURCES[source]
    path = folder / name
    if name.endswith(".xlsx"):
        frame = pd.read_excel(path, dtype=str, keep_default_na=False)
    elif source == "erp":
        # Python's cp1252 lacks five bytes WHATWG windows-1252 has; they only
        # appear in values already garbled by a wrong decoding.
        frame = pd.read_csv(path, sep=";", encoding="cp1252", encoding_errors="replace",
                            dtype=str, keep_default_na=False)
    else:
        frame = pd.read_csv(path, dtype=str, keep_default_na=False)
    frame = frame[list(columns)].rename(columns=columns)
    frame.insert(0, "source", source)
    return frame


def clean(frame: pd.DataFrame) -> pd.DataFrame:
    frame = frame.copy()
    frame["name"] = frame["name"].str.upper().str.strip()
    frame["tax_id"] = frame["tax_id"].map(lambda value: re.sub(r"[^0-9A-Za-z]", "", value).upper())
    frame["postcode"] = frame["postcode"].str.strip()
    frame["email"] = frame["email"].str.lower().str.strip()
    frame["unique_id"] = frame["source"] + "/" + frame["source_id"]
    return frame.replace({"": None})


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--data", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--meta", type=Path)
    args = parser.parse_args()

    started = time.monotonic()
    frames = [read_source(args.data, source) for source in SOURCES if (args.data / SOURCES[source][0]).exists()]
    records = clean(pd.concat(frames, ignore_index=True))

    settings = SettingsCreator(
        link_type="dedupe_only",
        unique_id_column_name="unique_id",
        comparisons=[
            cl.JaroWinklerAtThresholds("name", [0.95, 0.88, 0.7]),
            cl.ExactMatch("tax_id"),
            cl.ExactMatch("postcode"),
            cl.ExactMatch("email"),
        ],
        blocking_rules_to_generate_predictions=[
            block_on("tax_id"),
            block_on("postcode"),
            block_on("substr(name, 1, 4)"),
        ],
        retain_intermediate_calculation_columns=False,
    )
    linker = Linker(records, settings, db_api=DuckDBAPI())
    linker.training.estimate_probability_two_random_records_match(
        [block_on("tax_id"), block_on("email", "name")], recall=0.7
    )
    linker.training.estimate_u_using_random_sampling(max_pairs=1e6, seed=42)
    linker.training.estimate_parameters_using_expectation_maximisation(block_on("tax_id"))
    linker.training.estimate_parameters_using_expectation_maximisation(block_on("postcode"))

    pairs = linker.inference.predict(threshold_match_probability=THRESHOLD)
    clusters = linker.clustering.cluster_pairwise_predictions_at_threshold(
        pairs, threshold_match_probability=THRESHOLD
    ).as_pandas_dataframe()
    clusters = clusters[["unique_id", "cluster_id"]].merge(
        records[["unique_id", "source", "source_id"]], on="unique_id"
    )
    clusters[["source", "source_id", "cluster_id"]].to_csv(args.out, index=False)

    if args.meta:
        args.meta.write_text(json.dumps({
            "tool": "splink",
            "version": splink.__version__,
            "threshold": THRESHOLD,
            "records": len(records),
            "seconds": round(time.monotonic() - started, 3),
        }, indent=2) + "\n")


if __name__ == "__main__":
    main()
