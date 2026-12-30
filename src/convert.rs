//! Convert between CSV / JSON and Markdown pipe tables.

use crate::csv::{format_row, parse_csv};
use crate::errors::TableFmtError;
use crate::json::{self, py_float_repr, JsonValue};
use crate::pytext::{py_lower, py_repr_str, py_strip};
use crate::table::{format_table, Align, Table};

/// Make a value safe for a Markdown table cell: newlines to <br>, pipes escaped.
pub fn escape_cell(value: &str) -> String {
    let text = py_strip(value);
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let text = text.replace('\n', "<br>");
    text.replace('|', "\\|")
}

pub fn unescape_cell(cell: &str) -> String {
    cell.replace("\\|", "|")
}

pub fn table_from_rows(
    header: &[String],
    rows: &[Vec<String>],
    alignments: Option<Vec<Align>>,
) -> String {
    let ncols = header.len();
    let escaped_header: Vec<String> = header.iter().map(|h| escape_cell(h)).collect();
    let mut normalized: Vec<Vec<String>> = Vec::new();
    for row in rows {
        let mut cells: Vec<String> = row.iter().map(|c| escape_cell(c)).collect();
        if cells.len() < ncols {
            cells.resize(ncols, String::new());
        }
        cells.truncate(ncols);
        normalized.push(cells);
    }
    let aligns = alignments.unwrap_or_else(|| vec![Align::None; ncols]);
    let table = Table {
        start_line: 0,
        end_line: 0,
        header: escaped_header,
        alignments: aligns,
        rows: normalized,
    };
    let (lines, _, _) = format_table(&table, false);
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

pub fn parse_delimiter(raw: &str) -> Result<char, TableFmtError> {
    let mut value: String = raw.to_string();
    if py_lower(&value) == "tab" || value == "\\t" {
        value = "\t".to_string();
    }
    let mut chars = value.chars();
    let Some(ch) = chars.next() else {
        return Err(TableFmtError::new(format!(
            "--delimiter must be a single character (got {})",
            py_repr_str(raw)
        )));
    };
    if chars.next().is_some() {
        return Err(TableFmtError::new(format!(
            "--delimiter must be a single character (got {})",
            py_repr_str(raw)
        )));
    }
    Ok(ch)
}

pub fn csv_to_markdown(
    text: &str,
    delimiter: char,
    headers: bool,
) -> Result<String, TableFmtError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let rows = parse_csv(text, delimiter);
    let rows: Vec<Vec<String>> = rows
        .into_iter()
        .filter(|row| row.iter().any(|cell| !py_strip(cell).is_empty()))
        .collect();
    if rows.is_empty() {
        return Err(TableFmtError::new("no CSV rows found"));
    }
    let ncols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
    let (mut header, data): (Vec<String>, &[Vec<String>]) = if headers {
        (rows[0].clone(), &rows[1..])
    } else {
        (Vec::new(), &rows[..])
    };
    if header.len() < ncols {
        for i in (header.len() + 1)..=ncols {
            header.push(format!("Column {}", i));
        }
    }
    header.truncate(ncols);
    let mut padded: Vec<Vec<String>> = Vec::with_capacity(data.len());
    for row in data {
        let mut cells = row.clone();
        if cells.len() < ncols {
            cells.resize(ncols, String::new());
        }
        padded.push(cells);
    }
    Ok(table_from_rows(&header, &padded, None))
}

/// Python `_json_value(value)` — cell text for one JSON value.
fn json_value_cell(value: &JsonValue) -> String {
    match value {
        JsonValue::Null => String::new(),
        JsonValue::Bool(true) => "true".to_string(),
        JsonValue::Bool(false) => "false".to_string(),
        JsonValue::Int(v) => v.to_string(),
        JsonValue::BigInt(digits) => digits.clone(),
        JsonValue::Float(v) => py_float_repr(*v),
        JsonValue::Str(s) => s.clone(),
        other => json::dump_spaced(other),
    }
}

pub fn parse_columns_arg(raw: Option<&str>) -> Result<Option<Vec<String>>, TableFmtError> {
    let Some(raw) = raw else {
        return Ok(None);
    };
    let columns: Vec<String> = raw.split(',').map(|p| py_strip(p).to_string()).collect();
    if columns.is_empty() || columns.iter().any(|p| p.is_empty()) {
        return Err(TableFmtError::new(
            "--columns must be a comma-separated list of non-empty names",
        ));
    }
    Ok(Some(columns))
}

fn is_truthy_columns(columns: &Option<Vec<String>>) -> bool {
    matches!(columns, Some(c) if !c.is_empty())
}

