use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::fs;

fn handle_client(mut stream: TcpStream) -> std::io::Result<()> {
    let mut buf = [0u8; 1024];    
    let n = stream.read(&mut buf)?;
    let request = String::from_utf8_lossy(&buf[..n]);
    println!("受信しました: {}", request);
    
    let request_line = request.lines().next().unwrap_or("");
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("");
    
    let (status, content_type, body) = if method != "GET" {
        ("405 Method Not Allowed", "text/plain", "Method Not Allowed".to_string())
    } else {
        match path {
            "/" => ("200 OK", "text/html", fs::read_to_string("./html/index.html").unwrap()),
            "/about" => ("200 OK", "text/html", fs::read_to_string("./html/about.html").unwrap()),
            _ => ("404 NOT FOUND", "text/plain", "Not Found".to_string()),
        }
    };

    let responce = format!(
        "HTTP/1.1 {} \r\nContent-Type: {} \r\nContent-Length: {}\r\n\r\n{}",
        status,
        content_type,
        body.len(),
        body
    );

    stream.write_all(responce.as_bytes())?;
    Ok(())
}

fn main () -> std::io::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:7001")?;  
    let count = Arc::new(AtomicUsize::new(0));

    for stream in listener.incoming() {
        let stream = stream?;
        let count = Arc::clone(&count);
        count.fetch_add(1, Ordering::SeqCst);
        println!("接続しました。現在の接続数は: {}", count.load(Ordering::SeqCst));
        thread::spawn(move || {
            if let Err(e) = handle_client(stream) {
                eprint!("接続エラー: {}", e);
            }
            count.fetch_sub(1, Ordering::SeqCst);
            println!("切断しました。接続数は:{}", count.load(Ordering::SeqCst));
        });
    }

    Ok(())
}