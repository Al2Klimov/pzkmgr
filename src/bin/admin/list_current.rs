use crate::{http500_unless, nullint_fmt::NullIntFmt};
use cgi::{Request, Response, html_response, text_response};
use html::{root::Html, tables::Table};
use sqlite::Connection;

pub(crate) fn handler(db: Connection, _: Request) -> Response {
    macro_rules! read_col {
        ($row:expr, $col:expr, $typ:ty) => {
            http500_unless!(
                format!("Failed to read column {}", $col),
                $row.try_read::<$typ, _>($col)
            )
        };
    }

    let mut table = Table::builder();

    table.table_row(|tr| {
        tr.table_header(|th| th.text("Created"))
            .table_header(|th| th.text("Name"))
            .table_header(|th| th.text("URL, Birthday"))
    });

    let query = http500_unless!(
        "Failed to prepare query",
        db.prepare("SELECT *, (SELECT date(min(snapshot_time), 'unixepoch') FROM pzk WHERE person_id=id) AS ctime FROM person WHERE id IN (SELECT person_id FROM pzk WHERE snapshot_time = (SELECT max(snapshot_time) FROM pzk)) ORDER BY id DESC")
    );

    for i in query {
        let row = http500_unless!("Failed to fetch row", i);
        let id = read_col!(row, "id", i64).to_string();
        let name = read_col!(row, "name", &str).to_string();
        let url = read_col!(row, "url", Option<&str>).map(|url| url.to_string());
        let birth_year = read_col!(row, "birth_year", Option<i64>);
        let birth_month = read_col!(row, "birth_month", Option<i64>);
        let birth_day = read_col!(row, "birth_day", Option<i64>);
        let ctime = read_col!(row, "ctime", &str).to_string();

        table.table_row(|tr| {
            tr.table_cell(|td| td.text(ctime))
                .table_cell(|td| td.text(name))
                .table_cell(|td| {
                    td.form(|form| {
                        form.target("_blank")
                            .action("?update-person")
                            .method("POST")
                            .enctype("text/plain")
                            .input(|input| input.name("id").type_("hidden").value(id.clone()))
                            .input(|input| {
                                input.name("url").type_("text");

                                match url {
                                    None => {}
                                    Some(uri) => {
                                        input.value(uri);
                                    }
                                }

                                input
                            })
                            .input(|input| {
                                input
                                    .name("birthday")
                                    .type_("text")
                                    .size("10")
                                    .value(format!(
                                        "{}.{}.{}",
                                        NullIntFmt::new(birth_day, Some(2), "--"),
                                        NullIntFmt::new(birth_month, Some(2), "--"),
                                        NullIntFmt::new(birth_year, Some(4), "----")
                                    ))
                            })
                            .input(|input| input.type_("submit").value("Save"))
                    })
                })
        });
    }

    html_response(
        200,
        Html::builder()
            .head(|head| {
                head.style(|style| {
                    style
                        .text("@media (prefers-color-scheme: dark) { html { filter: invert(1); } }")
                })
            })
            .body(|body| {
                body.table(|tbl| {
                    *tbl = table;
                    tbl
                })
            })
            .build()
            .to_string(),
    )
}
