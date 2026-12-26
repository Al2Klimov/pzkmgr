use pzkmgr::cgi::{Request, Response, binary_response, handle, text_response};
use pzkmgr::sqlite::Connection;
use std::{env::var_os, io::Write};

fn main() {
    handle(handler);
}

fn handler(_: Request) -> Response {
    macro_rules! http500_unless {
        ($errmsg:expr, $result:expr) => {
            match $result {
                Ok(v) => v,
                Err(err) => {
                    eprintln!("{}: {}", $errmsg, err);
                    return text_response(500, "Error\r\n");
                }
            }
        };
    }

    macro_rules! read_col {
        ($row:expr, $col:expr, $read:ident) => {
            http500_unless!(format!("Failed to read column {}", $col), $row.$read($col))
        };
    }

    const PZKMGR_DB: &str = "PZKMGR_DB";

    let mut db = match var_os(PZKMGR_DB) {
        None => {
            eprintln!("Env var \"{}\" missing.", PZKMGR_DB);
            return text_response(500, "Error\r\n");
        }
        Some(path) => http500_unless!("Failed to open database", Connection::open(path, true)),
    };

    http500_unless!(
        "Failed to set database lock timeout",
        db.set_busy_timeout(4096)
    );

    let mut query = http500_unless!(
        "Failed to prepare query",
        db.prepare("SELECT snapshot_time, COUNT(*) AS people FROM pzk GROUP BY snapshot_time ORDER BY snapshot_time")
    );

    let mut body = Vec::<u8>::new();

    writeln!(&mut body, "snapshot_time,people").unwrap();

    while http500_unless!("Failed to fetch row", query.step()) {
        let row = &query;

        writeln!(
            &mut body,
            "{},{}",
            read_col!(row, "snapshot_time", read_i64).unwrap_or_default(),
            read_col!(row, "people", read_i64).unwrap_or_default()
        )
        .unwrap();
    }

    let mut resp = binary_response(200, "text/csv; charset=utf-8", body);

    resp.insert_header(
        "Content-Disposition",
        "attachment; filename=\"pzkmgr-chart.csv\"",
    );

    resp
}
