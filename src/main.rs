use std::io::{Read, Write};
use std::net::{TcpListener};

fn main () -> std::io::Result<()> {
    let listener = TcpListener::bind("127.0.0.1:7001")?;

    for stream in listener.incoming() {
        let mut stream = stream?;
        let mut buf = [0u8; 1024];

        loop {
            let n = stream.read(&mut buf)?;
            if n == 0 {
                break;
            }
            stream.write_all(&buf[..n])?;
        }
    }

    Ok(())
}