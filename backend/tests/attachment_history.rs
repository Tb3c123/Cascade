//! Lịch sử chat trả kèm tệp đã gắn vào từng tin nhắn, không lẫn thread khác hay tệp chưa gửi.

mod common;

use cascade_server::api::attachment_routes::by_message;
use common::new_test_app;

#[tokio::test]
async fn attachments_are_grouped_by_message_seq() {
    let app = new_test_app();
    let map = app.db.run(|c| {
        c.execute_batch("INSERT INTO threads (id,title,created_at,updated_at) VALUES ('t','T',0,0), ('o','O',0,0);
            INSERT INTO messages (id,thread_id,seq,run_id,role,content,status,created_at) VALUES
              ('m1','t',3,'r','user','xem ảnh','complete',0), ('m2','o',3,'r','user','khác','complete',0);
            INSERT INTO attachments VALUES ('a1','t',3,'k1','a.png','image/png',1,1), ('a2','t',3,'k2','b.txt','text/plain',1,2),
              ('a3','t',NULL,'k3','chua-gui.png','image/png',1,3), ('a4','o',3,'k4','x.png','image/png',1,4);").unwrap();
        by_message(c, "t")
    }).await.unwrap();
    assert_eq!(map.len(), 1);
    let list = map["3"].as_array().unwrap();
    assert_eq!(list.iter().map(|a| a["id"].as_str().unwrap()).collect::<Vec<_>>(), ["a1", "a2"]);
    assert_eq!(list[0]["media_type"], "image/png");
    assert!(list[0].get("storage_key").is_none(), "không lộ tên tệp trên đĩa");
}
