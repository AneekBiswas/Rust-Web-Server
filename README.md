# rustWebServer

A minimal HTTP server written in Rust using only the standard library.

This project demonstrates:
- Raw TCP server setup with `TcpListener`
- Manual HTTP request parsing from `TcpStream`
- Route-based HTTP responses over `TcpStream`
- Per-connection worker threads
- Concurrency limiting (max simultaneous requests)
- Shared state with `Arc<AtomicUsize>`
- A Presentation Explaining the project can be found [here](https://canva.link/20jh7lgp0qu7wor)

## What This Server Does

- Binds to `127.0.0.1:8000`
- Accepts incoming TCP connections
- Handles each accepted connection in a separate thread
- Limits concurrent handlers to `MAX_CONNECTIONS` (currently `4`)
- Reads the incoming HTTP request line
- Serves embedded static files for:
  - `/`
  - `/style.css`
  - `/script.js`
- Returns:
  - `200 OK` for supported `GET` routes
  - `404 Not Found` for unknown paths
  - `405 Method Not Allowed` for non-`GET` requests

## Project Structure

```text
.
├── Cargo.toml
├── static
│   ├── index.html
│   ├── script.js
│   └── style.css
└── src
    └── main.rs
```

## Prerequisites

- Rust (edition 2021 compatible toolchain)
- Cargo

Install from: <https://www.rust-lang.org/tools/install>

## Run

```bash
cargo run
```

Expected startup output:

```text
Server running on http://127.0.0.1:8000
Max concurrent connections allowed: 4
```

## Test the Server

In another terminal:

```bash
curl http://127.0.0.1:8000/
```

Example routes:

```text
GET /           -> HTML page
GET /style.css  -> CSS file
GET /script.js  -> JavaScript file
GET /missing    -> 404 Not Found
```

Example non-GET behavior:

```bash
curl -X POST http://127.0.0.1:8000/
```

```text
Method Not Allowed
```

If multiple requests are made at the same time, active handler count can increase up to the configured limit.

## Core Concepts Explained

## 1. `TcpListener` and `incoming()`

`TcpListener::bind("127.0.0.1:8000")` opens a listening socket.

`listener.incoming()` yields a stream of connection attempts (`Result<TcpStream, Error>`).  
For each successful `TcpStream`, the server proceeds to concurrency control, then spawns a worker thread.

## 2. Reading and routing the HTTP request

The server reads raw bytes from the socket:

```rust
let bytes_read = stream.read(&mut buffer)?;
```

It then extracts the first request line and splits it into:
- HTTP method
- Request path

Current routing behavior:
- `GET /` returns the embedded HTML document
- `GET /style.css` returns CSS
- `GET /script.js` returns JavaScript
- Any other `GET` path returns `404`
- Any non-`GET` method returns `405`

## 3. Building an HTTP response manually

The server writes raw HTTP text:

```http
HTTP/1.1 200 OK
Content-Type: text/html; charset=utf-8
Content-Length: ...
Connection: close

...
```

Important details:
- `\r\n` separates headers/lines in HTTP/1.1
- A blank line separates headers from the body
- `Content-Length` should match body byte length
- `Content-Type` is selected per route
- `Connection: close` tells the client the socket will not be kept alive

This is low-level HTTP handling without frameworks like `axum`, `actix-web`, or `warp`.

## 4. Thread-per-connection model

Each accepted connection is handled with:

```rust
thread::spawn(move || { ... })
```

Pros:
- Simple to understand
- Good for learning core Rust + networking

Tradeoffs:
- Thread creation/scheduling overhead
- Doesn’t scale as well as async/event-driven designs for very high load

## 5. Concurrency limiting with a channel-as-semaphore

This line defines max concurrent handlers:

```rust
const MAX_CONNECTIONS: usize = 4;
```

Pattern used:
1. Create channel: `mpsc::channel::<()>()`
2. Seed channel with 4 empty messages (`()`), each representing a permit
3. Before spawning a worker, main thread calls `permit_rx.recv()`:
   - If permits exist: continue immediately
   - If none exist: block until a worker returns one
4. Worker sends permit back using `tx_clone.send(())` after finishing

This behaves like a counting semaphore implemented with standard library primitives.

## 6. Shared mutable state safely: `Arc<AtomicUsize>`

`connection_count` tracks active handlers:

- `Arc` (Atomic Reference Counted pointer):
  - Enables shared ownership across threads
- `AtomicUsize`:
  - Enables lock-free, thread-safe increments/decrements

Operations used:
- `fetch_add(1, Ordering::SeqCst)` when a worker starts
- `fetch_sub(1, Ordering::SeqCst)` when it finishes
- `load(Ordering::SeqCst)` to log active connections and annotate the HTML response

`Ordering::SeqCst` is the strictest memory ordering, easiest to reason about for correctness.

## 7. Ownership and cloning in this program

- `TcpStream` is moved into worker thread closure (`move ||`)
- `Arc::clone(&connection_count)` gives each thread shared access to the same counter
- `permit_tx.clone()` gives each worker its own sender handle to return permits

This follows Rust ownership rules without unsafe code.

## 8. Error handling style currently used

Current code:
- Uses `expect(...)` for listener bind failure (fail fast at startup)
- Handles request read/write/flush failures with `eprintln!`
- Logs accept errors with `eprintln!`
- Avoids panicking for missing request-line parts by using `unwrap_or("")`

This is acceptable for a learning/demo server, but production code should propagate or handle these errors more explicitly.

## Behavior Notes

- The server only listens on loopback (`127.0.0.1`), so it is local-only.
- Static assets are compiled into the binary with `include_str!`, so no runtime file reads are needed.
- The root HTML response includes an HTML comment with the active connection count at render time.
- Connection count represents active handler threads, not total historical requests.

## Possible Improvements

1. Parse additional HTTP headers instead of only the request line.
2. Add graceful shutdown support.
3. Serve binary assets and larger files without `include_str!`.
4. Add structured logging.
5. Add integration tests (e.g., spawn server and assert response).
6. Add keep-alive handling and request timeouts.
7. Explore async version with `tokio` for higher concurrency.

## Educational Summary

This project is a strong foundation for learning systems-level web programming in Rust because it combines:
- Networking fundamentals (`TcpListener`, `TcpStream`)
- Concurrency (`thread::spawn`)
- Synchronization and shared state (`Arc`, atomics)
- Resource limiting (channel-based semaphore)
- Protocol basics (manual HTTP response formatting)

If you understand this code end-to-end, you already have the core building blocks behind many server frameworks.
