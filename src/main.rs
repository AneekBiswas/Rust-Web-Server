use std::io::Write;
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;

const MAX_CONNECTIONS: usize = 4;

fn handle_connection(mut stream: TcpStream, connection_count: Arc<AtomicUsize>) {
    println!("Handling connection from {}", stream.peer_addr().unwrap());
    // We load the count here; it will show the current active threads
    let count = connection_count.load(Ordering::SeqCst);
    let body = format!("Active connections: {}\n", count);
    let response = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\n\r\n{}",
        body.len(),
        body
    );
    let _ = stream.write_all(response.as_bytes());
    let _ = stream.flush();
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
                let _ = permit_rx.recv(); 

                let connection_count = Arc::clone(&connection_count);
                let tx_clone = permit_tx.clone();

                thread::spawn(move || {
                    // 2. Increment count
                    connection_count.fetch_add(1, Ordering::SeqCst);
                    
                    handle_connection(stream, Arc::clone(&connection_count));
                    
                    // 3. Decrement and return permit
                    connection_count.fetch_sub(1, Ordering::SeqCst);
                    let _ = tx_clone.send(()); 
                });
            }
            Err(e) => eprintln!("Connection error: {}", e),
        }
    }
}