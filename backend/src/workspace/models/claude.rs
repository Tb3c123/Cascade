//! Danh mục claude: Claude Code không có lệnh liệt kê model, nên đọc các id `claude-<dòng>-x-y`
//! có sẵn trong tệp chạy của bản cài (không gọi mạng, không đụng token). Lỗi thì dùng danh sách tay.
use super::{mk_model, ModelItem};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

const FAMILIES: [&str; 4] = ["fable", "opus", "sonnet", "haiku"];
const KEEP_PER_FAMILY: usize = 2;
const FALLBACK: [&str; 5] = ["claude-fable-5-2", "claude-opus-5-6", "claude-sonnet-5-6", "claude-haiku-5-5", "claude-opus-5-5"];

static LAST: Mutex<Option<(PathBuf, u64, Vec<ModelItem>)>> = Mutex::new(None);

/// Chỉ đọc lại tệp chạy (vài trăm MB) khi đường dẫn hoặc thời điểm sửa đổi; gọi trong `spawn_blocking`.
pub(super) fn load(claude_bin: &str) -> Vec<ModelItem> {
    let bin = resolve_binary(claude_bin);
    let stamp = bin.as_deref().map_or(0, super::cache::mtime);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let (Some(p), Some((lp, ls, items))) = (&bin, last.as_ref()) {
        if p == lp && *ls == stamp { return items.clone(); }
    }
    let scanned = bin.as_ref().and_then(|p| std::fs::read(p).ok()).map(|b| scan_ids(&b)).unwrap_or_default();
    if scanned.is_empty() {
        tracing::warn!("Không quét được model trong bản cài Claude Code; dùng danh sách dự phòng");
    }
    let ids: Vec<String> = if scanned.is_empty() { FALLBACK.map(String::from).to_vec() } else { scanned };
    let items = build(&ids);
    if let Some(p) = bin { *last = Some((p, stamp, items.clone())); }
    items
}

/// Danh sách hiển thị: alias trước (luôn trỏ bản mới nhất), sau đó id cụ thể.
pub fn build(ids: &[String]) -> Vec<ModelItem> {
    let efforts: Vec<String> = ["low", "medium", "high", "xhigh", "max"].map(String::from).to_vec();
    let heavy = |f: &str| f == "opus" || f == "fable";
    let mut out: Vec<ModelItem> = FAMILIES.iter()
        .map(|f| mk_model(f, &format!("Claude {} (Alias)", title(f)), "anthropic", heavy(f), efforts.clone()))
        .collect();
    for id in ids {
        let Some((fam, ver)) = split(id) else { continue };
        let label = format!("Claude {} {}.{}", title(fam), ver[0], ver[1]);
        out.push(mk_model(id, &label, "anthropic", heavy(fam), efforts.clone()));
    }
    out
}

/// Lấy id model trong tệp nhị phân: mỗi dòng giữ `KEEP_PER_FAMILY` bản mới nhất.
/// Chuỗi trong tệp chạy nối liền nhau (`claude-sonnet-5-6AZURE…`), nên chỉ đọc `<dòng>-<số>-<số>` rồi dừng.
pub fn scan_ids(bytes: &[u8]) -> Vec<String> {
    let mut by_family: BTreeMap<&str, Vec<[u32; 2]>> = BTreeMap::new();
    let mut i = 0;
    while let Some(pos) = find(&bytes[i..], b"claude-") {
        let start = i + pos + 7;
        if let Some((fam, ver)) = parse_at(&bytes[start..]) {
            let list = by_family.entry(fam).or_default();
            if !list.contains(&ver) { list.push(ver); }
        }
        i = start;
    }
    let mut out = Vec::new();
    for fam in FAMILIES {
        let Some(list) = by_family.get_mut(fam) else { continue };
        list.sort_by(|a, b| b.cmp(a));
        out.extend(list.iter().take(KEEP_PER_FAMILY).map(|v| format!("claude-{fam}-{}-{}", v[0], v[1])));
    }
    out
}

/// `opus-5-6…` → (`opus`, [5, 6]); số tối đa 2 chữ số, bản chính từ 4 trở lên.
fn parse_at(b: &[u8]) -> Option<(&'static str, [u32; 2])> {
    let fam = FAMILIES.iter().copied().find(|f| b.starts_with(f.as_bytes()) && b.get(f.len()) == Some(&b'-'))?;
    let mut rest = &b[fam.len() + 1..];
    let mut ver = [0u32; 2];
    for (k, v) in ver.iter_mut().enumerate() {
        let n = rest.iter().take_while(|c| c.is_ascii_digit()).count();
        if n == 0 || n > 2 { return None; }
        *v = std::str::from_utf8(&rest[..n]).ok()?.parse().ok()?;
        rest = &rest[n..];
        if k == 0 { rest = rest.strip_prefix(b"-")?; }
    }
    (ver[0] >= 4).then_some((fam, ver))
}

fn split(id: &str) -> Option<(&'static str, [u32; 2])> {
    parse_at(id.strip_prefix("claude-")?.as_bytes())
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

fn title(f: &str) -> String {
    let mut c = f.chars();
    c.next().map(|h| h.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// Theo đường dẫn lệnh `claude` tới tệp chạy thật: nếu là script bọc thì lấy đường dẫn `exec` bên trong.
pub(super) fn resolve_binary(bin: &str) -> Option<PathBuf> {
    let path = std::fs::canonicalize(super::cache::which(bin)).ok()?;
    let meta = std::fs::metadata(&path).ok()?;
    if meta.len() > 64 * 1024 { return Some(path); }
    let text = std::fs::read_to_string(&path).ok()?;
    let dir = path.parent().unwrap_or(Path::new("/"));
    let rest = text.lines().find_map(|l| l.split_once("exec ").map(|(_, r)| r.to_string()))?;
    let rest = rest.replace("$(dirname \"$0\")", &dir.to_string_lossy());
    let p = PathBuf::from(rest.trim_start_matches('"').split('"').next()?);
    p.is_file().then_some(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keeps_two_newest_per_family_and_skips_dated_ids() {
        let raw = b"x claude-opus-4-8 claude-opus-5-6May\0claude-opus-5-5 claude-sonnet-4-5-20250929 \
            claude-sonnet-5-6AZURE claude-haiku-5-5claude-fable-5-2 claude-fable-5[1m] claude-opus-5-6 claude-sonnet-3-7";
        let ids = scan_ids(raw);
        assert_eq!(ids, ["claude-fable-5-2", "claude-opus-5-6", "claude-opus-5-5", "claude-sonnet-5-6", "claude-sonnet-4-5", "claude-haiku-5-5"]);
        let items = build(&ids);
        assert_eq!(items[0].id, "fable");
        assert_eq!(items[5].label, "Claude Opus 5.6");
    }
}
