//! Cron 5 trường (`phút giờ ngày tháng thứ`) theo giờ Việt Nam; thời điểm trả về là unix giây.
use crate::error::AppError;

/// Việt Nam không đổi giờ theo mùa nên chỉ cần một độ lệch cố định.
pub const VN_OFFSET: i64 = 25_200;
const DAY: i64 = 86_400;
/// Đủ xa cho 29/2 qua năm không nhuận như 2100.
const MAX_DAYS: i64 = 366 * 8 + 2;

/// Mỗi trường là một dãy bit: bit n bật nghĩa là giá trị n khớp.
#[derive(Debug)]
pub struct Cron { minute: u64, hour: u64, dom: u64, month: u64, dow: u64, any_dom: bool, any_dow: bool }

impl Cron {
    pub fn parse(expr: &str) -> Result<Self, AppError> {
        let fields: Vec<&str> = expr.split_whitespace().collect();
        let [minute, hour, dom, month, dow] = fields[..] else {
            return Err(bad(format!("Biểu thức cron '{expr}' phải có đúng 5 trường: phút giờ ngày tháng thứ.")));
        };
        let days = field("thứ", dow, 0, 7)?;
        Ok(Self {
            minute: field("phút", minute, 0, 59)?,
            hour: field("giờ", hour, 0, 23)?,
            dom: field("ngày", dom, 1, 31)?,
            month: field("tháng", month, 1, 12)?,
            dow: days | (days >> 7), // 7 cũng là Chủ nhật
            any_dom: dom.starts_with('*'),
            any_dow: dow.starts_with('*'),
        })
    }

    fn day_matches(&self, day: i64) -> bool {
        let (_, month, dom) = civil(day);
        let (by_dom, by_dow) = (has(self.dom, dom), has(self.dow, (day + 4).rem_euclid(7)));
        // Quy ước cron chuẩn: giới hạn cả ngày lẫn thứ thì chỉ cần khớp một trong hai.
        let day_ok = if self.any_dom || self.any_dow { by_dom && by_dow } else { by_dom || by_dow };
        has(self.month, month) && day_ok
    }

    /// Lần chạy kế tiếp, luôn sau `now` (unix giây).
    pub fn next_after(&self, now: i64) -> Result<i64, AppError> {
        let start = (now + VN_OFFSET).div_euclid(60) + 1;
        let (first_day, first_minute) = (start.div_euclid(1440), start.rem_euclid(1440));
        for day in first_day..first_day + MAX_DAYS {
            if !self.day_matches(day) { continue; }
            let from = if day == first_day { first_minute } else { 0 };
            if let Some(m) = (from..1440).find(|m| has(self.hour, m / 60) && has(self.minute, m % 60)) {
                return Ok(day * DAY + m * 60 - VN_OFFSET);
            }
        }
        Err(bad("Biểu thức cron không khớp ngày nào trong lịch.".into()))
    }
}

/// Giờ Việt Nam dạng `08:00 25/12`, gắn vào tên chat của từng lần chạy.
pub fn vn_label(ts: i64) -> String {
    let local = ts + VN_OFFSET;
    let (_, month, day) = civil(local.div_euclid(DAY));
    let minute = local.rem_euclid(DAY) / 60;
    format!("{:02}:{:02} {day:02}/{month:02}", minute / 60, minute % 60)
}

fn bad(msg: String) -> AppError { AppError::BadRequest(msg) }

fn has(bits: u64, n: i64) -> bool { bits >> n & 1 == 1 }

fn field(name: &str, raw: &str, min: u32, max: u32) -> Result<u64, AppError> {
    let err = || bad(format!("Trường {name} '{raw}' trong cron không hợp lệ (cho phép {min}-{max}, *, */n, a-b, a,b)."));
    let num = |s: &str| match s.parse::<u32>() {
        Ok(n) if (min..=max).contains(&n) && s.bytes().all(|b| b.is_ascii_digit()) => Ok(n),
        _ => Err(err()),
    };
    let mut bits = 0;
    for part in raw.split(',') {
        let (range, step) = match part.split_once('/') {
            Some((r, s)) => (r, s.parse::<usize>().ok().filter(|n| *n > 0 && *n <= max as usize).ok_or_else(err)?),
            None => (part, 1),
        };
        let (from, to) = match range.split_once('-') {
            _ if range == "*" => (min, max),
            Some((a, b)) => (num(a)?, num(b)?),
            None if step > 1 => return Err(err()),
            None => (num(range)?, num(range)?),
        };
        if from > to { return Err(err()); }
        for n in (from..=to).step_by(step) { bits |= 1 << n; }
    }
    Ok(bits)
}

/// Số ngày từ 1/1/1970 thành (năm, tháng, ngày), theo thuật toán `civil_from_days`.
fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2), month, doy - (153 * mp + 2) / 5 + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 07:00 thứ Sáu 25/12/2026 giờ Việt Nam.
    const FRI_7H: i64 = 1_798_156_800;

    fn next(expr: &str, now: i64) -> i64 { Cron::parse(expr).unwrap().next_after(now).unwrap() }

    #[test]
    fn daily_quarter_hour_and_friday_follow_vietnam_time() {
        assert_eq!(vn_label(FRI_7H), "07:00 25/12");
        assert_eq!(next("0 8 * * *", FRI_7H), FRI_7H + 3600);
        assert_eq!(next("0 8 * * *", FRI_7H + 3600), FRI_7H + 3600 + DAY, "đúng 08:00 thì sang hôm sau");
        assert_eq!(next("*/15 * * * *", FRI_7H + 61), FRI_7H + 900);
        assert_eq!(next("0 18 * * 5", FRI_7H), FRI_7H + 11 * 3600);
        assert_eq!(next("0 18 * * 5", FRI_7H + 12 * 3600), FRI_7H + 11 * 3600 + 7 * DAY);
        assert_eq!(next("30 0 * * *", FRI_7H), FRI_7H + 17 * 3600 + 1800, "00:30 VN còn là hôm trước theo UTC");
    }

    #[test]
    fn lists_ranges_sunday_and_calendar_edges() {
        assert_eq!(next("0 9,14 * * 1-5", FRI_7H + 3 * 3600), FRI_7H + 7 * 3600);
        assert_eq!(next("0 8 * * 7", FRI_7H), next("0 8 * * 0", FRI_7H));
        assert_eq!(vn_label(next("0 0 1 * *", FRI_7H)), "00:00 01/01");
        assert_eq!(vn_label(next("0 8 29 2 *", FRI_7H)), "08:00 29/02");
        assert_eq!(vn_label(next("0 8 1 * 0", FRI_7H)), "08:00 27/12", "ngày 1 hoặc Chủ nhật");
    }

    #[test]
    fn invalid_input_is_explained() {
        for (expr, word) in [("0 8 * *", "5 trường"), ("60 8 * * *", "phút"), ("0 24 * * *", "giờ"), ("*/0 * * * *", "phút"),
            ("0 8 0 * *", "ngày"), ("0 8 * 13 *", "tháng"), ("0 8 * * thu6", "thứ"), ("9-5 * * * *", "phút"), ("", "5 trường")] {
            let msg = Cron::parse(expr).unwrap_err().to_string();
            assert!(msg.contains(word), "{expr}: {msg}");
        }
        assert!(Cron::parse("0 8 31 2 *").unwrap().next_after(FRI_7H).is_err());
    }
}
