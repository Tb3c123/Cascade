use super::*;
use crate::api::integrations::stitch::order::arrange;
use std::path::PathBuf;

fn hex(n: usize) -> String { format!("{n:032x}") }

fn setup(tag: &str, stored: Vec<String>) -> AppConfig {
    let data_dir = std::env::temp_dir().join(format!("cascade-stitch-{tag}-{}", std::process::id()));
    let config = AppConfig { data_dir, workspace_root: PathBuf::new(), ..AppConfig::from_env().expect("cấu hình") };
    put(&config, "111", stored);
    config
}

fn put(config: &AppConfig, project: &str, screen_ids: Vec<String>) {
    let link = StitchLink { stitch_project_id: project.into(), screen_ids, ..Default::default() };
    save_link(config, "ws", &link).unwrap();
}

fn shot(id: &str) -> Value { json!({ "name": format!("projects/111/screens/{id}"), "screenshot": {} }) }

fn stored(config: &AppConfig) -> StitchLink { load_stitch_link(config, Some("ws")).unwrap() }

#[test]
fn filters_ids_of_other_projects() {
    let (a, b, c) = (hex(0xa), hex(0xb), hex(0xc));
    let texts = [format!("projects/222/screens/{a} screens/{a} projects/111/screens/{b}"), format!("screens/{c}, screens/abc, screens/{c}")];
    assert_eq!(project_screen_ids(&texts, "111"), vec![b, c]);
}

#[test]
fn keeps_only_unlisted_ids() {
    let listed = [json!({ "name": "projects/1/screens/aa" })];
    assert_eq!(missing(vec!["aa".into(), "bb".into()], &listed), vec!["bb"]);
}

#[tokio::test]
async fn newest_id_survives_the_cap() {
    let config = setup("cap", (0..16).map(hex).collect());
    let shown = resolve(&config, "ws", "111", vec![hex(99)], &[], |id| async move { Ok(shot(&id)) }).await;
    assert_eq!(shown.len(), MAX_SCREENS);
    assert_eq!(shown[0], shot(&hex(99)));
    assert_eq!(stored(&config).screen_ids[0], hex(99));
}

#[tokio::test]
async fn switching_project_midway_keeps_new_link_clean() {
    let config = setup("switch", vec![hex(1)]);
    resolve(&config, "ws", "111", vec![hex(2)], &[], |id| {
        put(&config, "222", vec![]);
        async move { Ok(shot(&id)) }
    }).await;
    let link = stored(&config);
    assert_eq!((link.stitch_project_id.as_str(), link.screen_ids.len()), ("222", 0));
}

#[tokio::test]
async fn failed_get_screen_keeps_stored_ids() {
    let config = setup("fail", vec![hex(1), hex(2)]);
    let shown = resolve(&config, "ws", "111", vec![], &[], |_| async { Err(AppError::Internal("mạng".into())) }).await;
    assert!(shown.is_empty());
    assert_eq!(stored(&config).screen_ids, vec![hex(1), hex(2)]);
}

#[test]
fn first_seen_goes_on_top_and_stays() {
    let config = setup("order", vec![]);
    let (a, b, c) = (hex(1), hex(2), hex(3));
    arrange(&config, Some("ws"), "111", vec![], vec![shot(&a), shot(&b)]);
    let out = arrange(&config, Some("ws"), "111", vec![shot(&b)], vec![shot(&a), shot(&c)]);
    assert_eq!(out[..2], [shot(&c), shot(&a)]);
    assert_eq!(stored(&config).screen_order, vec![c, a, b]);
}
