//! Reading the CSV inputs.

use std::collections::HashMap;
use std::path::Path;

use crate::{ReviewPair, ScoreError, Trap};

fn reader(path: &Path) -> Result<csv::Reader<std::fs::File>, ScoreError> {
    let file = std::fs::File::open(path).map_err(|source| ScoreError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    Ok(csv::ReaderBuilder::new().flexible(false).from_reader(file))
}

fn invalid(path: &Path, message: impl std::fmt::Display) -> ScoreError {
    ScoreError::Invalid {
        path: path.to_path_buf(),
        message: message.to_string(),
    }
}

/// Positions of `wanted` columns in the header; for each, the first of its
/// names that is there.
fn positions(
    path: &Path,
    header: &csv::StringRecord,
    wanted: &[&[&str]],
) -> Result<Vec<usize>, ScoreError> {
    wanted
        .iter()
        .map(|names| {
            names
                .iter()
                .find_map(|name| header.iter().position(|column| column == *name))
                .ok_or_else(|| invalid(path, format!("needs a column {}", names.join(" or "))))
        })
        .collect()
}

/// The key of a record: `source/source_id`, as fita writes it.
pub fn key(source: &str, id: &str) -> String {
    format!("{source}/{id}")
}

/// `truth.csv`: record key and entity, in file order.
pub fn truth(path: &Path) -> Result<Vec<(String, String)>, ScoreError> {
    let mut reader = reader(path)?;
    let header = reader.headers().map_err(|e| invalid(path, e))?.clone();
    let at = positions(
        path,
        &header,
        &[&["source"], &["source_id"], &["entity_id"]],
    )?;
    let mut rows = Vec::new();
    for row in reader.records() {
        let row = row.map_err(|e| invalid(path, e))?;
        rows.push((key(&row[at[0]], &row[at[1]]), row[at[2]].to_string()));
    }
    Ok(rows)
}

/// The predicted groups: record key and group, from `source,source_id` and
/// `cluster_id` or `master_id`.
pub fn predicted(path: &Path) -> Result<HashMap<String, String>, ScoreError> {
    let mut reader = reader(path)?;
    let header = reader.headers().map_err(|e| invalid(path, e))?.clone();
    let at = positions(
        path,
        &header,
        &[&["source"], &["source_id"], &["cluster_id", "master_id"]],
    )?;
    let mut groups = HashMap::new();
    for row in reader.records() {
        let row = row.map_err(|e| invalid(path, e))?;
        let record = key(&row[at[0]], &row[at[1]]);
        if let Some(earlier) = groups.insert(record.clone(), row[at[2]].to_string()) {
            if earlier != row[at[2]] {
                return Err(invalid(path, format!("{record} is in two groups")));
            }
        }
    }
    Ok(groups)
}

/// `traps.csv`.
pub fn traps(path: &Path) -> Result<Vec<Trap>, ScoreError> {
    let mut reader = reader(path)?;
    reader
        .deserialize()
        .map(|row| row.map_err(|e| invalid(path, e)))
        .collect()
}

/// The review pairs: `left,right` with record keys (`source/source_id`).
pub fn review(path: &Path) -> Result<Vec<ReviewPair>, ScoreError> {
    let mut reader = reader(path)?;
    let header = reader.headers().map_err(|e| invalid(path, e))?.clone();
    let at = positions(path, &header, &[&["left"], &["right"]])?;
    let mut pairs = Vec::new();
    for row in reader.records() {
        let row = row.map_err(|e| invalid(path, e))?;
        pairs.push(ReviewPair {
            left: row[at[0]].to_string(),
            right: row[at[1]].to_string(),
        });
    }
    Ok(pairs)
}