fn json_shape_to_rows(
    data: &JsonValue,
    columns: &Option<Vec<String>>,
) -> Result<(Vec<String>, Vec<Vec<String>>), TableFmtError> {
    match data {
        JsonValue::Array(items) => {
            if items.is_empty() {
                return Err(TableFmtError::new("no rows to convert (empty JSON array)"));
            }
            if items.iter().all(|item| item.is_dict()) {
                let header: Vec<String> = if is_truthy_columns(columns) {
                    columns.clone().unwrap_or_default()
                } else {
                    let mut header: Vec<String> = Vec::new();
                    for item in items {
                        if let JsonValue::Object(entries) = item {
                            for (key, _) in entries {
                                if !header.contains(key) {
                                    header.push(key.clone());
                                }
                            }
                        }
                    }
                    if header.is_empty() {
                        return Err(TableFmtError::new(
                            "JSON objects have no keys to use as columns",
                        ));
                    }
                    header
                };
                let mut rows: Vec<Vec<String>> = Vec::new();
                for item in items {
                    let row: Vec<String> = header
                        .iter()
                        .map(|col| {
                            let v = item.get(col).unwrap_or(&JsonValue::Null);
                            json_value_cell(v)
                        })
                        .collect();
                    rows.push(row);
                }
                return Ok((header, rows));
            }
            if items.iter().all(|item| item.is_list()) {
                let ncols = items
                    .iter()
                    .map(|row| row.as_array().map(|r| r.len()).unwrap_or(0))
                    .max()
                    .unwrap_or(0);
                let header: Vec<String> = if is_truthy_columns(columns) {
                    columns.clone().unwrap_or_default()
                } else {
                    (1..=ncols).map(|i| format!("Column {}", i)).collect()
                };
                if header.len() != ncols {
                    return Err(TableFmtError::new(format!(
                        "--columns has {} name(s) but the data has {} column(s)",
                        header.len(),
                        ncols
                    )));
                }
                let mut rows: Vec<Vec<String>> = Vec::new();
                for row in items {
                    let vals = row.as_array().map(|v| v.as_slice()).unwrap_or(&[]);
                    let mut cells: Vec<String> = vals.iter().map(json_value_cell).collect();
                    if cells.len() < ncols {
                        cells.resize(ncols, String::new());
                    }
                    rows.push(cells);
                }
                return Ok((header, rows));
            }
            if is_truthy_columns(columns) && columns.as_ref().map(|c| c.len()) != Some(1) {
                return Err(TableFmtError::new(
                    "--columns must name exactly one column for a list of scalars",
                ));
            }
            let header = match columns {
                Some(c) if !c.is_empty() => vec![c[0].clone()],
                _ => vec!["Value".to_string()],
            };
            let rows: Vec<Vec<String>> = items.iter().map(|item| vec![json_value_cell(item)]).collect();
            Ok((header, rows))
        }
        JsonValue::Object(entries) => {
            let all_lists = !entries.is_empty()
                && entries
                    .iter()
                    .all(|(_, v)| matches!(v, JsonValue::Array(_)));
            if all_lists {
                let lengths: Vec<usize> = entries
                    .iter()
                    .map(|(_, v)| v.as_array().map(|a| a.len()).unwrap_or(0))
                    .collect();
                let first = lengths[0];
                if lengths.iter().all(|&l| l == first) {
                    let n = first;
                    let header: Vec<String> = if is_truthy_columns(columns) {
                        columns.clone().unwrap_or_default()
                    } else {
                        entries.iter().map(|(k, _)| k.clone()).collect()
                    };
                    let mut rows: Vec<Vec<String>> = Vec::new();
                    for i in 0..n {
                        let mut row: Vec<String> = Vec::new();
                        for col in &header {
                            let cell = match data.get(col) {
                                Some(JsonValue::Array(values)) if i < values.len() => {
                                    json_value_cell(&values[i])
                                }
                                _ => String::new(),
                            };
                            row.push(cell);
                        }
                        rows.push(row);
                    }
                    return Ok((header, rows));
                }
            }
            let header: Vec<String> = if is_truthy_columns(columns) {
                columns.clone().unwrap_or_default()
            } else {
                entries.iter().map(|(k, _)| k.clone()).collect()
            };
            if header.is_empty() {
                return Err(TableFmtError::new(
                    "JSON object has no keys to use as columns",
                ));
            }
            let row: Vec<String> = header
                .iter()
                .map(|col| {
                    let v = data.get(col).unwrap_or(&JsonValue::Null);
                    json_value_cell(v)
                })
                .collect();
            Ok((header, vec![row]))
        }
        _ => Err(TableFmtError::new(
            "unsupported JSON shape: expected an array of objects, an array of arrays, or an object",
        )),
    }
}

