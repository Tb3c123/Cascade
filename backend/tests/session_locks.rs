//! Khóa theo chat: gửi tin, nén và dọn phiên không chen vào nhau.

use cascade_server::session::locks::RolloverLocks;

#[test]
fn second_holder_is_refused_until_the_first_is_done() {
    let locks = RolloverLocks::default();
    let first = locks.acquire("t1").expect("lần đầu");
    assert!(locks.acquire("t1").is_err(), "bấm dồn phải bị từ chối");
    assert!(locks.acquire("t2").is_ok(), "thread khác không bị ảnh hưởng");
    drop(first);
    assert!(locks.acquire("t1").is_ok(), "xong thì mở khóa");
}
