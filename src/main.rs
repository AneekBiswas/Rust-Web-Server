use std::io::Write;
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
        Ok(addr) => println!("Handling connection from {}", addr),
        Err(e) => eprintln!("Failed to read peer address: {}", e),
    }

    // We load the count here; it will show the current active threads
    let count = connection_count.load(Ordering::SeqCst);
    let body = format!("Active connections: {}\n", count);
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n{}",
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
                    drop(_guard); // Explicitly drop to return permit immediately after handling
                });
            }
            Err(e) => eprintln!("Connection error: {}", e),
        }
    }
}
