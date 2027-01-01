//! How each source is written: its file, columns, separator and encoding,
//! like the systems they stand for.

use std::path::Path;

use rust_xlsxwriter::{DocProperties, ExcelDateTime, Workbook};
use sha2::{Digest, Sha256};

use crate::world::Trap;
use crate::{GenError, Record};

/// The id of the `number`th record of `source`.
pub fn source_id(source: &str, number: usize) -> String {
    match source {
        "erp" => format!("{:06}", 100_000 + number),
        "crm" => format!("CRM-{number:06}"),
        "ecommerce" => format!("web{number}"),
        _ => format!("F{number:07}"),
    }
}

/// The values of a record, in the order of the columns of its source.
type Values = fn(&Record) -> Vec<&str>;

/// Columns of a source, and the value of each for a record.
fn columns(source: &str) -> (&'static [&'static str], Values) {
    match source {
        "erp" => (
            &[
                "codigo",
                "razon_social",
                "nif",
                "direccion",
                "cp",
                "poblacion",
                "telefono",
                "email",
            ],
            |r| {
                vec![
                    &r.id,
                    &r.name,
                    &r.tax_id,
                    &r.street,
                    &r.postcode,
                    &r.city,
                    &r.phone,
                    &r.email,
                ]
            },
        ),
        "crm" => (
            &[
                "Account ID",
                "Account Name",
                "Tax ID",
                "Billing Street",
                "Billing Postal Code",
                "Billing City",
                "Phone",
                "Email",
            ],
            |r| {
                vec![
                    &r.id,
                    &r.name,
                    &r.tax_id,
                    &r.street,
                    &r.postcode,
                    &r.city,
                    &r.phone,
                    &r.email,
                ]
            },
        ),
        "ecommerce" => (
            &[
                "customer_id",
                "email",
                "full_name",
                "phone",
                "vat_number",
                "shipping_address",
                "zip",
                "city",
            ],
            |r| {
                vec![
                    &r.id,
                    &r.email,
                    &r.name,
                    &r.phone,
                    &r.tax_id,
                    &r.street,
                    &r.postcode,
                    &r.city,
                ]
            },
        ),
        _ => (
            &[
                "id_cliente",
                "nombre_fiscal",
                "cif_nif",
                "iban",
                "direccion_fiscal",
                "codigo_postal",
                "municipio",
                "email_facturacion",
            ],
            |r| {
                vec![
                    &r.id,
                    &r.name,
                    &r.tax_id,
                    &r.iban,
                    &r.street,
                    &r.postcode,
                    &r.city,
                    &r.email,
                ]
            },
        ),
    }
}

fn failed(source: &str, error: impl std::fmt::Display) -> GenError {
    GenError::Write {
        source_name: source.to_string(),
        message: error.to_string(),
    }
}

fn csv_bytes(
    source: &str,
    delimiter: u8,
    terminator: csv::Terminator,
    header: &[&str],
    rows: impl Iterator<Item = Vec<String>>,
) -> Result<Vec<u8>, GenError> {
    let mut writer = csv::WriterBuilder::new()
        .delimiter(delimiter)
        .terminator(terminator)
        .from_writer(Vec::new());
    writer.write_record(header).map_err(|e| failed(source, e))?;
    for row in rows {
        writer.write_record(&row).map_err(|e| failed(source, e))?;
    }
    writer.into_inner().map_err(|e| failed(source, e))
}

