//! URL, cây tệp và manifest (không cần git hay mạng).

use super::{manifest, repo_url, tree, FileRec};
use std::fs;
use std::path::PathBuf;

#[test]
fn accepts_only_plain_github_https_urls() {
    let ok = repo_url::parse("https://github.com/Acme/My_Tool.git/").unwrap();
    assert_eq!((ok.url.as_str(), ok.plugin_id.as_str()), ("https://github.com/Acme/My_Tool", "acme-my-tool"));
    assert!(repo_url::parse(&format!("https://github.com/o/{}", "a".repeat(90))).unwrap().plugin_id.len() <= 48);
    for url in ["git@github.com:o/r.git", "ssh://git@github.com/o/r", "file:///tmp/r", "http://github.com/o/r",
        "https://gitlab.com/o/r", "https://github.com:8443/o/r", "https://u@github.com/o/r", "https://github.com@evil.com/o/r",
        "https://github.com/o/r/tree/main", "https://github.com/o/r/blob/main/x", "https://github.com/o/..",
        "https://github.com/o/r?x=1", "https://github.com/o/r#a", "https://github.com/o", "https://github.com/o/r%2f..",
        "https://github.com/-o/r", "https://github.com/o/-r"] {
        assert!(repo_url::parse(url).is_err(), "{url}");
    }
}

fn rec(mode: &str, size: &str, path: &str) -> String { format!("{mode} blob {} {size}\t{path}\0", "a".repeat(40)) }

#[test]
fn tree_counts_symlinks_and_rejects_submodules_traversal_and_limits() {
    let t = tree::parse(format!("{}{}", rec("100755", "3", "a/run.sh"), rec("120000", "4", "link")).as_bytes()).unwrap();
    assert_eq!((t.files.len(), t.files[0].exec, t.symlinks), (1, true, vec!["link".to_string()]));
    let sub = format!("160000 commit {} -\tvendor\0", "b".repeat(40));
    assert!(tree::parse(sub.as_bytes()).unwrap_err().to_string().contains("submodule"));
    for path in ["../x", "a/../x", "/x", ".git/config", "a/.GIT/x", "a\\b"] {
        assert!(tree::parse(rec("100644", "1", path).as_bytes()).is_err(), "{path}");
    }
    assert!(tree::parse(rec("100644", &(tree::MAX_TOTAL + 1).to_string(), "big").as_bytes()).is_err());
    let many: String = (0..=tree::MAX_ENTRIES).map(|i| rec("100644", "1", &format!("f{i}"))).collect();
    assert!(tree::parse(many.as_bytes()).is_err());
}

fn repo(files: &[(&str, &str)], symlinks: &[&str]) -> (PathBuf, tree::Tree) {
    let mut n = [0u8; 8];
    getrandom::getrandom(&mut n).unwrap();
    let root = std::env::temp_dir().join(format!("cascade_manifest_{}", hex::encode(n)));
    let mut t = tree::Tree { files: vec![], symlinks: symlinks.iter().map(|s| s.to_string()).collect() };
    for (path, body) in files {
        fs::create_dir_all(root.join(path).parent().unwrap()).unwrap();
        fs::write(root.join(path), body).unwrap();
        t.files.push(FileRec { path: path.to_string(), oid: body.len().to_string(), exec: false });
    }
    (root, t)
}

const MD: &str = "---\nname: Review Code\ndescription: xem lại\n---\n";

#[test]
fn manifest_reads_skills_and_both_mcp_shapes_and_lists_ignored_parts() {
    let (root, t) = repo(&[("SKILL.md", MD), ("skills/fix/SKILL.md", "x"), ("hooks/a.sh", "x"), (".lsp.json", "{}"),
        (".mcp.json", r#"{"mcpServers":{"a":{"command":"node","args":["s.js"],"env":{"K":"secret-value"}}}}"#),
        ("mcp.json", r#"{"b":{"url":"https://x.test/mcp","headers":{"Authorization":"${TOKEN}"}}}"#),
        ("plugin.json", r#"{"name":"Kit","mcpServers":"../../etc/passwd"}"#)], &["skills/linked/SKILL.md", "docs/l"]);
    let m = manifest::parse(&root, &t, "o-kit", "kit").unwrap();
    let skills: Vec<_> = m.skills.iter().map(|s| (s.name.as_str(), s.slug.as_str(), s.dir.as_str())).collect();
    assert_eq!(skills, vec![("o-kit", "review-code", ""), ("fix", "fix", "skills/fix")]);
    assert_eq!(m.mcp.iter().map(|s| (s.name.as_str(), s.kind.as_str())).collect::<Vec<_>>(), vec![("a", "stdio"), ("b", "http")]);
    assert!(!serde_json::to_string(&m).unwrap().contains("secret-value"));
    for part in ["hooks/", ".lsp.json", "skills/linked/SKILL.md (symlink", "2 symlink", "đường dẫn không hợp lệ"] {
        assert!(m.ignored.iter().any(|i| i.contains(part)), "{part}: {:?}", m.ignored);
    }
    assert_eq!((m.name.as_str(), m.partial, m.symlinks_skipped), ("Kit", true, 2));
    let _ = fs::remove_dir_all(root);
}

#[test]
fn manifest_rejects_marketplace_and_empty_repos() {
    let (root, t) = repo(&[("plugins/a/plugin.json", "{}"), ("plugins/a/skills/x/SKILL.md", MD)], &[]);
    assert!(manifest::parse(&root, &t, "o-m", "m").unwrap_err().to_string().contains("marketplace"));
    let _ = fs::remove_dir_all(root);
    let (root, t) = repo(&[("README.md", "x")], &["SKILL.md"]);
    assert!(manifest::parse(&root, &t, "o-e", "e").is_err());
    let _ = fs::remove_dir_all(root);
}
