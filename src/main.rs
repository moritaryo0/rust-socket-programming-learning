use std::io::{BufReader, BufRead, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc,Mutex};

type Clients = Arc<Mutex<Vec<TcpStream>>>;

fn handle_client(stream: TcpStream, addr: std::net::SocketAddr, clients: Clients) {
    let reader = BufReader::new(stream);

    for line in reader.lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };

        let msg = format!("{}: {}\n", addr, line);
        println!("メッセージを受信: {}", msg);
        broadcast(&clients, &msg, addr);
    }

    println!("{addr} が切断しました");
    // 切断したクライアントをリストから除去
    clients.lock().unwrap().retain(|c| {
        c.peer_addr().map(|a| a != addr).unwrap_or(false)
    });
}

fn broadcast(clients: &Clients, msg: &str, sender_addr: std::net::SocketAddr) {
    let mut clients = clients.lock().unwrap();
    clients.retain_mut(|client| {
        // 送信者には送らない
        if client.peer_addr().map(|a| a == sender_addr).unwrap_or(false) {
            return true;
        }
        client.write_all(msg.as_bytes()).is_ok()
    });
}


fn main () -> std::io::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:7001")?;  
    let count = Arc::new(AtomicUsize::new(0));
    let clients: Clients = Arc::new(Mutex::new(Vec::new()));

    for stream in listener.incoming() {
        let stream = stream?;
        let addr = stream.peer_addr()?;

        let count = Arc::clone(&count);
        count.fetch_add(1, Ordering::SeqCst);
        println!("{}が接続しました。現在の接続数は: {}", addr, count.load(Ordering::SeqCst));
        let stream_clone = stream.try_clone()?;
        clients.lock().unwrap().push(stream_clone);

        let clients = Arc::clone(&clients);
        thread::spawn(move || {
            handle_client(stream, addr, clients);
        });
    }

    Ok(())
}