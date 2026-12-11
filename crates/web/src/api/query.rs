/// Builds `?a=1&b=x` with percent-encoding, skipping absent values.
#[derive(Debug, Default, Clone)]
pub struct Query(String);

impl Query {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(mut self, key: &str, value: impl AsRef<str>) -> Self {
        self.0.push(if self.0.is_empty() { '?' } else { '&' });
        self.0.push_str(&encode(key));
        self.0.push('=');
        self.0.push_str(&encode(value.as_ref()));
        self
    }

    pub fn opt<V: ToString>(self, key: &str, value: Option<V>) -> Self {
        match value {
            Some(v) => self.push(key, v.to_string()),
            None => self,
        }
    }

    pub fn finish(self, path: &str) -> String {
        format!("{path}{}", self.0)
    }
}

fn encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_and_skips_missing_values() {
        let q = Query::new().push("q", "kala biru & co").opt("cursor", None::<String>).opt("limit", Some(20));
        assert_eq!(q.finish("/search"), "/search?q=kala%20biru%20%26%20co&limit=20");
        assert_eq!(Query::new().finish("/home"), "/home");
    }
}
