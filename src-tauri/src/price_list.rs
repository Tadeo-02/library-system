//! Read a publisher's price list from a file (prices rules 16 and 17): Excel (`.xlsx`, `.xls`, `.ods`) or CSV.
//! The PC reads its own file, like exports and backups. It only turns the file into rows of text: finding the
//! columns is the UI's job (`src/lib/price-list.ts`), and the prices then go through `handle` like any change.

use std::path::Path;

use calamine::{Data, Reader, open_workbook_auto};
use serde::Serialize;

use crate::error::{Error, Result};

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Sheet {
    pub name: String,
    pub rows: Vec<Vec<String>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PriceList {
    /// Saved as the note of the price change (rule 20).
    pub file_name: String,
    /// Only sheets with something in them.
    pub sheets: Vec<Sheet>,
}

pub fn read(path: &Path) -> Result<PriceList> {
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let csv = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("csv") || e.eq_ignore_ascii_case("txt"));
    let sheets: Vec<Sheet> = if csv {
        vec![Sheet {
            name: file_name.clone(),
            rows: read_csv(&decode(&std::fs::read(path)?)),
        }]
    } else {
        read_workbook(path)?
    };
    let sheets: Vec<Sheet> = sheets
        .into_iter()
        .filter(|s| s.rows.iter().any(|r| r.iter().any(|c| !c.is_empty())))
        .collect();
    if sheets.is_empty() {
        return Err(Error::Invalid(
            "El archivo no tiene datos. Revisar que sea la lista de precios".into(),
        ));
    }
    Ok(PriceList { file_name, sheets })
}

fn read_workbook(path: &Path) -> Result<Vec<Sheet>> {
    let unreadable = |e: calamine::Error| {
        Error::Invalid(format!(
            "No se pudo leer el archivo ({e}). Abrirlo en Excel y guardarlo como .xlsx o .csv"
        ))
    };
    let mut book = open_workbook_auto(path).map_err(unreadable)?;
    let mut sheets = Vec::new();
    for name in book.sheet_names() {
        let range = book.worksheet_range(&name).map_err(unreadable)?;
        let rows = range
            .rows()
            .map(|r| r.iter().map(cell_text).collect())
            .collect();
        sheets.push(Sheet { name, rows });
    }
    Ok(sheets)
}

/// A cell as text. A whole number has no decimals, so a 13-digit ISBN saved as a number reads as its digits; a
/// price with cents keeps two. A code a spreadsheet already rounded stays rounded: the database reports it.
fn cell_text(cell: &Data) -> String {
    match cell {
        Data::Int(n) => n.to_string(),
        Data::Float(f) if f.fract() == 0.0 && f.abs() < 1e15 => format!("{}", *f as i64),
        Data::Float(f) => format!("{f:.2}"),
        Data::String(s) => s.trim().to_owned(),
        _ => String::new(),
    }
}

/// CSV files saved by Excel on a Spanish Windows are often Windows-1252, not UTF-8.
fn decode(bytes: &[u8]) -> String {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        Err(_) => encoding_rs::WINDOWS_1252.decode(bytes).0.into_owned(),
    }
}

/// Rows of a CSV. The separator is the one the first line uses most: `;` (Excel in Spanish), `,` or a tab.
/// Quoted fields can hold the separator, line breaks and `""` for a quote.
fn read_csv(text: &str) -> Vec<Vec<String>> {
    let first = text.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let sep = [';', ',', '\t']
        .into_iter()
        .max_by_key(|&c| first.matches(c).count())
        .unwrap_or(';');
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            c if c == sep && !quoted => row.push(std::mem::take(&mut field).trim().to_owned()),
            '\r' if !quoted => {}
            '\n' if !quoted => {
                row.push(std::mem::take(&mut field).trim().to_owned());
                rows.push(std::mem::take(&mut row));
            }
            c => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field.trim().to_owned());
        rows.push(row);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("price-list-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join(name)
    }

    #[test]
    fn reads_an_excel_list_with_title_rows_and_numbers() {
        let path = temp("aumentos.xlsx");
        let mut book = rust_xlsxwriter::Workbook::new();
        let sheet = book.add_worksheet();
        sheet.set_name("Lista").unwrap();
        sheet
            .write_string(0, 0, "Editorial de prueba - Aumentos")
            .unwrap();
        for (col, head) in ["ISBN", "Título", "PVP anterior", "PVP nuevo"]
            .iter()
            .enumerate()
        {
            sheet.write_string(2, col as u16, *head).unwrap();
        }
        sheet.write_number(3, 0, 9789877245585.0).unwrap();
        sheet.write_string(3, 1, "Saga 1").unwrap();
        sheet.write_number(3, 2, 10000.0).unwrap();
        sheet.write_number(3, 3, 11500.5).unwrap();
        sheet.write_string(4, 0, "978-84-1000-701-7").unwrap();
        sheet.write_string(4, 3, "$ 12.500,00").unwrap();
        book.add_worksheet(); // an empty sheet is left out
        book.save(&path).unwrap();

        let list = read(&path).unwrap();
        assert_eq!(list.file_name, "aumentos.xlsx");
        assert_eq!(list.sheets.len(), 1);
        let rows = &list.sheets[0].rows;
        assert_eq!(rows[0][0], "Editorial de prueba - Aumentos");
        assert_eq!(rows[3], ["9789877245585", "Saga 1", "10000", "11500.50"]);
        assert_eq!(rows[4], ["978-84-1000-701-7", "", "", "$ 12.500,00"]);
    }

    #[test]
    fn reads_a_csv_from_excel_in_spanish() {
        let text = "ISBN;Título;PVP\r\n9789877245585;\"Saga; tomo 1\";11.500,50\r\n\"978\"\"x\";Niñas;9000\r\n";
        let rows = read_csv(text);
        assert_eq!(rows[0], ["ISBN", "Título", "PVP"]);
        assert_eq!(rows[1], ["9789877245585", "Saga; tomo 1", "11.500,50"]);
        assert_eq!(rows[2], ["978\"x", "Niñas", "9000"]);
        assert_eq!(read_csv("a,b\n1,2")[1], ["1", "2"]);

        // Windows-1252 and a UTF-8 mark both read right.
        assert_eq!(decode(b"Ni\xF1as"), "Niñas");
        assert_eq!(decode("\u{FEFF}Niñas".as_bytes()), "Niñas");

        let path = temp("lista.csv");
        std::fs::write(&path, b"ISBN;PVP\n9789877245585;1500\n").unwrap();
        assert_eq!(
            read(&path).unwrap().sheets[0].rows[1],
            ["9789877245585", "1500"]
        );
    }

    #[test]
    fn an_empty_or_broken_file_says_what_to_do() {
        let empty = temp("vacia.csv");
        std::fs::write(&empty, b" \n;;\n").unwrap();
        let error = read(&empty).unwrap_err().to_string();
        assert!(error.contains("no tiene datos"), "{error}");
        let broken = temp("rota.xlsx");
        std::fs::write(&broken, b"not a workbook").unwrap();
        let error = read(&broken).unwrap_err().to_string();
        assert!(error.contains("guardarlo como"), "{error}");
    }
}
