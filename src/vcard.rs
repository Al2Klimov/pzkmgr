/// Escapes a vCard 3.0 TEXT value.
pub fn escape_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());

    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            ';' => out.push_str("\\;"),
            ',' => out.push_str("\\,"),
            '\r' => {}
            '\n' => out.push_str("\\n"),
            _ => out.push(c),
        }
    }

    out
}

fn fold(line: &str, out: &mut String) {
    let mut len = 0;

    for c in line.chars() {
        let w = c.len_utf8();

        if len + w > 75 {
            out.push_str("\r\n ");
            len = 1;
        }

        out.push(c);
        len += w;
    }

    out.push_str("\r\n");
}

#[derive(Default)]
pub struct VCard {
    lines: Vec<String>,
}

impl VCard {
    pub fn new() -> Self {
        Self::default()
    }

    /// `name` may include parameters, e.g. "BDAY;VALUE=DATE".
    /// `value` must already be escaped.
    pub fn add_property(&mut self, name: &str, value: &str) {
        self.lines.push(format!("{}:{}", name, value));
    }

    pub fn generate(&self) -> String {
        let mut out = String::new();

        fold("BEGIN:VCARD", &mut out);

        for line in &self.lines {
            fold(line, &mut out);
        }

        fold("END:VCARD", &mut out);

        out
    }
}
