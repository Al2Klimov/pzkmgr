use pzkmgr::cgi::{Request, Response, binary_response, handle, text_response};
use pzkmgr::sqlite::Connection;
use pzkmgr::vcard::{VCard, escape_text};
use std::env::var_os;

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
        db.prepare("SELECT * FROM person WHERE id IN (SELECT person_id FROM pzk WHERE snapshot_time = (SELECT max(snapshot_time) FROM pzk))")
    );

    let mut body = Vec::<u8>::new();

    while http500_unless!("Failed to fetch row", query.step()) {
        let row = &query;
        let mut vc = VCard::new();

        let name = read_col!(row, "name", read_text_required);
        let url = read_col!(row, "url", read_text);
        let address = read_col!(row, "address", read_text);
        let birth_year = read_col!(row, "birth_year", read_i64);
        let birth_month = read_col!(row, "birth_month", read_i64);
        let birth_day = read_col!(row, "birth_day", read_i64);

        vc.add_property("VERSION", "3.0");
        vc.add_property("FN", &escape_text(&name));

        match (birth_month, birth_day) {
            (Some(month), Some(day)) => {
                vc.add_property(
                    "BDAY;VALUE=DATE",
                    &match birth_year {
                        None => format!("--{:0>2}{:0>2}", month, day),
                        Some(year) => format!("{:0>4}{:0>2}{:0>2}", year, month, day),
                    },
                );
            }
            _ => {}
        }

        match url {
            None => {}
            Some(uri) => {
                vc.add_property("URL", &uri);
            }
        }

        match address {
            None => {}
            Some(address) => {
                vc.add_property(
                    "LABEL",
                    &escape_text(&address.replace("\r\n", " ").replace(['\r', '\n'], " ")),
                );
            }
        }

        body.extend_from_slice(vc.generate().as_bytes());
    }

    let mut resp = binary_response(200, "text/vcard; charset=utf-8", body);

    resp.insert_header("Content-Disposition", "attachment; filename=\"pzkmgr.vcf\"");

    resp
}
