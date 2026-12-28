//! Đọc một mục trong JSON `mcpServers`/`servers`. Lý do bỏ qua chỉ nêu tên biến/trường, không trích giá trị.

use super::custom::{Def, KEEP};
use super::custom_check::check;
use serde_json::{Map, Value};

const KNOWN: [&str; 6] = ["type", "command", "args", "url", "env", "headers"];

pub struct Candidate {
    /// `id` chưa đặt; người gọi quyết định.
    pub def: Def,
    pub secret: Option<String>,
    pub ignored: Vec<String>,
}

/// Tên biến trong `${...}` đầu tiên (bỏ giá trị mặc định đi kèm, nếu có).
fn placeholder(s: &str) -> Option<String> {
    let body = s.split_once("${")?.1;
    let body = body.strip_prefix("env:").or_else(|| body.strip_prefix("input:")).unwrap_or(body);
    Some(body.chars().take_while(|c| c.is_ascii_alphanumeric() || "_-.".contains(*c)).take(64).collect())
}

fn text(v: &Value, what: &str) -> Result<String, String> {
    let s = match v {
        Value::String(s) => s.clone(),
        Value::Number(_) | Value::Bool(_) => v.to_string(),
        _ => return Err(format!("{what} phải là chuỗi.")),
    };
    match placeholder(&s) {
        Some(name) => Err(format!("Không hỗ trợ biến thay thế {name} trong {what}.")),
        None => Ok(s),
    }
}

fn object<'a>(v: &'a Map<String, Value>, key: &str) -> Result<Option<&'a Map<String, Value>>, String> {
    v.get(key).map(|x| x.as_object().ok_or_else(|| format!("{key} phải là object."))).transpose()
}

fn header(def: &mut Def, headers: &Map<String, Value>) -> Result<Option<String>, String> {
    if headers.len() > 1 { return Err("Chỉ hỗ trợ tối đa 1 header.".into()); }
    let Some((name, value)) = headers.iter().next() else { return Ok(None) };
    let value = text(value, "headers")?;
    let prefix = ["Bearer ", "Basic "].into_iter().find(|p| value.starts_with(p)).unwrap_or("");
    let secret = value[prefix.len()..].to_string();
    if !(8..=500).contains(&secret.len()) || !secret.bytes().all(|b| b.is_ascii_graphic()) {
        return Err("Giá trị header phải dài 8–500 ký tự và không chứa khoảng trắng.".into());
    }
    let name = if name.eq_ignore_ascii_case("authorization") { "Authorization" } else { name };
    (def.secret_header, def.secret_prefix) = (Some(name.to_string()), Some(prefix.to_string()));
    Ok(Some(secret))
}

pub fn parse(key: &str, v: &Value) -> Result<Candidate, String> {
    let v = v.as_object().ok_or("Cấu hình server phải là object.")?;
    if let Some(f) = ["cwd", "envFile"].iter().find(|f| v.contains_key(**f)) { return Err(format!("Không hỗ trợ trường {f}.")); }
    let http = match v.get("type").map(|t| t.as_str().unwrap_or("?")) {
        Some("stdio") => false,
        Some("http" | "streamable-http") => true,
        Some(other) => return Err(format!("Không hỗ trợ transport type: {}", other.chars().take(20).collect::<String>())),
        None => match (v.contains_key("command"), v.contains_key("url")) {
            (true, false) => false,
            (false, true) => true,
            (true, true) => return Err("Có cả command và url nên không rõ kiểu.".into()),
            _ => return Err("Thiếu command hoặc url.".into()),
        },
    };
    let mut def = Def { id: "import-check".into(), name: key.into(), kind: if http { "http" } else { "stdio" }.into(), ..Default::default() };
    let unused: &[&str] = if http { &["command", "args", "env"] } else { &["url", "headers"] };
    let ignored = v.keys().filter(|k| !KNOWN.contains(&k.as_str()) || unused.contains(&k.as_str())).cloned().collect();
    let mut secret = None;
    if http {
        def.url = text(v.get("url").unwrap_or(&Value::Null), "url")?;
        if let Some(h) = object(v, "headers")? { secret = header(&mut def, h)?; }
    } else {
        def.command = text(v.get("command").unwrap_or(&Value::Null), "command")?;
        if let Some(args) = v.get("args") {
            let list = args.as_array().ok_or("args phải là mảng.")?;
            def.args = list.iter().map(|a| text(a, "args")).collect::<Result<_, _>>()?;
        }
        for (k, value) in object(v, "env")?.into_iter().flatten() {
            let value = text(value, &format!("env {k}"))?;
            if value == KEEP { return Err(format!("Biến env {k} chỉ là dấu che, không có giá trị thật.")); }
            def.env.insert(k.clone(), value);
        }
    }
    // Cùng bộ kiểm tra với lúc lưu, để mục "sẵn sàng" không hỏng ở bước ghi.
    check(&mut def).map_err(|e| e.to_string())?;
    Ok(Candidate { def, secret, ignored })
}
