//! Thư viện kit để xem trong app: 11 vai trò, skill trong CATALOG.md, các tệp luật.
//! Chỉ đọc; đường dẫn trả về tính từ thư mục kit để giao diện mở ở tab phải.

use crate::config::AppConfig;
use crate::error::AppError;
use crate::skills::{check, store, Source};
use crate::workspace::{catalog, roles};
use serde::Serialize;
use std::fs;
use std::path::Path;

/// Vai trò được mô tả trong tệp này, nên bấm vào vai trò thì mở tệp này.
pub const AGENTS_DOC: &str = "templates/DEV_TEAM_RULES.md";
/// Tệp luật: mọi `templates/*.md` và quy tắc của người dùng. `memory/HOST.md` là cấu hình máy, không hiện.
const RULE_DIR: &str = "templates";
const USER_RULES: &str = "memory/USER.md";

#[derive(Debug, Serialize, PartialEq)]
pub struct Doc { pub path: String, pub title: String }

#[derive(Debug, Serialize)]
pub struct Skill { pub slug: String, pub category: String, pub summary: String, pub path: String, pub exists: bool, pub source: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plugin_id: Option<String> }

#[derive(Debug, Serialize)]
pub struct Agent { pub id: String, pub name: String, pub group: String, pub duty: String }

#[derive(Debug, Serialize)]
pub struct Library {
    pub kit_dir: String,
    pub agents: Vec<Agent>,
    pub agents_doc: Option<String>,
    pub skills: Vec<Skill>,
    pub rules: Vec<Doc>,
}

/// Dòng `# ` đầu tiên của tệp, không có thì dùng tên tệp.
fn title(path: &Path) -> String {
    let text = fs::read_to_string(path).unwrap_or_default();
    text.lines().find_map(|l| l.strip_prefix("# ")).map(|t| t.trim().to_string()).filter(|t| !t.is_empty())
        .unwrap_or_else(|| path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
}

pub fn rules(kit: &Path) -> Vec<Doc> {
    let mut names: Vec<String> = fs::read_dir(kit.join(RULE_DIR)).into_iter().flatten().flatten()
        .filter(|e| e.path().is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".md"))
        .collect();
    names.sort();
    let mut paths: Vec<String> = names.into_iter().map(|n| format!("{RULE_DIR}/{n}")).collect();
    if kit.join(USER_RULES).is_file() {
        paths.push(USER_RULES.to_string());
    }
    paths.into_iter().map(|p| Doc { title: title(&kit.join(&p)), path: p }).collect()
}

pub fn library(config: &AppConfig) -> Result<Library, AppError> {
    let kit = &config.shared_dir;
    let mut skills: Vec<Skill> = catalog::load_skill_catalog(config)?.into_iter().map(|s| Skill {
        exists: kit.join(&s.path).is_file(),
        slug: s.slug, category: s.category, summary: s.summary, path: s.path, source: "system", plugin_id: None,
    }).collect();
    // Skill tùy chỉnh nằm ngoài kit: giao diện đọc nội dung qua `/api/skills/:slug`.
    skills.extend(store::load(config).skills.into_keys().filter_map(|slug| {
        let summary = check::inspect(&store::read_content(config, &slug)?).description;
        let path = format!("skills/{slug}/SKILL.md");
        Some(Skill { slug, category: "Tùy chỉnh".into(), summary, path, exists: true, source: "custom", plugin_id: None })
    }));
    // Skill của plugin: đọc nội dung qua `/api/plugins/:id/skills/:slug`.
    skills.extend(crate::skills::effective_skills(config).into_iter().filter(|s| s.source == Source::Plugin && s.content.is_some()).map(|s| {
        let path = format!("plugins/{}/skills/{}/SKILL.md", s.plugin_id.as_deref().unwrap_or_default(), s.slug);
        Skill { slug: s.slug, category: s.source.category().into(), summary: s.description, path, exists: true, source: "plugin", plugin_id: s.plugin_id }
    }));
    let agents = roles::MICRO_AGENTS.iter().map(|(id, name, group, duty)| Agent {
        id: (*id).into(), name: (*name).into(), group: (*group).into(), duty: (*duty).into(),
    }).collect();
    Ok(Library {
        kit_dir: kit.to_string_lossy().into_owned(),
        agents,
        agents_doc: kit.join(AGENTS_DOC).is_file().then(|| AGENTS_DOC.to_string()),
        skills,
        rules: rules(kit),
    })
}
