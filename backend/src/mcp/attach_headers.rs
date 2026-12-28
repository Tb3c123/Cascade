//! Nhiều header của MCP http (plugin). Codex: header tĩnh vào `http_headers`, header chứa giá trị người dùng
//! nhập đi qua biến môi trường + `env_http_headers`.

use super::Active;

fn var(a: &Active, n: usize) -> String {
    format!("CASCADE_MCP_{}_H{n}", a.id.to_uppercase().replace('-', "_"))
}

/// Biến đặt cho tiến trình codex.
pub fn vars(a: &Active) -> impl Iterator<Item = (String, String)> + '_ {
    a.headers.iter().enumerate().filter(|(_, h)| h.private).map(|(n, h)| (var(a, n), h.value.clone()))
}

fn table(rows: Vec<(&str, String)>) -> String {
    let rows: Vec<String> = rows.into_iter().map(|(k, v)| format!("{}={}", serde_json::json!(k), serde_json::json!(v))).collect();
    format!("{{{}}}", rows.join(","))
}

pub fn overrides(a: &Active, key: &str) -> Vec<String> {
    let rows = |private: bool| -> Vec<(&str, String)> {
        a.headers.iter().enumerate().filter(|(_, h)| h.private == private)
            .map(|(n, h)| (h.name.as_str(), if private { var(a, n) } else { h.value.clone() })).collect()
    };
    let mut out = Vec::new();
    for (field, private) in [("http_headers", false), ("env_http_headers", true)] {
        let found = rows(private);
        if !found.is_empty() { out.push(format!("{key}.{field}={}", table(found))); }
    }
    out
}
