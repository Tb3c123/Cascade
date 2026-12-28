//! Dựng `Active` từ định nghĩa đã phân tích và giá trị người dùng nhập. Không chạy `mcp::fill`.

use super::mcp_def::Def;
use super::mcp_vars::{expand, names, ROOT};
use crate::mcp::{Active, Header};
use std::collections::BTreeMap;
use std::path::Path;

/// Đường dẫn tuyệt đối của tệp tương đối đi kèm plugin.
pub fn bundled(root: &Path, s: &str) -> Option<String> {
    if s.starts_with(['/', '-', '@']) || s.contains("://") || !s.contains(['.', '/']) { return None; }
    let file = std::fs::canonicalize(root.join(s)).ok()?;
    (file.is_file() && file.starts_with(root)).then(|| file.to_string_lossy().into_owned())
}

/// `(giá trị cuối, có chứa giá trị người dùng nhập)`.
fn fill(d: &Def, inputs: &BTreeMap<String, String>, s: &str) -> Result<(String, bool), String> {
    let private = names(s).is_some_and(|n| n.iter().any(|n| n != ROOT));
    let root = d.root.to_string_lossy();
    let out = expand(s, |n| if n == ROOT { Some(root.to_string()) } else { inputs.get(n).cloned() })
        .ok_or("Chưa nhập đủ giá trị cho MCP")?;
    Ok((out, private))
}

pub fn build(d: &Def, id: &str, name: &str, inputs: &BTreeMap<String, String>) -> Result<Active, String> {
    if let Some(r) = &d.reason { return Err(r.clone()); }
    let path = |s: &str| -> Result<String, String> {
        let v = fill(d, inputs, s)?.0;
        Ok(bundled(&d.root, &v).unwrap_or(v))
    };
    let (mut fixed, mut own, mut headers) = (Vec::new(), Vec::new(), Vec::new());
    for (k, v) in &d.env {
        let (value, private) = fill(d, inputs, v)?;
        if private { own.push((k.clone(), value)); } else { fixed.push((k.clone(), value)); }
    }
    for (k, v) in &d.headers {
        let (value, private) = fill(d, inputs, v)?;
        headers.push(Header { name: k.clone(), value, private });
    }
    let command = if d.command.is_empty() { String::new() } else { path(&d.command)? };
    Ok(Active {
        id: id.into(), name: name.into(), command, url: fill(d, inputs, &d.url)?.0,
        args: d.args.iter().map(|a| path(a)).collect::<Result<_, _>>()?,
        static_env: fixed, env: own, headers, key: None, secret: None,
    })
}
