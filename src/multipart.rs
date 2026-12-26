fn find(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    if needle.is_empty() || from > haystack.len() {
        return None;
    }

    haystack[from..]
        .windows(needle.len())
        .position(|w| w == needle)
        .map(|p| p + from)
}

fn field_name(headers: &str) -> Option<String> {
    for line in headers.split("\r\n") {
        let (name, value) = line.split_once(':')?;

        if !name.trim().eq_ignore_ascii_case("content-disposition") {
            continue;
        }

        for param in value.split(';') {
            if let Some((k, v)) = param.split_once('=') {
                if k.trim() == "name" {
                    return Some(v.trim().trim_matches('"').to_string());
                }
            }
        }
    }

    None
}

/// Returns the body of the first multipart/form-data part named `name`.
pub fn find_part<'a>(
    body: &'a [u8],
    boundary: &str,
    name: &str,
) -> Result<Option<&'a [u8]>, &'static str> {
    let delim = format!("--{}", boundary).into_bytes();
    let mut pos = find(body, &delim, 0).ok_or("boundary not found in body")? + delim.len();

    loop {
        if body[pos..].starts_with(b"--") {
            return Ok(None);
        }

        if !body[pos..].starts_with(b"\r\n") {
            return Err("malformed boundary line");
        }

        pos += 2;

        let hdr_end = find(body, b"\r\n\r\n", pos - 2).ok_or("unterminated part headers")?;
        let headers = std::str::from_utf8(&body[pos - 2..hdr_end])
            .map_err(|_| "invalid part headers")?
            .trim_start_matches("\r\n");
        let data_start = hdr_end + 4;

        let mut next = delim.clone();
        next.splice(0..0, *b"\r\n");
        let data_end = find(body, &next, data_start)
            .filter(|&p| p >= data_start)
            .ok_or("unterminated part")?;

        if field_name(headers).as_deref() == Some(name) {
            return Ok(Some(&body[data_start..data_end]));
        }

        pos = data_end + next.len();
    }
}
