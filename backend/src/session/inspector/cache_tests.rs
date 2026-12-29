use super::*;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

fn key(thread: &str, turn: i64) -> Key {
    Key {
        thread_id: thread.into(), cli: "claude".into(), native_id: "n".into(), turn_count: turn,
        ctx_tokens: Some(1), model: "opus".into(), config_hash: "h".into(),
    }
}

async fn slow(runs: &AtomicUsize, live: &AtomicUsize, peak: &AtomicUsize) -> Option<Result<Measured, String>> {
    runs.fetch_add(1, SeqCst);
    peak.fetch_max(live.fetch_add(1, SeqCst) + 1, SeqCst);
    tokio::time::sleep(Duration::from_millis(60)).await;
    live.fetch_sub(1, SeqCst);
    Some(Ok(Measured::default()))
}

#[tokio::test]
async fn same_key_runs_once_and_the_machine_runs_two() {
    let (cache, runs, live, peak) = (MeasureCache::default(), AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0));
    let k = key("t", 1);
    let go = |force| cache.run(&k, force, || slow(&runs, &live, &peak));
    let (a, b, c, seen) = tokio::join!(go(false), go(false), go(true), async {
        tokio::time::sleep(Duration::from_millis(20)).await;
        cache.peek(&k)
    });
    assert!(a.is_some() && b.is_some() && c.is_some());
    assert_eq!(runs.load(SeqCst), 1, "bấm đo lại lúc đang đo thì dùng chung kết quả");
    assert!(seen.0.is_none() && seen.1, "đang đo");
    go(false).await;
    assert_eq!(runs.load(SeqCst), 1);
    go(true).await;
    assert_eq!(runs.load(SeqCst), 2);
    let keys: Vec<Key> = (0..4).map(|n| key("khác", n)).collect();
    futures_util::future::join_all(keys.iter().map(|k| cache.run(k, false, || slow(&runs, &live, &peak)))).await;
    assert_eq!((runs.load(SeqCst), peak.load(SeqCst)), (6, 2));
}

#[tokio::test]
async fn errors_expire_sooner_and_none_is_not_kept() {
    let (cache, k) = (MeasureCache::default(), key("t", 1));
    assert!(cache.run(&k, false, || async { None }).await.is_none());
    assert!(cache.peek(&k).0.is_none());
    cache.run(&k, false, || async { Some(Err("hỏng".into())) }).await;
    let mut e = cache.peek(&k).0.expect("lỗi vẫn nhớ trong 30 giây");
    let Some(past) = Instant::now().checked_sub(Duration::from_secs(31)) else { return };
    e.done = past;
    assert!(!e.fresh());
    e.out = Ok(Arc::default());
    assert!(e.fresh());
}

#[tokio::test]
async fn capped_and_forgotten() {
    let cache = MeasureCache::default();
    for n in 0..80 { cache.run(&key("t", n), false, || async { Some(Ok(Measured::default())) }).await; }
    assert_eq!(cache.len(), MAX);
    assert!(cache.peek(&key("t", 0)).0.is_none() && cache.peek(&key("t", 79)).0.is_some());
    cache.run(&key("u", 1), false, || async { Some(Ok(Measured::default())) }).await;
    cache.forget("t", "claude");
    assert_eq!(cache.len(), 1);
}
