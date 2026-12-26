mod hex_fmt;
mod import_airtable;
mod list_current;
mod nullint_fmt;
mod util;

use pzkmgr::cgi::{Request, Response, handle, html_response, text_response};
use pzkmgr::sqlite::Connection;
use std::env::var_os;

fn main() {
    handle(handler);
}

fn handler(req: Request) -> Response {
    if !req.header("Authorization").is_some() {
        return text_response(
            511,
            format!(
                "\"{}\" header missing.\r\nThe webserver seems not to restrict access to this admin interface.\r\nRefusing operation!\r\n",
                "Authorization"
            ),
        );
    }

    const SEC_FETCH_SITE: &str = "sec-fetch-site";
    const SAME_ORIGIN: &str = "same-origin";
    const NONE: &str = "none";

    let csrf = req.header(SEC_FETCH_SITE);

    if csrf != Some(SAME_ORIGIN) && csrf != Some(NONE) {
        return text_response(
            403,
            format!(
                "\"{}\" header value is none of: {}, {}\r\nEither the browser doesn't support it or this is a CSRF attack.\r\nRefusing operation!\r\n",
                SEC_FETCH_SITE, SAME_ORIGIN, NONE
            ),
        );
    }

    const PZKMGR_DB: &str = "PZKMGR_DB";

    let mut db = match var_os(PZKMGR_DB) {
        None => {
            return text_response(500, format!("Env var \"{}\" missing.\r\n", PZKMGR_DB));
        }
        Some(path) => http500_unless!("Failed to open database", Connection::open(path, false)),
    };

    http500_unless!(
        "Failed to set database lock timeout",
        db.set_busy_timeout(4096)
    );

    http500_unless!(
        "Failed to enforce foreign keys",
        db.execute("PRAGMA foreign_keys = ON")
    );

    match req.query() {
        None => match req.method() {
            "GET" => html_response(200, include_str!("index.html")),
            _ => text_response(405, "Request method must be GET.\r\n"),
        },
        Some("import-airtable") => match req.method() {
            "GET" => html_response(200, include_str!("import-airtable.html")),
            "POST" => util::handle_upload(db, req, import_airtable::handler),
            _ => text_response(405, "Request method must be GET or POST.\r\n"),
        },
        Some("list-current") => match req.method() {
            "GET" => list_current::handler(db, req),
            _ => text_response(405, "Request method must be GET.\r\n"),
        },
        Some(_) => text_response(404, "No such action.\r\n"),
    }
}
