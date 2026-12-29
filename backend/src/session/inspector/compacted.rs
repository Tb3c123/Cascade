//! Lần nén gần nhất của một phiên claude, đọc từ chính tệp phiên nên thấy cả lần claude tự nén.

use crate::config::AppConfig;
use serde_json::Value;
use std::fs::{self, File};
use std::io::{BufRead, BufReader};
use std::path::PathBuf;

/// Tệp phiên nằm trong `projects/<dự án>/<mã>.jsonl`.
fn file(config: &AppConfig, native_id: &str) -> Option<PathBuf> {
    let safe = !native_id.is_empty() && native_id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    if !safe { return None; }
    let name = format!("{native_id}.jsonl");
    fs::read_dir(config.claude_home.join("projects")).ok()?.flatten().map(|d| d.path().join(&name)).find(|p| p.is_file())
}

pub fn last(config: &AppConfig, native_id: &str) -> Option<i64> {
    let mut reader = BufReader::new(File::open(file(config, native_id)?).ok()?);
    let (mut buf, mut found) = (Vec::new(), None);
    while reader.read_until(b'\n', &mut buf).ok()? > 0 {
        found = boundary(&buf).or(found);
        buf.clear();
    }
    found
}

/// Lọc bằng chuỗi trước cho nhanh, rồi mới đọc JSON: tin nhắn có thể chỉ nhắc tới mấy chữ này.
fn boundary(line: &[u8]) -> Option<i64> {
    let text = std::str::from_utf8(line).ok()?;
    if !text.contains("compact_boundary") && !text.contains("compactMetadata") { return None; }
    let v: Value = serde_json::from_str(text).ok()?;
    if v["subtype"] != "compact_boundary" && !v["compactMetadata"].is_object() { return None; }
    unix_of(v["timestamp"].as_str()?)
}

/// `2026-12-22T15:14:43.101Z` (luôn UTC) → giây unix.
fn unix_of(iso: &str) -> Option<i64> {
    let (date, time) = iso.split_once('T')?;
    let nums = |s: &str, sep: char| s.split(sep).map(|n| n.parse::<i64>().ok()).collect::<Option<Vec<_>>>();
    let (d, t) = (nums(date, '-')?, nums(time.get(..8)?, ':')?);
    let ([y, m, day], [h, min, s]) = (d.as_slice(), t.as_slice()) else { return None };
    if !(1..=12).contains(m) || !(1..=31).contains(day) { return None; }
    // Đếm ngày với năm bắt đầu từ tháng 3, để ngày nhuận nằm cuối năm.
    let (y, m) = if *m <= 2 { (y - 1, m + 9) } else { (*y, m - 3) };
    let days = 365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + day - 1 - 719_468;
    Some(days * 86_400 + h * 3600 + min * 60 + s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iso_time_becomes_unix_seconds() {
        for (iso, want) in [("1970-01-01T00:00:00.000Z", 0), ("2000-02-29T12:00:00Z", 951_825_600), ("2026-12-22T15:14:43.101Z", 1_797_952_483)] {
            assert_eq!(unix_of(iso), Some(want), "{iso}");
        }
        assert_eq!((unix_of("2026-13-01T00:00:00Z"), unix_of("hôm qua"), unix_of("2026-01-01T1")), (None, None, None));
    }

    #[test]
    fn only_real_boundaries_count() {
        let real = r#"{"type":"system","subtype":"compact_boundary","timestamp":"1970-01-01T00:01:00.000Z","compactMetadata":{"trigger":"auto"}}"#;
        let talk = r#"{"type":"user","timestamp":"1970-01-01T00:02:00.000Z","message":{"content":"compact_boundary là gì"}}"#;
        assert_eq!((boundary(real.as_bytes()), boundary(talk.as_bytes()), boundary(b"compact_boundary {")), (Some(60), None, None));
    }
}
