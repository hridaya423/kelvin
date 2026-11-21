// Port of KiCad 10.0.8 common/io/csv.cpp (CSV_WRITER::WriteLines, AutoDecodeCSV) and of the reader of
// thirdparty/rapidcsv/rapidcsv/rapidcsv.h that AutoDecodeCSV sets up.

pub fn write_lines(rows: &[Vec<String>]) -> String {
    let mut text = String::new();
    for row in rows {
        let cells: Vec<String> = row.iter().map(|cell| format!("\"{}\"", cell.replace('"', "\"\""))).collect();
        text.push_str(&cells.join(","));
        text.push('\n');
    }
    text
}

fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

fn trim(cell: &[u8]) -> &[u8] {
    let start = cell.iter().position(|&byte| !is_space(byte)).unwrap_or(cell.len());
    let end = cell.iter().rposition(|&byte| !is_space(byte)).map_or(start, |last| last + 1);
    &cell[start..end]
}

fn unquote(cell: &[u8]) -> Vec<u8> {
    if cell.len() >= 2 && cell[0] == b'"' && cell[cell.len() - 1] == b'"' {
        let inner = String::from_utf8_lossy(&cell[1..cell.len() - 1]).replace("\"\"", "\"");
        return inner.into_bytes();
    }
    cell.to_vec()
}

fn parse_csv(input: &[u8], separator: u8) -> Vec<Vec<String>> {
    let input = input.strip_prefix(b"\xef\xbb\xbf").unwrap_or(input);
    let mut data: Vec<Vec<String>> = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut cell: Vec<u8> = Vec::new();
    let mut quoted = false;
    fn end_cell(cell: &mut Vec<u8>, row: &mut Vec<String>) {
        row.push(String::from_utf8_lossy(&unquote(trim(cell))).into_owned());
        cell.clear();
    }
    fn end_row(row: &mut Vec<String>, data: &mut Vec<Vec<String>>) {
        if !row[0].starts_with('#') {
            data.push(std::mem::take(row));
        }
        row.clear();
    }
    for &byte in input {
        match byte {
            b'"' => {
                let first_quote = cell.iter().position(|&c| c == b'"').unwrap_or(cell.len());
                if cell.first().is_none_or(|&c| c == b'"') || cell[..first_quote].iter().all(|&c| is_space(c)) {
                    quoted = !quoted;
                }
                cell.push(byte);
            }
            _ if byte == separator && quoted => cell.push(byte),
            _ if byte == separator => end_cell(&mut cell, &mut row),
            b'\r' => {}
            b'\n' if row.is_empty() && cell.is_empty() => {}
            b'\n' => {
                end_cell(&mut cell, &mut row);
                end_row(&mut row, &mut data);
                quoted = false;
            }
            _ => cell.push(byte),
        }
    }
    if !(row.is_empty() && cell.is_empty()) {
        end_cell(&mut cell, &mut row);
        end_row(&mut row, &mut data);
    }
    data
}

pub fn auto_decode_csv(input: &str) -> Option<Vec<Vec<String>>> {
    let separator = if input.contains('\t') { b'\t' } else { b',' };
    let rows = parse_csv(input.as_bytes(), separator);
    let col_count = rows.first().map_or(0, Vec::len);
    let data: Vec<Vec<String>> = rows
        .into_iter()
        .map(|mut row| {
            row.resize(col_count, String::new());
            row
        })
        .collect();
    (!data.is_empty() && col_count > 0).then_some(data)
}
