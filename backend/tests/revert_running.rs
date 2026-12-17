use cascade_server::runner::stream::RunHub;
use std::sync::Arc;
use std::time::Duration;

#[tokio::test]
async fn stop_and_wait_returns_after_the_run_has_saved() {
    let hub = Arc::new(RunHub::default());
    let ch = hub.create("r1", "t1");
    let mut cancel = ch.cancel_rx();
    let worker = Arc::clone(&ch);
    tokio::spawn(async move {
        cancel.changed().await.unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;
        worker.mark_finished();
    });
    assert!(hub.stop_and_wait("t1", "r1", Duration::from_secs(3)).await);
    assert!(ch.is_finished());
}

#[tokio::test]
async fn stop_and_wait_gives_up_when_the_run_never_ends() {
    let hub = RunHub::default();
    let _ch = hub.create("r2", "t2");
    assert!(!hub.stop_and_wait("t2", "r2", Duration::from_millis(100)).await);
}

#[tokio::test]
async fn unknown_or_finished_run_needs_no_wait() {
    let hub = RunHub::default();
    assert!(hub.stop_and_wait("t3", "none", Duration::from_millis(50)).await);
    hub.create("r3", "t3").mark_finished();
    assert!(hub.stop_and_wait("t3", "r3", Duration::from_millis(50)).await);
}
