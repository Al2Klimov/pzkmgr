use std::fmt;

#[derive(Debug)]
pub struct Error(&'static str);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

/// Parses RFC 4180 CSV (UTF-8, comma-separated, double-quote-quoted).
/// Empty lines are skipped.
pub fn parse(data: &[u8]) -> Result<Vec<Vec<String>>, Error> {
    let text = std::str::from_utf8(data).map_err(|_| Error("invalid UTF-8"))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);

    let mut records = Vec::new();
    let mut record = Vec::<String>::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut field_started = false;
    let mut at_start = true;
    let mut chars = text.chars().peekable();

    while let Some(c) = chars.next() {
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    quoted = false;
                }
            } else {
                field.push(c);
            }

            continue;
        }

        let was_start = std::mem::replace(&mut at_start, false);

        match c {
            '"' if was_start => {
                quoted = true;
                field_started = true;
            }
            '"' => return Err(Error("unexpected quote")),
            ',' => {
                record.push(std::mem::take(&mut field));
                field_started = true;
                at_start = true;
            }
            '\r' | '\n' => {
                if c == '\r' && chars.peek() == Some(&'\n') {
                    chars.next();
                }

                if field_started || !field.is_empty() || !record.is_empty() {
                    record.push(std::mem::take(&mut field));
                    records.push(std::mem::take(&mut record));
                }

                field_started = false;
                at_start = true;
            }
            _ => {
                field.push(c);
                field_started = true;
            }
        }
    }

    if quoted {
        return Err(Error("unterminated quoted field"));
    }

    if field_started || !field.is_empty() || !record.is_empty() {
        record.push(field);
        records.push(record);
    }

    Ok(records)
}
