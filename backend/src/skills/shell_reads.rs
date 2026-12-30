//! Tệp mà một lệnh shell mở để đọc trọn (`cat`, `sed -n`, `head`…); bỏ `grep`, `ls` và đường dẫn có ký tự đại diện.
use std::path::{Path, PathBuf};

const READERS: [&str; 7] = ["cat", "sed", "head", "tail", "nl", "less", "bat"];
const SHELLS: [&str; 4] = ["sh", "bash", "zsh", "dash"];

/// Tách lệnh theo `&&`, `||`, `;`, `|`, xuống dòng (ngoài dấu nháy); mỗi phần là danh sách từ đã bỏ nháy.
fn segments(cmd: &str) -> Vec<Vec<String>> {
    let (mut out, mut words) = (vec![], vec![]);
    let (mut word, mut open, mut quote) = (String::new(), false, None::<char>);
    let mut chars = cmd.chars().peekable();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(q), _) if c == q => quote = None,
            (Some('"'), '\\') if matches!(chars.peek(), Some('"' | '\\' | '$' | '`')) => word.extend(chars.next()),
            (Some(_), _) => word.push(c),
            (None, '\'' | '"') => { quote = Some(c); open = true; }
            (None, '\\') => { word.extend(chars.next().filter(|n| *n != '\n')); open = true; }
            (None, '&') if word.ends_with('>') => word.push(c),
            (None, ';' | '|' | '&' | '\n') => {
                if open || !word.is_empty() { words.push(std::mem::take(&mut word)); }
                if !words.is_empty() { out.push(std::mem::take(&mut words)); }
                open = false;
            }
            (None, c) if c.is_whitespace() => {
                if open || !word.is_empty() { words.push(std::mem::take(&mut word)); }
                open = false;
            }
            (None, _) => word.push(c),
        }
    }
    if open || !word.is_empty() { words.push(word); }
    if !words.is_empty() { out.push(words); }
    out
}

fn base_name(word: &str) -> &str { word.rsplit('/').next().unwrap_or(word) }

/// Bỏ phần chuyển hướng ra tệp: `cat a > b` không đọc `b`.
fn without_outputs(words: &[String]) -> Vec<&str> {
    let mut out = Vec::new();
    let mut it = words.iter().map(String::as_str);
    while let Some(w) = it.next() {
        match w.find('>') {
            Some(at) if w[..at].chars().all(|c| c.is_ascii_digit() || c == '&') => if w.ends_with('>') { it.next(); },
            _ => out.push(w.trim_start_matches('<')),
        }
    }
    out
}

/// Đường dẫn các tệp tên `name` mà lệnh đọc, ghép với thư mục làm việc (có theo `cd`).
pub fn reads(cmd: &str, cwd: &Path, name: &str) -> Vec<PathBuf> {
    let (mut dir, mut out) = (cwd.to_path_buf(), Vec::new());
    for words in segments(cmd) {
        // `<<EOF`: phần sau là nội dung chứ không phải lệnh.
        if words.iter().any(|w| w.starts_with("<<")) { break; }
        let words = without_outputs(&words);
        let Some((bin, args)) = words.split_first() else { continue };
        let bin = base_name(bin);
        if SHELLS.contains(&bin) {
            let script = args.iter().position(|a| a.starts_with('-') && !a.starts_with("--") && a.ends_with('c')).and_then(|i| args.get(i + 1));
            // Lệnh con ngắn hơn lệnh cha nên đệ quy luôn dừng.
            if let Some(inner) = script { out.extend(reads(inner, &dir, name)); }
        } else if bin == "cd" {
            if let Some(to) = args.first() { dir = dir.join(to); }
        } else if READERS.contains(&bin) {
            if bin == "sed" && (!args.contains(&"-n") || args.iter().any(|a| a.starts_with("-i"))) { continue; }
            out.extend(args.iter().filter(|a| base_name(a) == name && !a.contains(['*', '?', '[', '{', '$', '`', '~'])).map(|a| dir.join(a)));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(cmd: &str) -> Vec<String> {
        reads(cmd, Path::new("/w"), "SKILL.md").iter().map(|p| p.display().to_string()).collect()
    }

    #[test]
    fn only_real_reads_count() {
        for (cmd, want) in [
            ("/bin/bash -lc 'cat /k/a/SKILL.md'", vec!["/k/a/SKILL.md"]),
            (r#"bash -lc "sed -n '1,200p' /k/a/SKILL.md && head -50 b/SKILL.md""#, vec!["/k/a/SKILL.md", "/w/b/SKILL.md"]),
            ("cd /k/a && cat SKILL.md 2>/dev/null | head", vec!["/k/a/SKILL.md"]),
            ("cat '/k/a b/SKILL.md' 2>&1; cat < c/SKILL.md", vec!["/k/a b/SKILL.md"]),
            ("cat x.md > /k/a/SKILL.md", vec![]),
            ("cat x.md >/k/a/SKILL.md", vec![]),
            ("cat <<EOF > /k/a/SKILL.md\ncat /k/b/SKILL.md\nEOF", vec![]),
            ("grep -n x /k/a/SKILL.md; ls /k/a/SKILL.md; cat /k/*/SKILL.md", vec![]),
            ("sed -i s/a/b/ /k/a/SKILL.md; sed s/a/b/ /k/a/SKILL.md", vec![]),
            ("for f in a; do cat \"$f/SKILL.md\"; done", vec![]),
            ("echo 'cat /k/a/SKILL.md'", vec![]),
        ] { 
            let mut want: Vec<String> = want.into_iter().map(String::from).collect();
            if cmd.contains("< c/") { want.push("/w/c/SKILL.md".into()); }
            assert_eq!(found(cmd), want, "{cmd}");
        }
    }
}
