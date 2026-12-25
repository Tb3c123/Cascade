use super::*;

const NOW: i64 = 1_798_156_800; // 07:00 25/12/2026 giờ Việt Nam

fn conn_with(cron: Option<&str>, max_runs: Option<i64>) -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch("PRAGMA foreign_keys = ON").unwrap();
    crate::db::schema::init_schema(&conn).unwrap();
    let mut s = ScheduleRow::blank("s".into(), NOW);
    (s.title, s.prompt, s.cron_expr, s.max_runs) = ("T".into(), "P".into(), cron.map(str::to_string), max_runs);
    s.next_run_at = Some(NOW);
    insert(&conn, &s).unwrap();
    conn
}

fn run(conn: &Connection, status: &str) -> ScheduleRow {
    let run = mark_run_start(conn, "s", NOW).unwrap();
    mark_run_finish(conn, "s", &run, status, None, NOW + 5).unwrap();
    require(conn, "s").unwrap()
}

#[test]
fn success_clears_streak_and_max_runs_stops() {
    let conn = conn_with(Some("0 8 * * *"), Some(3));
    assert_eq!(list_due(&conn, NOW).unwrap().len(), 1);
    let s = run(&conn, "failed");
    assert_eq!((s.fail_streak, s.next_run_at), (1, Some(NOW + 3600)), "đã dời sang 08:00");
    assert!(list_due(&conn, NOW).unwrap().is_empty());
    assert_eq!(run(&conn, "success").fail_streak, 0);
    let s = run(&conn, "success");
    assert_eq!((s.enabled, s.run_count, s.next_run_at), (false, 3, None));
}

#[test]
fn busy_chat_retries_once_schedule_without_counting() {
    let conn = conn_with(None, None);
    let s = run(&conn, "skipped");
    assert_eq!((s.enabled, s.run_count, s.fail_streak, s.next_run_at), (true, 0, 0, Some(NOW + 65)));
}

#[test]
fn run_now_before_time_keeps_the_appointment() {
    let conn = conn_with(None, None);
    conn.execute("UPDATE schedules SET next_run_at = ?1", [NOW + 900]).unwrap();
    let s = run(&conn, "success");
    assert_eq!((s.enabled, s.next_run_at), (true, Some(NOW + 900)));
}

#[test]
fn restart_closes_old_runs_only_and_history_is_capped() {
    let conn = conn_with(Some("* * * * *"), None);
    mark_run_start(&conn, "s", NOW).unwrap();
    mark_run_start(&conn, "s", NOW + 100).unwrap();
    assert_eq!(recover_interrupted(&conn, NOW + 100, NOW + 101).unwrap(), 1);
    let s = require(&conn, "s").unwrap();
    assert_eq!((s.fail_streak, s.last_status.as_deref()), (0, Some("cancelled")));
    for _ in 0..KEEP_RUNS + 5 { run(&conn, "success"); }
    assert!(list_runs(&conn, "s", 100).unwrap().len() <= KEEP_RUNS + 1);
    delete(&conn, "s").unwrap();
    assert!(list_runs(&conn, "s", 100).unwrap().is_empty(), "xóa lịch thì xóa luôn lịch sử");
}
