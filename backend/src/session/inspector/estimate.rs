//! Ước lượng phần nền cho CLI không tự báo phân rã. Tổng luôn là số đo thật; chỉ phần nền là ước lượng.

use super::{pct, Breakdown, Category};

pub const REST: &str = "Hội thoại & phần chưa tách được";

/// Chữ ASCII khoảng 4 ký tự một token, chữ có dấu khoảng 1,5.
pub fn tokens(text: &str) -> i64 {
    let ascii = text.bytes().filter(u8::is_ascii).count();
    let wide = text.chars().count() - ascii;
    (ascii as f64 / 4.0 + wide as f64 / 1.5).ceil() as i64
}

/// `base`: `(kind, nhãn, token)` của phần nền. Vượt `used` thì co theo tỷ lệ. Chưa đo được `used` thì không đoán.
pub fn breakdown(used: Option<i64>, window: i64, base: &[(&str, &str, i64)]) -> Option<Breakdown> {
    let used = used.filter(|n| *n > 0)?;
    let sum: i64 = base.iter().map(|b| b.2).sum();
    let scaled = sum > used;
    let part = |n: i64| if scaled { (i128::from(n) * i128::from(used) / i128::from(sum)) as i64 } else { n };
    let row = |kind: &str, label: &str, n: i64| Category {
        kind: kind.into(), label: label.into(), tokens: Some(n), pct: pct(n, window), counts: true,
    };
    let mut categories: Vec<Category> = base.iter().filter(|b| b.2 > 0).map(|(k, l, n)| row(k, l, part(*n))).collect();
    let known: i64 = categories.iter().filter_map(|c| c.tokens).sum();
    if used > known { categories.push(row("conversation", REST, used - known)); }
    Some(Breakdown { source: "estimated", measured_at: None, total: used, scaled, categories })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_ascii_and_accented_text_differently() {
        assert_eq!((tokens(""), tokens("abcdefgh"), tokens("ếếế"), tokens("abcdếếế")), (0, 2, 2, 3));
    }

    #[test]
    fn parts_never_exceed_the_measured_total() {
        assert_eq!(breakdown(None, 1000, &[("system_prompt", "x", 5)]), None);
        assert_eq!(breakdown(Some(0), 1000, &[]), None);
        let fit = breakdown(Some(1000), 10_000, &[("system_prompt", "x", 300), ("memory_files", "y", 200)]).unwrap();
        let of = |b: &Breakdown| b.categories.iter().map(|c| c.tokens.unwrap()).collect::<Vec<_>>();
        assert_eq!((of(&fit), fit.scaled, fit.categories[2].label.as_str(), fit.categories[2].pct), (vec![300, 200, 500], false, REST, Some(5.0)));
        let over = breakdown(Some(100), 10_000, &[("system_prompt", "x", 700), ("memory_files", "y", 200)]).unwrap();
        assert!(over.scaled);
        assert_eq!((over.total, of(&over).iter().sum::<i64>(), of(&over)), (100, 100, vec![77, 22, 1]));
    }
}
