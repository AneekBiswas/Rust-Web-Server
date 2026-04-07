# rustWebServer

A minimal HTTP server written in Rust using only the standard library.

This project demonstrates:
- Raw TCP server setup with `TcpListener`
- A basic HTTP response over `TcpStream`
- Per-connection worker threads
- Concurrency limiting (max simultaneous requests)
- Shared state with `Arc<AtomicUsize>`

## What This Server Does

- Binds to `127.0.0.1:8080`
- Accepts incoming TCP connections
- Handles each accepted connection in a separate thread
- Limits concurrent handlers to `MAX_CONNECTIONS` (currently `4`)
- Returns a plain-text HTTP response:
  - `Active connections: <count>`

## Project Structure

```text
.
├── Cargo.toml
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
Server running on http://127.0.0.1:8080
Max concurrent connections allowed: 4
```

## Test the Server

In another terminal:

```bash
curl http://127.0.0.1:8080
```

Example response:

```text
Active connections: 1
```

If multiple requests are made at the same time, the count can increase up to the configured limit.

## Core Concepts Explained

## 1. `TcpListener` and `incoming()`

`TcpListener::bind("127.0.0.1:8080")` opens a listening socket.

`listener.incoming()` yields a stream of connection attempts (`Result<TcpStream, Error>`).  
For each successful `TcpStream`, the server proceeds to concurrency control, then spawns a worker thread.

## 2. Building an HTTP response manually

The server writes raw HTTP text:

```http
HTTP/1.1 200 OK
Content-Type: text/plain
Content-Length: ...

Active connections: ...
```

Important details:
- `\r\n` separates headers/lines in HTTP/1.1
- A blank line separates headers from the body
- `Content-Length` should match body byte length

This is low-level HTTP handling without frameworks like `axum`, `actix-web`, or `warp`.

## 3. Thread-per-connection model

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

## 4. Concurrency limiting with a channel-as-semaphore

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

## 5. Shared mutable state safely: `Arc<AtomicUsize>`

`connection_count` tracks active handlers:

- `Arc` (Atomic Reference Counted pointer):
  - Enables shared ownership across threads
- `AtomicUsize`:
  - Enables lock-free, thread-safe increments/decrements

Operations used:
- `fetch_add(1, Ordering::SeqCst)` when a worker starts
- `fetch_sub(1, Ordering::SeqCst)` when it finishes
- `load(Ordering::SeqCst)` to read current count for response body

`Ordering::SeqCst` is the strictest memory ordering, easiest to reason about for correctness.

## 6. Ownership and cloning in this program

- `TcpStream` is moved into worker thread closure (`move ||`)
- `Arc::clone(&connection_count)` gives each thread shared access to the same counter
- `permit_tx.clone()` gives each worker its own sender handle to return permits

This follows Rust ownership rules without unsafe code.

## 7. Error handling style currently used

Current code:
- Uses `expect(...)` for listener bind failure (fail fast at startup)
- Ignores some I/O results with `let _ = ...`
- Logs accept errors with `eprintln!`
- Uses `unwrap()` for `peer_addr()`

This is acceptable for a learning/demo server, but production code should propagate or handle these errors more explicitly.

## Behavior Notes

- The server only listens on loopback (`127.0.0.1`), so it is local-only.
- It responds with `200 OK` for any incoming request data (no path/method parsing yet).
- Connection count represents active handler threads, not total historical requests.

## Possible Improvements

1. Parse HTTP request line and route by path/method.
2. Add graceful shutdown support.
3. Replace `unwrap()` with safer error handling.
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
