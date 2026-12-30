//! Port of Python's `csv` module (excel dialect: quotechar `"`, doublequote on,
//! skipinitialspace off) for the two calls in `convert.py`:
//!
//! - `csv.reader(io.StringIO(text, newline=""), delimiter=delimiter)`
//! - `csv.writer(io.StringIO(), lineterminator="\n")`
//!
//! With `newline=""` the reader sees the raw text: `\r\n`, `\n` and `\r` all
//! end a record outside quotes, while line breaks inside a quoted field are kept
//! verbatim. A dangling quote at EOF is accepted (non-strict mode).

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    StartRecord,
    StartField,
    InField,
    InQuoted,
    QuoteInQuoted,
}

/// Parse the full CSV text into records of fields.
pub fn parse_csv(text: &str, delimiter: char) -> Vec<Vec<String>> {
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut fields: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut state = State::StartRecord;
    let mut i = 0usize;

    // Finish the current record: push the pending field and row.
    fn end_record(fields: &mut Vec<String>, cur: &mut String, rows: &mut Vec<Vec<String>>) {
        fields.push(std::mem::take(cur));
        rows.push(std::mem::take(fields));
    }

    while i < n {
        let c = chars[i];
        match state {
            State::StartRecord => {
                if c == delimiter {
                    fields.push(String::new());
                    state = State::StartField;
                } else if c == '\r' || c == '\n' {
                    if c == '\r' && i + 1 < n && chars[i + 1] == '\n' {
                        i += 1;
                    }
                    rows.push(Vec::new());
                } else if c == '"' {
                    state = State::InQuoted;
                } else {
                    cur.push(c);
                    state = State::InField;
                }
            }
            State::StartField => {
                if c == delimiter {
                    fields.push(std::mem::take(&mut cur));
                } else if c == '\r' || c == '\n' {
                    if c == '\r' && i + 1 < n && chars[i + 1] == '\n' {
                        i += 1;
                    }
                    end_record(&mut fields, &mut cur, &mut rows);
                    state = State::StartRecord;
                } else if c == '"' {
                    state = State::InQuoted;
                } else {
                    cur.push(c);
                    state = State::InField;
                }
            }
            State::InField => {
                if c == delimiter {
                    fields.push(std::mem::take(&mut cur));
                    state = State::StartField;
                } else if c == '\r' || c == '\n' {
                    if c == '\r' && i + 1 < n && chars[i + 1] == '\n' {
                        i += 1;
                    }
                    end_record(&mut fields, &mut cur, &mut rows);
                    state = State::StartRecord;
                } else {
                    cur.push(c);
                }
            }
            State::InQuoted => {
                if c == '"' {
                    state = State::QuoteInQuoted;
                } else {
                    cur.push(c);
                }
            }
            State::QuoteInQuoted => {
                if c == '"' {
                    cur.push('"');
                    state = State::InQuoted;
                } else if c == delimiter {
                    fields.push(std::mem::take(&mut cur));
                    state = State::StartField;
                } else if c == '\r' || c == '\n' {
                    if c == '\r' && i + 1 < n && chars[i + 1] == '\n' {
                        i += 1;
                    }
                    end_record(&mut fields, &mut cur, &mut rows);
                    state = State::StartRecord;
                } else {
                    cur.push(c);
                    state = State::InField;
                }
            }
        }
        i += 1;
    }

    if state != State::StartRecord {
        end_record(&mut fields, &mut cur, &mut rows);
    }
    rows
}

fn field_needs_quoting(field: &str, delimiter: char) -> bool {
    field
        .chars()
        .any(|c| c == delimiter || c == '"' || c == '\n' || c == '\r')
}

