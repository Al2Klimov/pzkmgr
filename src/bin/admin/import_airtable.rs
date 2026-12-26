use crate::{hex_fmt::HexFmt, http500_unless};
use pzkmgr::{
    cgi::{Response, text_response},
    csv,
    sqlite::Connection,
};
use std::time::{SystemTime, UNIX_EPOCH};

pub(crate) fn handler(db: Connection, file: &[u8]) -> Response {
    http500_unless!(
        "Failed to init database",
        db.execute(include_str!("schema.sql"))
    );

    http500_unless!("Failed to init transaction", db.execute("BEGIN IMMEDIATE"));

    let snapshot_time = http500_unless!(
        "Failed to travel in time",
        SystemTime::now().duration_since(UNIX_EPOCH)
    )
    .as_secs();

    let mut records = match csv::parse(file) {
        Err(err) => return text_response(400, format!("Invalid CSV: {}\r\n", err)),
        Ok(records) => records.into_iter(),
    };

    let headers = match records.next() {
        None => return text_response(400, "Invalid CSV: missing required columns\r\n"),
        Some(headers) => headers,
    };

    let col = |name: &str| headers.iter().position(|h| h.trim() == name);

    let (name_col, url_col, list_col, birthday_col) = match (
        col("ФИО"),
        col("Ссылка"),
        col("Список Мемориала"),
        col("ДР"),
    ) {
        (Some(a), Some(b), Some(c), Some(d)) => (a, b, c, d),
        _ => return text_response(400, "Invalid CSV: missing required columns\r\n"),
    };

    let address_col = col("Адрес для писем");

    for row in records {
        match row.get(name_col).map(String::as_str) {
            None => {}
            Some(_) if row.get(list_col).map(|s| s.trim()) != Some("Общий список") => {}
            Some(name) => {
                let hex_name = HexFmt::new(name.as_bytes());

                http500_unless!(
                    "Failed to INSERT INTO person",
                    db.execute(format!(
                        "INSERT OR IGNORE INTO person(name) VALUES (CAST(unhex('{}') AS TEXT))",
                        hex_name
                    ))
                );

                let url = row.get(url_col).map(|s| s.trim()).unwrap_or("");
                let sql_text = |v: &str| {
                    if v.is_empty() {
                        "NULL".to_string()
                    } else {
                        format!("CAST(unhex('{}') AS TEXT)", HexFmt::new(v.as_bytes()))
                    }
                };
                let url_sql = if url.starts_with("http://") || url.starts_with("https://") {
                    sql_text(url)
                } else {
                    "NULL".to_string()
                };

                let address = address_col
                    .and_then(|c| row.get(c))
                    .map(|s| s.trim())
                    .unwrap_or("");

                let birthday = row
                    .get(birthday_col)
                    .map(|b| {
                        b.trim()
                            .split('/')
                            .map(|p| p.parse::<u32>().ok())
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                let (bd, bm, by) = match birthday[..] {
                    [Some(d), Some(m), Some(y)]
                        if (1..=31).contains(&d)
                            && (1..=12).contains(&m)
                            && (1000..=9999).contains(&y) =>
                    {
                        (d.to_string(), m.to_string(), y.to_string())
                    }
                    _ => ("NULL".to_string(), "NULL".to_string(), "NULL".to_string()),
                };

                http500_unless!(
                        "Failed to UPDATE person",
                        db.execute(format!(
                            "UPDATE person SET url = {}, address = {}, birth_day = {}, birth_month = {}, birth_year = {} WHERE name = CAST(unhex('{}') AS TEXT)",
                            url_sql,
                            sql_text(address),
                            bd,
                            bm,
                            by,
                            hex_name
                        ))
                    );

                http500_unless!(
                        "Failed to INSERT INTO pzk",
                        // Duplicate name in input => same person_id twice => INSERT OR IGNORE
                        db.execute(format!(
                            "INSERT OR IGNORE INTO pzk VALUES ({}, (SELECT id FROM person WHERE name = CAST(unhex('{}') AS TEXT)))",
                            snapshot_time, hex_name
                        ))
                    );
            }
        }
    }

    http500_unless!("Failed to commit transaction", db.execute("COMMIT"));

    return text_response(200, "Success.\r\n");
}