/// The file of `source` with `records`: its name and bytes. `erp` is a CSV
/// with `;` in windows-1252, `crm` an Excel workbook, `ecommerce` and
/// `billing` CSV in UTF-8.
pub fn source(source: &str, records: &[Record]) -> Result<(String, Vec<u8>), GenError> {
    let (header, values) = columns(source);
    let rows = records
        .iter()
        .map(|record| values(record).into_iter().map(str::to_string).collect());
    match source {
        "erp" => {
            let utf8 = csv_bytes(source, b';', csv::Terminator::CRLF, header, rows)?;
            let text = String::from_utf8(utf8).map_err(|e| failed(source, e))?;
            let (bytes, _, unmappable) = encoding_rs::WINDOWS_1252.encode(&text);
            if unmappable {
                return Err(failed(source, "a value has a character windows-1252 lacks"));
            }
            Ok(("erp.csv".into(), bytes.into_owned()))
        }
        "crm" => Ok(("crm.xlsx".into(), workbook(header, rows)?)),
        name => {
            let bytes = csv_bytes(source, b',', csv::Terminator::Any(b'\n'), header, rows)?;
            Ok((format!("{name}.csv"), bytes))
        }
    }
}

fn workbook(header: &[&str], rows: impl Iterator<Item = Vec<String>>) -> Result<Vec<u8>, GenError> {
    let mut book = Workbook::new();
    // A fixed date, so the same data gives the same bytes.
    let date = ExcelDateTime::from_ymd(2026, 1, 1).map_err(|e| failed("crm", e))?;
    book.set_properties(&DocProperties::new().set_creation_datetime(&date));
    let sheet = book.add_worksheet();
    sheet.set_name("Accounts").map_err(|e| failed("crm", e))?;
    for (column, name) in header.iter().enumerate() {
        sheet
            .write_string(0, column as u16, *name)
            .map_err(|e| failed("crm", e))?;
    }
    for (row, values) in rows.enumerate() {
        for (column, value) in values.iter().enumerate() {
            if value.is_empty() {
                continue;
            }
            sheet
                .write_string(row as u32 + 1, column as u16, value)
                .map_err(|e| failed("crm", e))?;
        }
    }
    let mut bytes = book.save_to_buffer().map_err(|e| failed("crm", e))?;
    same_on_every_system(&mut bytes);
    Ok(bytes)
}

/// Every entry of the directory of a zip says on which system it was made,
/// the only byte of a workbook that changes between them: writes Unix in all.
fn same_on_every_system(zip: &mut [u8]) {
    const UNIX: u8 = 3;
    let number = |zip: &[u8], at: usize, size: usize| {
        zip[at..at + size]
            .iter()
            .rev()
            .fold(0, |value, byte| value << 8 | usize::from(*byte))
    };
    let Some(end) = zip.windows(4).rposition(|bytes| bytes == b"PK\x05\x06") else {
        return;
    };
    let mut entry = number(zip, end + 16, 4);
    while zip[entry..].starts_with(b"PK\x01\x02") {
        zip[entry + 5] = UNIX;
        let extra: usize = [28, 30, 32]
            .iter()
            .map(|at| number(zip, entry + at, 2))
            .sum();
        entry += 46 + extra;
    }
}

/// `truth.csv`: `source,source_id,entity_id`.
pub fn truth(rows: &[(String, String, String)]) -> Result<Vec<u8>, GenError> {
    csv_bytes(
        "truth",
        b',',
        csv::Terminator::Any(b'\n'),
        &["source", "source_id", "entity_id"],
        rows.iter()
            .map(|(source, id, entity)| vec![source.clone(), id.clone(), entity.clone()]),
    )
}

/// `traps.csv`: `kind,left_entity,right_entity`.
pub fn traps(traps: &[Trap]) -> Result<Vec<u8>, GenError> {
    csv_bytes(
        "traps",
        b',',
        csv::Terminator::Any(b'\n'),
        &["kind", "left_entity", "right_entity"],
        traps
            .iter()
            .map(|trap| vec![trap.kind.to_string(), trap.left.clone(), trap.right.clone()]),
    )
}

/// Writes `bytes` to `out/name` and returns their sha256 in hex.
pub fn save(out: &Path, name: &str, bytes: &[u8]) -> Result<String, GenError> {
    let path = out.join(name);
    std::fs::write(&path, bytes).map_err(|source| GenError::Io { path, source })?;
    Ok(Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}
