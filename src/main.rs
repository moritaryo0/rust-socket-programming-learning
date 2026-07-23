use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

fn handle_client(mut stream: TcpStream) -> std::io::Result<()> {
    let mut buf = [0u8; 1024];
    loop {
        let n = stream.read(&mut buf)?;
        if n == 0 { return Ok(()) ; }
        let msg = String::from_utf8_lossy(&buf[..n]);
        println!("受信しました: {}", msg);

        stream.write_all(&buf[..n])?;
    }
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