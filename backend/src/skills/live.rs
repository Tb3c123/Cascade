//! Skill mà CLI thật sự mở: đọc từng dòng stream gốc, chỉ xét đầu vào của công cụ, rồi tra bốn nguồn.
use super::{active, effective_skills, resolve, shell_reads::reads};
use crate::config::AppConfig;
use crate::runner::RunSpec;
use serde_json::Value;
use std::collections::HashSet;
use std::path::{Component, Path, PathBuf};

const FILE: &str = "SKILL.md";
/// Nơi các CLI để skill trong một dự án.
const PROJECT_DIRS: [&str; 5] = [".claude/skills", ".agents/skills", ".agent/skills", ".codex/skills", "skills"];

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SkillHit {
    pub slug: String,
    /// `custom` | `plugin` | `kit` | `workspace`.
    pub source: &'static str,
    pub plugin_id: Option<String>,
}

pub struct Watcher { cfg: AppConfig, cli: String, cwd: PathBuf, seen: HashSet<SkillHit> }

fn text<'a>(v: &'a Value, keys: &[&str]) -> Option<&'a str> { keys.iter().find_map(|k| v[*k].as_str()).filter(|s| !s.is_empty()) }

/// Thư mục con trực tiếp của `root` chứa tệp, tức là slug.
fn slug_under(root: &Path, file: &Path) -> Option<String> {
    let mut parts = file.strip_prefix(root).ok()?.components();
    match (parts.next()?, parts.next()?) { (Component::Normal(slug), _) => Some(slug.to_str()?.to_string()), _ => None }
}

impl Watcher {
    pub fn new(cfg: &AppConfig, spec: &RunSpec) -> Self {
        Self { cfg: cfg.clone(), cli: spec.cli.clone(), cwd: spec.cwd.clone(), seen: HashSet::new() }
    }

    /// Skill mới thấy lần đầu trong lượt chạy này.
    pub fn record(&mut self, line: &str) -> Vec<SkillHit> {
        if !line.contains(FILE) && !line.contains("\"Skill\"") { return vec![]; }
        let Ok(v) = serde_json::from_str::<Value>(line.trim()) else { return vec![] };
        let hits: Vec<_> = self.opened(&v).iter().filter_map(|p| self.classify(p)).collect();
        hits.into_iter().filter(|h| self.seen.insert(h.clone())).collect()
    }

    fn opened(&self, v: &Value) -> Vec<PathBuf> {
        let shell = |cmd: Option<&str>| cmd.map(|c| reads(c, &self.cwd, FILE)).unwrap_or_default();
        let file = |path: Option<&str>| path.map(|p| vec![self.cwd.join(p)]).unwrap_or_default();
        match self.cli.as_str() {
            "claude" if v["type"] == "assistant" => {
                let items = v["message"]["content"].as_array().into_iter().flatten().filter(|i| i["type"] == "tool_use");
                items.flat_map(|i| match i["name"].as_str() {
                    Some("Read") => file(text(&i["input"], &["file_path", "path"])),
                    Some("Skill") => text(&i["input"], &["skill", "command", "name"]).and_then(|n| self.named(n)).into_iter().collect(),
                    Some("Bash") => shell(text(&i["input"], &["command"])),
                    _ => vec![],
                }).collect()
            }
            "codex" if v["item"]["type"] == "command_execution" => shell(v["item"]["command"].as_str()),
            "agy" => {
                let step = if v["step_update"].is_object() { &v["step_update"] } else { v };
                let raw = [&step["tool_info"]["parameters"], &step["input"], &step["tool_input"]].into_iter().find(|p| !p.is_null());
                let decoded = raw.and_then(Value::as_str).and_then(|s| serde_json::from_str::<Value>(s).ok());
                let Some(input) = decoded.as_ref().or(raw) else { return vec![] };
                match text(step, &["tool_name", "tool"]) {
                    Some("read_file" | "view_file") => file(text(input, &["path", "file_path", "absolute_path", "AbsolutePath"])),
                    Some("run_command") => shell(text(input, &["command", "CommandLine"])),
                    _ => vec![],
                }
            }
            _ => vec![],
        }
    }

    /// Công cụ `Skill` của claude chỉ nói tên (có thể kèm tiền tố plugin): tìm tệp theo đúng thứ tự nguồn.
    fn named(&self, raw: &str) -> Option<PathBuf> {
        let slug = raw.trim().trim_start_matches('/').split_whitespace().next()?.rsplit(':').next()?;
        if slug.is_empty() || slug.starts_with('.') || slug.contains(['/', '\\']) { return None; }
        let shared = [active::dir(&self.cfg, &self.cli), self.cfg.shared_dir.join("dev_skills")];
        shared.into_iter().chain(PROJECT_DIRS.iter().map(|d| self.cwd.join(d))).map(|d| d.join(slug).join(FILE)).find(|p| p.is_file())
    }

    /// Xét cả đường dẫn thật: skill trong dự án thường là liên kết mềm tới bộ kit chung.
    fn classify(&self, path: &Path) -> Option<SkillHit> {
        if path.file_name()? != FILE { return None; }
        let real = path.canonicalize().ok()?;
        let plain = !path.components().any(|c| c == Component::ParentDir);
        let forms: Vec<&Path> = plain.then_some(path).into_iter().chain([real.as_path()]).collect();
        let find = |root: PathBuf| {
            let roots = [root.canonicalize().ok(), Some(root)];
            forms.iter().find_map(|f| roots.iter().flatten().find_map(|r| slug_under(r, f)))
        };
        if let Some(slug) = find(active::dir(&self.cfg, &self.cli)) { return Some(managed(&self.cfg, slug, "custom")); }
        if let Some(slug) = find(self.cfg.shared_dir.join("dev_skills")) { return Some(SkillHit { slug, source: "kit", plugin_id: None }); }
        // Chat chạy trên worktree vẫn có thể đọc skill ở thư mục gốc của dự án.
        let main = crate::worktree::git::main_ai_dir(&self.cwd).and_then(|d| Path::new(&d).parent().map(Path::to_path_buf));
        let slug = [Some(self.cwd.clone()), main].into_iter().flatten()
            .find_map(|root| PROJECT_DIRS.iter().find_map(|d| find(root.join(d))))?;
        Some(SkillHit { slug, source: "workspace", plugin_id: None })
    }
}

fn managed(cfg: &AppConfig, slug: String, fallback: &'static str) -> SkillHit {
    match effective_skills(cfg).into_iter().find(|s| s.slug == slug) {
        Some(s) => SkillHit { slug, source: s.source.key(), plugin_id: s.plugin_id },
        None => SkillHit { slug, source: fallback, plugin_id: None },
    }
}

/// Skill được gắn cho chat; bỏ skill đang tắt hoặc không bật cho CLI này.
pub fn assigned(cfg: &AppConfig, cli: &str, slugs: &[String]) -> Vec<SkillHit> {
    if slugs.is_empty() { return vec![]; }
    let all = effective_skills(cfg);
    slugs.iter().filter(|s| resolve(cfg, &all, cli, s).is_some()).map(|s| managed(cfg, s.clone(), "kit")).collect()
}
