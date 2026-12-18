//! Client WebSocket tối giản cho test (bắt tay HTTP/1.1, khung có mặt nạ), khỏi thêm crate.
#![allow(dead_code)]

use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

pub async fn connect(addr: &str, path: &str, cookie: &str) -> (String, TcpStream) {
    let mut s = TcpStream::connect(addr).await.unwrap();
    let req = format!(
        "GET {path} HTTP/1.1\r\nHost: {addr}\r\nOrigin: http://{addr}\r\nCookie: {cookie}\r\n\
         Connection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Version: 13\r\n\
         Sec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n"
    );
    s.write_all(req.as_bytes()).await.unwrap();
    let mut head = Vec::new();
    let mut b = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        if s.read(&mut b).await.unwrap() == 0 { break; }
        head.push(b[0]);
    }
    (String::from_utf8_lossy(&head).into_owned(), s)
}

pub async fn send(s: &mut TcpStream, opcode: u8, data: &[u8]) {
    let mut frame = vec![0x80 | opcode];
    if data.len() < 126 {
        frame.push(0x80 | data.len() as u8);
    } else {
        frame.push(0x80 | 126);
        frame.extend_from_slice(&(data.len() as u16).to_be_bytes());
    }
    let mask = [7u8, 1, 9, 3];
    frame.extend_from_slice(&mask);
    frame.extend(data.iter().enumerate().map(|(i, b)| b ^ mask[i % 4]));
    s.write_all(&frame).await.unwrap();
}

/// Đọc một khung từ máy chủ (không có mặt nạ): (opcode, dữ liệu).
pub async fn read(s: &mut TcpStream) -> Option<(u8, Vec<u8>)> {
    let mut h = [0u8; 2];
    s.read_exact(&mut h).await.ok()?;
    let mut len = (h[1] & 0x7f) as u64;
    if len == 126 {
        let mut l = [0u8; 2];
        s.read_exact(&mut l).await.ok()?;
        len = u16::from_be_bytes(l) as u64;
    } else if len == 127 {
        let mut l = [0u8; 8];
        s.read_exact(&mut l).await.ok()?;
        len = u64::from_be_bytes(l);
    }
    let mut data = vec![0u8; len as usize];
    s.read_exact(&mut data).await.ok()?;
    Some((h[0] & 0x0f, data))
}

/// Gom các khung cho tới khi thấy `needle` (trong vòng 10 giây); trả về tất cả đã đọc.
pub async fn read_until(s: &mut TcpStream, needle: &str) -> String {
    let mut seen = String::new();
    let fut = async {
        while !seen.contains(needle) {
            match read(s).await {
                Some((_, data)) => seen.push_str(&String::from_utf8_lossy(&data)),
                None => break,
            }
        }
    };
    let _ = tokio::time::timeout(Duration::from_secs(10), fut).await;
    seen
}
