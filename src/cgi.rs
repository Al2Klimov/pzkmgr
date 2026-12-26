use std::collections::HashMap;
use std::env::{var, vars};
use std::io::{Read, Write, stdin, stdout};

pub struct Request {
    method: String,
    query: Option<String>,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

impl Request {
    pub fn method(&self) -> &str {
        &self.method
    }

    pub fn query(&self) -> Option<&str> {
        self.query.as_deref()
    }

    /// Looks up a request header by its (case-insensitive) name.
    /// The Content-Type is available as well.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .get(&name.to_ascii_lowercase())
            .map(String::as_str)
    }

    pub fn into_body(self) -> Vec<u8> {
        self.body
    }

    fn from_env() -> std::io::Result<Self> {
        let mut headers = HashMap::new();

        for (key, value) in vars() {
            if let Some(name) = key.strip_prefix("HTTP_") {
                headers.insert(name.replace('_', "-").to_ascii_lowercase(), value);
            }
        }

        if let Ok(ct) = var("CONTENT_TYPE") {
            headers.insert("content-type".to_string(), ct);
        }

        let len = var("CONTENT_LENGTH")
            .ok()
            .and_then(|l| l.trim().parse::<u64>().ok())
            .unwrap_or(0);

        let mut body = Vec::new();
        stdin().take(len).read_to_end(&mut body)?;

        Ok(Self {
            method: var("REQUEST_METHOD").unwrap_or_default(),
            query: var("QUERY_STRING").ok().filter(|q| !q.is_empty()),
            headers,
            body,
        })
    }
}

pub struct Response {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Response {
    pub fn insert_header(&mut self, name: &str, value: &str) {
        self.headers.retain(|(n, _)| !n.eq_ignore_ascii_case(name));
        self.headers.push((name.to_string(), value.to_string()));
    }

    fn write_to(&self, out: &mut impl Write) -> std::io::Result<()> {
        write!(out, "Status: {} {}\r\n", self.status, reason(self.status))?;

        for (name, value) in &self.headers {
            write!(out, "{}: {}\r\n", name, value)?;
        }

        out.write_all(b"\r\n")?;
        out.write_all(&self.body)?;
        out.flush()
    }
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        400 => "Bad Request",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        500 => "Internal Server Error",
        511 => "Network Authentication Required",
        _ => "Unknown",
    }
}

pub fn binary_response(status: u16, content_type: &str, body: Vec<u8>) -> Response {
    Response {
        status,
        headers: vec![
            ("Content-Type".to_string(), content_type.to_string()),
            ("Content-Length".to_string(), body.len().to_string()),
        ],
        body,
    }
}

pub fn text_response(status: u16, body: impl Into<String>) -> Response {
    binary_response(
        status,
        "text/plain; charset=utf-8",
        body.into().into_bytes(),
    )
}

pub fn html_response(status: u16, body: impl Into<String>) -> Response {
    binary_response(status, "text/html; charset=utf-8", body.into().into_bytes())
}

pub fn handle(handler: impl FnOnce(Request) -> Response) {
    let resp = match Request::from_env() {
        Ok(req) => handler(req),
        Err(err) => text_response(500, format!("Failed to read request: {}\r\n", err)),
    };

    if let Err(err) = resp.write_to(&mut stdout().lock()) {
        eprintln!("Failed to write response: {}", err);
    }
}
