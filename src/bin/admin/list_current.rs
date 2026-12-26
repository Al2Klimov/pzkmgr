use crate::{http500_unless, nullint_fmt::NullIntFmt};
use pzkmgr::{
    cgi::{Request, Response, html_response, text_response},
    html::escape,
    sqlite::Connection,
};

pub(crate) fn handler(db: Connection, _: Request) -> Response {
    macro_rules! read_col {
        ($row:expr, $col:expr, $read:ident) => {
            http500_unless!(format!("Failed to read column {}", $col), $row.$read($col))
        };
    }

    let mut rows = String::new();

    let mut query = http500_unless!(
        "Failed to prepare query",
        db.prepare("SELECT *, (SELECT date(min(snapshot_time), 'unixepoch') FROM pzk WHERE person_id=id) AS ctime FROM person WHERE id IN (SELECT person_id FROM pzk WHERE snapshot_time = (SELECT max(snapshot_time) FROM pzk)) ORDER BY id DESC")
    );

    while http500_unless!("Failed to fetch row", query.step()) {
        let row = &query;
        let name = read_col!(row, "name", read_text_required);
        let url = read_col!(row, "url", read_text);
        let birth_year = read_col!(row, "birth_year", read_i64);
        let birth_month = read_col!(row, "birth_month", read_i64);
        let birth_day = read_col!(row, "birth_day", read_i64);
        let ctime = read_col!(row, "ctime", read_text_required);

        let url_attr = match url {
            None => String::new(),
            Some(uri) => format!(" value=\"{}\"", escape(&uri)),
        };

        rows.push_str(&format!(
            "<tr><td>{}</td><td>{}</td><td><input type=\"text\" readonly=\"\"{}><input type=\"text\" readonly=\"\" size=\"10\" value=\"{}.{}.{}\"></td></tr>",
            escape(&ctime),
            escape(&name),
            url_attr,
            NullIntFmt::new(birth_day, Some(2), "--"),
            NullIntFmt::new(birth_month, Some(2), "--"),
            NullIntFmt::new(birth_year, Some(4), "----")
        ));
    }

    html_response(
        200,
        format!(
            "<!DOCTYPE html><html><head><style>@media (prefers-color-scheme: dark) {{ html {{ filter: invert(1); }} }}</style></head><body><table><tr><th>Created</th><th>Name</th><th>URL, Birthday</th></tr>{}</table></body></html>",
            rows
        ),
    )
}