pub fn json_to_markdown(text: &str, columns: Option<Vec<String>>) -> Result<String, TableFmtError> {
    let data = json::parse(text).map_err(|exc| {
        TableFmtError::new(format!(
            "invalid JSON: {} (line {}, column {})",
            exc.msg, exc.line, exc.col
        ))
    })?;
    let (header, rows) = json_shape_to_rows(&data, &columns)?;
    Ok(table_from_rows(&header, &rows, None))
}

pub fn select_table(tables: &[Table], index: i64) -> Result<&Table, TableFmtError> {
    if tables.is_empty() {
        return Err(TableFmtError::new("no pipe table found in the input"));
    }
    let count = tables.len() as i64;
    if index < -count || index >= count {
        return Err(TableFmtError::new(format!(
            "--table {} is out of range: found {} table(s) (0-based index)",
            index, count
        )));
    }
    let idx = if index < 0 { count + index } else { index };
    Ok(&tables[idx as usize])
}

pub fn table_to_csv(table: &Table) -> String {
    let mut out = String::new();
    let header: Vec<String> = table.header.iter().map(|c| unescape_cell(c)).collect();
    out.push_str(&format_row(&header, ','));
    for row in &table.rows {
        let cells: Vec<String> = row.iter().map(|c| unescape_cell(c)).collect();
        out.push_str(&format_row(&cells, ','));
    }
    out
}

