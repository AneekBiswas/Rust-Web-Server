use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;

const MAX_CONNECTIONS: usize = 4;

struct ConnectionGuard {
    connection_count: Arc<AtomicUsize>,
    permit_tx: mpsc::Sender<()>,
}

impl ConnectionGuard {
    fn new(connection_count: Arc<AtomicUsize>, permit_tx: mpsc::Sender<()>) -> Self {
        connection_count.fetch_add(1, Ordering::SeqCst);
        Self {
            connection_count,
            permit_tx,
        }
    }
}

impl Drop for ConnectionGuard {
    fn drop(&mut self) {
        self.connection_count.fetch_sub(1, Ordering::SeqCst);
        if self.permit_tx.send(()).is_err() {
            eprintln!("Failed to return permit: receiver dropped");
        }
    }
}

fn handle_connection(mut stream: TcpStream, connection_count: Arc<AtomicUsize>) {
    match stream.peer_addr() {
        Ok(addr) => {
            let count = connection_count.load(Ordering::SeqCst);
            println!("Handling connection from {} (active: {})", addr, count);
        }
        Err(e) => eprintln!("Failed to read peer address: {}", e),
    }

    let mut buffer = [0_u8; 1024];
    let bytes_read = match stream.read(&mut buffer) {
        Ok(n) if n > 0 => n,
        Ok(_) => return,
        Err(e) => {
            eprintln!("Failed to read request: {}", e);
            return;
        }
    };

    let request = String::from_utf8_lossy(&buffer[..bytes_read]);
    let request_line = request.lines().next().unwrap_or("");
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("");

    let count = connection_count.load(Ordering::SeqCst);
    let (status_line, content_type, body) = if method != "GET" {
        (
            "HTTP/1.1 405 Method Not Allowed",
            "text/plain; charset=utf-8",
            String::from("Method Not Allowed\n"),
        )
    } else {
        match path {
            "/" => {
                let body = format!(
                    "{}\n<!-- Active connections at render time: {} -->\n",
                    include_str!("../static/index.html"),
                    count
                );
                ("HTTP/1.1 200 OK", "text/html; charset=utf-8", body)
            }
            "/style.css" => (
                "HTTP/1.1 200 OK",
                "text/css; charset=utf-8",
                include_str!("../static/style.css").to_string(),
            ),
            "/script.js" => (
                "HTTP/1.1 200 OK",
                "application/javascript; charset=utf-8",
                include_str!("../static/script.js").to_string(),
            ),
            _ => (
                "HTTP/1.1 404 Not Found",
                "text/plain; charset=utf-8",
                String::from("Not Found\n"),
            ),
        }
    };

    let response = format!(
        "{status_line}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    if let Err(e) = stream.write_all(response.as_bytes()) {
        eprintln!("Failed to write response: {}", e);
        return;
    }
    if let Err(e) = stream.flush() {
        eprintln!("Failed to flush stream: {}", e);
    }
}

fn main() {
    // Create a channel to act as a semaphore
    let (permit_tx, permit_rx) = mpsc::channel::<()>();

    // Seed the channel with permits
    for _ in 0..MAX_CONNECTIONS {
        let _ = permit_tx.send(());
    }

    let listener = TcpListener::bind("127.0.0.1:8080").expect("Failed to bind to port 8080");
    let connection_count = Arc::new(AtomicUsize::new(0));

    println!("Server running on http://127.0.0.1:8080");
    println!("Max concurrent connections allowed: {}", MAX_CONNECTIONS);

    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                // 1. Wait for a permit. If all 4 are taken, the main loop pauses here.
                // This is the correct place to block to enforce the limit.
                if let Err(e) = permit_rx.recv() {
                    eprintln!("Permit channel closed, stopping server loop: {}", e);
                    break;
                }

                let connection_count = Arc::clone(&connection_count);
                let tx_clone = permit_tx.clone();

                thread::spawn(move || {
                    // Ensure count decrement + permit return always happen,
                    // even if connection handling returns early or panics.
                    let _guard = ConnectionGuard::new(Arc::clone(&connection_count), tx_clone);
                    handle_connection(stream, Arc::clone(&connection_count));
                });
            }
            Err(e) => eprintln!("Connection error: {}", e),
        }
    }
}
