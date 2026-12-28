//! Nút Kiểm tra với server stdio: không thừa hưởng env của máy chủ, dừng cả tiến trình cháu.

use cascade_server::mcp::{probe, Active, Key};
use std::fs;
use std::time::Duration;

/// Trả tên tool theo env nhìn thấy, và để lại một tiến trình cháu chạy nền.
const SERVER: &str = r#"
sleep 30 >/dev/null 2>&1 &
echo $! > "$PIDFILE"
while read -r line; do
  case "$line" in
    *'"id":1'*) echo '{"jsonrpc":"2.0","id":1,"result":{}}' ;;
    *'"id":2'*) echo "{\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{\"tools\":[{\"name\":\"host=${HOST_ONLY_TOKEN:-none}\"},{\"name\":\"own=$OWN\"},{\"name\":\"key=${MY_KEY:+set}\"}]}}" ;;
  esac
done
"#;

#[tokio::test]
async fn stdio_probe_is_isolated() {
    std::env::set_var("HOST_ONLY_TOKEN", "leak");
    let pidfile = format!("/tmp/cascade_probe_{}.pid", std::process::id());
    let active = Active {
        id: "t".into(), name: "T".into(), command: "sh".into(), url: String::new(),
        args: vec!["-c".into(), SERVER.into()],
        static_env: vec![], headers: vec![],
        env: vec![("OWN".into(), "yes".into()), ("PIDFILE".into(), pidfile.clone())],
        key: Some(Key::Env("MY_KEY".into())), secret: Some("secret-value".into()),
    };
    assert_eq!(probe::run(&active).await.unwrap(), ["host=none", "own=yes", "key=set"]);
    let pid = fs::read_to_string(&pidfile).unwrap().trim().to_string();
    let _ = fs::remove_file(&pidfile);
    // Đã chết: không còn /proc hoặc chỉ còn xác chờ init thu.
    let alive = || fs::read_to_string(format!("/proc/{pid}/stat")).is_ok_and(|s| !s.contains(") Z "));
    for _ in 0..50 {
        if !alive() { return; }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("tiến trình cháu {pid} còn sống");
}