pub fn table_to_json(table: &Table) -> String {
    let mut headers: Vec<String> = Vec::new();
    let mut counts: Vec<(String, usize)> = Vec::new();
    for (i, name) in table.header.iter().enumerate() {
        let unescaped = unescape_cell(name);
        let stripped = py_strip(&unescaped);
        let base = if stripped.is_empty() {
            format!("Column {}", i + 1)
        } else {
            stripped.to_string()
        };
        let count = match counts.iter_mut().find(|(k, _)| k == &base) {
            Some((_, c)) => {
                *c += 1;
                *c
            }
            None => {
                counts.push((base.clone(), 1));
                1
            }
        };
        if count == 1 {
            headers.push(base);
        } else {
            headers.push(format!("{} ({})", base, count));
        }
    }
    let mut records: Vec<JsonValue> = Vec::with_capacity(table.rows.len());
    for row in &table.rows {
        let mut entries: Vec<(String, JsonValue)> = Vec::with_capacity(headers.len());
        for i in 0..headers.len() {
            entries.push((headers[i].clone(), JsonValue::Str(unescape_cell(&row[i]))));
        }
        records.push(JsonValue::Object(entries));
    }
    let mut out = json::dump_pretty(&JsonValue::Array(records));
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::parse_tables;

    #[test]
    fn escape_and_unescape_cell() {
        assert_eq!(escape_cell("  plain  "), "plain");
        assert_eq!(escape_cell("a | b"), r"a \| b");
        assert_eq!(escape_cell("line1\nline2"), "line1<br>line2");
        assert_eq!(escape_cell("crlf\r\nline"), "crlf<br>line");
        assert_eq!(unescape_cell(r"a \| b"), "a | b");
        assert_eq!(unescape_cell("plain"), "plain");
    }

    #[test]
    fn csv_to_markdown_with_headers() {
        let md =
            csv_to_markdown("상품,가격\n노트북,29000\n무선 키보드,89000\n", ',', true).unwrap();
        let tables = parse_tables(&md);
        assert_eq!(tables.len(), 1);
        assert_eq!(tables[0].header, vec!["상품", "가격"]);
        assert_eq!(
            tables[0].rows,
            vec![vec!["노트북", "29000"], vec!["무선 키보드", "89000"]]
        );
        assert!(md.starts_with("| 상품"));
    }

    #[test]
    fn csv_to_markdown_without_headers_generates_column_names() {
        let md = csv_to_markdown("a,b,c\n1,2,3\n", ',', false).unwrap();
        let tables = parse_tables(&md);
        assert_eq!(tables[0].header, vec!["Column 1", "Column 2", "Column 3"]);
        assert_eq!(
            tables[0].rows,
            vec![vec!["a", "b", "c"], vec!["1", "2", "3"]]
        );
    }

    #[test]
    fn csv_to_markdown_quoted_fields_commas_and_pipes() {
        let csv_text = "name,note\n\"Kim, Taeyoon\",\"a | b\"\n\"multi\nline\",x\n";
        let md = csv_to_markdown(csv_text, ',', true).unwrap();
        let tables = parse_tables(&md);
        assert_eq!(
            tables[0].rows,
            vec![vec!["Kim, Taeyoon", r"a \| b"], vec!["multi<br>line", "x"]]
        );
        assert!(md.contains(r"\|"));
    }

    #[test]
    fn csv_to_markdown_custom_delimiters() {
        assert_eq!(parse_delimiter(";").unwrap(), ';');
        assert_eq!(parse_delimiter("tab").unwrap(), '\t');
        assert_eq!(parse_delimiter("\\t").unwrap(), '\t');
        let md = csv_to_markdown("a;b\n1;2\n", parse_delimiter(";").unwrap(), true).unwrap();
        assert_eq!(parse_tables(&md)[0].rows, vec![vec!["1", "2"]]);
        let md_tab =
            csv_to_markdown("a\tb\n1\t2\n", parse_delimiter("tab").unwrap(), true).unwrap();
        assert_eq!(parse_tables(&md_tab)[0].header, vec!["a", "b"]);
    }

    #[test]
    fn parse_delimiter_rejects_multi_char() {
        assert!(parse_delimiter("::").is_err());
        assert!(parse_delimiter("").is_err());
    }

    #[test]
    fn csv_to_markdown_ragged_rows_and_bom() {
        let text = "\u{feff}a,b\n1\n2,3,4\n";
        let md = csv_to_markdown(text, ',', true).unwrap();
        let tables = parse_tables(&md);
        assert_eq!(tables[0].header, vec!["a", "b", "Column 3"]);
        assert_eq!(tables[0].rows, vec![vec!["1", "", ""], vec!["2", "3", "4"]]);
    }

    #[test]
    fn csv_to_markdown_skips_blank_rows_and_errors_on_empty() {
        let md = csv_to_markdown("a,b\n\n1,2\n\n", ',', true).unwrap();
        assert_eq!(parse_tables(&md)[0].rows, vec![vec!["1", "2"]]);
        assert!(csv_to_markdown("", ',', false).is_err());
        assert!(csv_to_markdown("\n\n", ',', false).is_err());
    }

    #[test]
    fn json_list_of_objects_union_columns() {
        let data = r#"[{"name": "김태윤", "years": 10, "active": true}, {"name": "Ada", "years": 7, "skills": ["Python", "R"], "note": "해양 | 방어"}]"#;
        let md = json_to_markdown(data, None).unwrap();
        let tables = parse_tables(&md);
        assert_eq!(
            tables[0].header,
            vec!["name", "years", "active", "skills", "note"]
        );
        assert_eq!(tables[0].rows[0], vec!["김태윤", "10", "true", "", ""]);
        assert_eq!(
            tables[0].rows[1],
            vec!["Ada", "7", "", "[\"Python\", \"R\"]", r"해양 \| 방어"]
        );
    }

    #[test]
    fn json_list_of_objects_columns_option() {
        let data = r#"[{"a": 1, "b": 2, "c": 3}, {"a": 4, "b": 5}]"#;
        let md = json_to_markdown(
            data,
            Some(vec!["c".to_string(), "a".to_string(), "missing".into()]),
        )
        .unwrap();
        let tables = parse_tables(&md);
        assert_eq!(tables[0].header, vec!["c", "a", "missing"]);
        assert_eq!(tables[0].rows, vec![vec!["3", "1", ""], vec!["", "4", ""]]);
    }

    #[test]
    fn json_nested_values_null_and_bool() {
        let data = r#"[{"obj": {"k": [1, 2]}, "n": null, "f": 1.5, "b": false}]"#;
        let md = json_to_markdown(data, None).unwrap();
        let tables = parse_tables(&md);
        assert_eq!(
            tables[0].rows[0],
            vec!["{\"k\": [1, 2]}", "", "1.5", "false"]
        );
    }

    #[test]
    fn json_list_of_lists_with_and_without_columns() {
        let md = json_to_markdown("[[1, 2], [3, 4]]", None).unwrap();
        let tables = parse_tables(&md);
        assert_eq!(tables[0].header, vec!["Column 1", "Column 2"]);
        assert_eq!(tables[0].rows, vec![vec!["1", "2"], vec!["3", "4"]]);

        let md2 = json_to_markdown(
            "[[1, 2], [3, 4]]",
            Some(vec!["x".to_string(), "y".to_string()]),
        )
        .unwrap();
        let tables2 = parse_tables(&md2);
        assert_eq!(tables2[0].header, vec!["x", "y"]);
        assert!(json_to_markdown(
            "[[1, 2], [3, 4]]",
            Some(vec!["x".into(), "y".into(), "z".into()])
        )
        .is_err());
    }

    #[test]
    fn json_list_of_scalars() {
        let md = json_to_markdown(r#"["a", "b", 3]"#, None).unwrap();
        let tables = parse_tables(&md);
        assert_eq!(tables[0].header, vec!["Value"]);
        assert_eq!(tables[0].rows, vec![vec!["a"], vec!["b"], vec!["3"]]);
        let md2 = json_to_markdown(r#"["a"]"#, Some(vec!["item".to_string()])).unwrap();
        assert_eq!(parse_tables(&md2)[0].header, vec!["item"]);
        assert!(json_to_markdown(r#"["a"]"#, Some(vec!["x".into(), "y".into()])).is_err());
    }

    #[test]
    fn json_dict_of_lists_and_single_object() {
        let md = json_to_markdown(r#"{"name": ["김", "이"], "score": [90, 100]}"#, None).unwrap();
        let tables = parse_tables(&md);
        assert_eq!(tables[0].header, vec!["name", "score"]);
        assert_eq!(tables[0].rows, vec![vec!["김", "90"], vec!["이", "100"]]);

        let md2 = json_to_markdown(r#"{"name": "김", "score": 90}"#, None).unwrap();
        let tables2 = parse_tables(&md2);
        assert_eq!(tables2[0].header, vec!["name", "score"]);
        assert_eq!(tables2[0].rows, vec![vec!["김", "90"]]);
    }

    #[test]
    fn json_errors() {
        assert!(json_to_markdown("[]", None).is_err());
        assert!(json_to_markdown("{not json", None).is_err());
        assert!(json_to_markdown("42", None).is_err());
        assert!(json_to_markdown("[{}]", None).is_err());
        assert!(json_to_markdown("{}", None).is_err());
        let err = json_to_markdown("{\n  \"a\": 1,\n  oops\n}", None).unwrap_err();
        assert!(err.0.contains("line"));
    }

    #[test]
    fn parse_columns_arg_cases() {
        assert_eq!(parse_columns_arg(None).unwrap(), None);
        assert_eq!(
            parse_columns_arg(Some("a, b ,c")).unwrap(),
            Some(vec!["a".to_string(), "b".to_string(), "c".to_string()])
        );
        assert!(parse_columns_arg(Some("a,,b")).is_err());
        assert!(parse_columns_arg(Some("a, ")).is_err());
    }

    #[test]
    fn select_table_cases() {
        let tables = parse_tables("| a |\n|---|\n| 1 |\n\n| b |\n|---|\n| 2 |\n");
        assert_eq!(select_table(&tables, 0).unwrap().header, vec!["a"]);
        assert_eq!(select_table(&tables, 1).unwrap().header, vec!["b"]);
        assert_eq!(select_table(&tables, -1).unwrap().header, vec!["b"]);
        assert!(select_table(&tables, 2).is_err());
        assert!(select_table(&[], 0).is_err());
    }

    #[test]
    fn table_to_csv_quotes_and_unescapes() {
        let md = "| 이름 | 메모 |\n| --- | --- |\n| 김, 태윤 | a \\| b |\n| 홍 | plain |\n";
        let table = &parse_tables(md)[0];
        let csv_text = table_to_csv(table);
        assert_eq!(csv_text, "이름,메모\n\"김, 태윤\",a | b\n홍,plain\n");
    }

    #[test]
    fn table_to_json_headers_and_duplicates() {
        let md = "| 이름 | 이름 |  |\n| --- | --- | --- |\n| 김 | 이 | x |\n| a \\| b | c | d |\n";
        let table = &parse_tables(md)[0];
        let data = json::parse(&table_to_json(table)).unwrap();
        let expected_order = vec!["이름", "이름 (2)", "Column 3"];
        for item in data.as_array().unwrap() {
            let keys: Vec<&str> = item
                .as_object()
                .unwrap()
                .iter()
                .map(|(k, _)| k.as_str())
                .collect();
            assert_eq!(keys, expected_order);
        }
        assert_eq!(
            data.as_array().unwrap()[1].get("이름").unwrap().as_str(),
            Some("a | b")
        );
    }

    #[test]
    fn roundtrip_csv_to_markdown_to_csv() {
        let csv_text = "이름,점수\n김,90\n홍길동,100\n";
        let md = csv_to_markdown(csv_text, ',', true).unwrap();
        let back = table_to_csv(&parse_tables(&md)[0]);
        assert_eq!(back, csv_text);
    }
}