/// `csv.writer(lineterminator="\n").writerow(fields)` (QUOTE_MINIMAL, doublequote).
pub fn format_row(fields: &[String], delimiter: char) -> String {
    let mut out = String::new();
    if fields.len() == 1 && fields[0].is_empty() {
        // A single empty field would render as a blank line; Python quotes it.
        out.push_str("\"\"");
        out.push('\n');
        return out;
    }
    for (idx, field) in fields.iter().enumerate() {
        if idx > 0 {
            out.push(delimiter);
        }
        if field_needs_quoting(field, delimiter) {
            out.push('"');
            for c in field.chars() {
                if c == '"' {
                    out.push('"');
                }
                out.push(c);
            }
            out.push('"');
        } else {
            out.push_str(field);
        }
    }
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Vec<Vec<String>> {
        parse_csv(text, ',')
    }

    #[test]
    fn parses_plain_rows_and_line_endings() {
        assert_eq!(
            parse("a,b\n1,2\n"),
            vec![
                vec!["a".to_string(), "b".to_string()],
                vec!["1".to_string(), "2".to_string()]
            ]
        );
        assert_eq!(
            parse("a,b\r\n1,2\r\n"),
            vec![
                vec!["a".to_string(), "b".to_string()],
                vec!["1".to_string(), "2".to_string()]
            ]
        );
        assert_eq!(
            parse("a,b\r1,2\r"),
            vec![
                vec!["a".to_string(), "b".to_string()],
                vec!["1".to_string(), "2".to_string()]
            ]
        );
    }

    #[test]
    fn blank_lines_and_empty_fields() {
        assert_eq!(
            parse("a,b\n\n1,2\n"),
            vec![
                vec!["a".to_string(), "b".to_string()],
                vec![],
                vec!["1".to_string(), "2".to_string()]
            ]
        );
        assert_eq!(parse(","), vec![vec!["".to_string(), "".to_string()]]);
        assert_eq!(parse(",\n"), vec![vec!["".to_string(), "".to_string()]]);
        assert_eq!(parse("\n"), vec![Vec::<String>::new()]);
    }

    #[test]
    fn quoted_fields_keep_newlines_and_escaped_quotes() {
        assert_eq!(
            parse("a,b\n\"x\r\ny\",2\n"),
            vec![
                vec!["a".to_string(), "b".to_string()],
                vec!["x\r\ny".to_string(), "2".to_string()]
            ]
        );
        assert_eq!(
            parse("a,\"b\"\"c\",d\n"),
            vec![vec!["a".to_string(), "b\"c".to_string(), "d".to_string()]]
        );
        assert_eq!(
            parse("\"ab\"c,d\n"),
            vec![vec!["abc".to_string(), "d".to_string()]]
        );
        assert_eq!(
            parse("a,\"b\n"),
            vec![vec!["a".to_string(), "b\n".to_string()]]
        );
    }

    #[test]
    fn custom_delimiters() {
        assert_eq!(
            parse_csv("a;b\n1;2\n", ';'),
            vec![
                vec!["a".to_string(), "b".to_string()],
                vec!["1".to_string(), "2".to_string()]
            ]
        );
        assert_eq!(
            parse_csv("a\tb\n1\t2\n", '\t'),
            vec![
                vec!["a".to_string(), "b".to_string()],
                vec!["1".to_string(), "2".to_string()]
            ]
        );
    }

    #[test]
    fn writer_quotes_like_python() {
        assert_eq!(format_row(&["".to_string()], ','), "\"\"\n");
        assert_eq!(format_row(&["a".to_string()], ','), "a\n");
        assert_eq!(format_row(&["a".to_string(), "".to_string()], ','), "a,\n");
        assert_eq!(format_row(&["a,b".to_string()], ','), "\"a,b\"\n");
        assert_eq!(format_row(&["a\"b".to_string()], ','), "\"a\"\"b\"\n");
        assert_eq!(format_row(&["a\nb".to_string()], ','), "\"a\nb\"\n");
        assert_eq!(format_row(&["a\rb".to_string()], ','), "\"a\rb\"\n");
        assert_eq!(format_row(&["a|b".to_string()], ','), "a|b\n");
        assert_eq!(format_row(&["".to_string(), "".to_string()], ','), ",\n");
    }
}
