//! Đưa kết quả đo `/context` vào thẻ claude: số đo thật thay cho phần ước lượng.

use super::{attached::ON_OPEN, cache::Entry, parse::Measured, pct, Breakdown, Category, ContextCliDetail, Item, MemoryItem};

pub fn apply(d: &mut ContextCliDetail, entry: Entry) {
    let m = match entry.out {
        Ok(m) => m,
        Err(why) => {
            (d.breakdown, d.note) = (None, Some(why));
            return;
        }
    };
    if let Some(w) = m.window { (d.window, d.window_source) = (w, "measured"); }
    // `used` vẫn là số của lượt gần nhất vì tự làm mới dựa vào nó; chỉ lấy số đo khi chưa có.
    d.used = d.used.or(Some(m.used));
    let categories = m.rows.iter().map(|r| Category {
        kind: r.kind.clone(), label: r.label.clone(), tokens: r.tokens,
        pct: r.tokens.and_then(|n| pct(n, d.window)), counts: r.counts,
    }).collect();
    d.breakdown = Some(Breakdown { source: "measured", measured_at: Some(entry.at), total: m.used, scaled: false, categories });
    overlay(&mut d.groups.mcp, &m.mcp);
    overlay(&mut d.groups.skills, &m.skills);
    memory(&mut d.groups.memory, &m);
    d.groups.deferred.clone_from(&m.deferred);
}

/// claude đổi ký tự lạ trong tên server thành `_`.
fn same(a: &str, b: &str) -> bool {
    let norm = |s: &str| s.replace(|c: char| !c.is_ascii_alphanumeric() && c != '-', "_").to_lowercase();
    norm(a) == norm(b)
}

/// Mục Cascade đã gắn thì nhận số đo; mục claude tự có thì thêm vào sau.
fn overlay(items: &mut Vec<Item>, measured: &[Item]) {
    for m in measured {
        match items.iter_mut().find(|i| same(&i.id, &m.id)) {
            Some(i) => (i.tokens, i.note) = (m.tokens, m.note.clone()),
            None => items.push(Item { source: if m.source.is_empty() { "claude".into() } else { m.source.clone() }, ..m.clone() }),
        }
    }
}

/// Bảng của claude là danh sách đúng nhất về tệp đã nạp.
fn memory(files: &mut Vec<MemoryItem>, m: &Measured) {
    for f in files.iter_mut() { (f.loaded, f.tokens, f.note) = (false, None, Some(ON_OPEN.into())); }
    for (path, kind, tokens) in &m.memory {
        // `~/` hoặc đường dẫn tương đối: so phần đuôi, xét tệp của dự án trước tệp toàn cục.
        let tail = path.trim_start_matches("~/").trim_start_matches("./");
        let hit = files.iter_mut().rev().filter(|f| !f.loaded).find(|f| f.path == *path || (!path.starts_with('/') && f.path.ends_with(&format!("/{tail}"))));
        match hit {
            Some(f) => (f.loaded, f.tokens, f.note) = (true, *tokens, None),
            None => files.push(MemoryItem {
                name: path.rsplit('/').next().unwrap_or(path).into(), path: path.clone(), loaded: true, tokens: *tokens,
                note: Some(kind.clone()).filter(|k| !k.is_empty()),
            }),
        }
    }
}
