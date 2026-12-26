use pzkmgr::{
    cgi::{Request, Response, text_response},
    multipart::find_part,
    sqlite::Connection,
};

#[macro_export]
macro_rules! http400_unless {
    ($errmsg:expr, $result:expr) => {
        match $result {
            Ok(v) => v,
            Err(err) => {
                return text_response(400, format!("{}: {}\r\n", $errmsg, err));
            }
        }
    };
}

#[macro_export]
macro_rules! http500_unless {
    ($errmsg:expr, $result:expr) => {
        match $result {
            Ok(v) => v,
            Err(err) => {
                return text_response(500, format!("{}: {}\r\n", $errmsg, err));
            }
        }
    };
}

pub(crate) fn handle_upload(
    db: Connection,
    req: Request,
    file_handler: impl FnOnce(Connection, &[u8]) -> Response,
) -> Response {
    const BOUNDARY: &str = "boundary=";

    let oboundary = match req.header("Content-Type") {
        None => None,
        Some(cts) => match cts.find(BOUNDARY) {
            None => None,
            Some(pos) => {
                let mut sub = &cts[pos + BOUNDARY.len()..];

                match sub.find(';') {
                    None => {}
                    Some(pos) => {
                        sub = &sub[..pos];
                    }
                }

                match sub.strip_prefix("\"") {
                    None => {}
                    Some(strip) => {
                        sub = strip;
                    }
                }

                match sub.strip_suffix("\"") {
                    None => {}
                    Some(strip) => {
                        sub = strip;
                    }
                }

                Some(sub.to_owned())
            }
        },
    };

    match oboundary {
        None => text_response(400, "Boundary not found in Content-Type header.\r\n"),
        Some(boundary) => {
            let body = req.into_body();

            match find_part(&body, &boundary, "file") {
                Err(err) => text_response(400, format!("Invalid form data: {}\r\n", err)),
                Ok(None) => text_response(400, "File missing.\r\n"),
                Ok(Some(file)) => file_handler(db, file),
            }
        }
    }
}
