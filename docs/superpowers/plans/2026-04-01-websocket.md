# Kawoosh WebSocket Client Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add minimal WebSocket support to kawoosh-core — connect to a WS endpoint with custom headers, send messages, receive messages, disconnect.

**Architecture:** A `websocket` module wrapping tokio-tungstenite. `WebSocketConnection` manages the connection lifecycle. Messages are sent/received as text strings. The module exposes a simple API: `connect()` returns a `WebSocketConnection`, which has `send()`, `receive()`, and `close()` methods.

**Tech Stack:** tokio-tungstenite 0.24, futures-util 0.3 (for stream/sink traits)

---

## File Structure

```
crates/kawoosh-core/
  Cargo.toml                    # modified: add tokio-tungstenite, futures-util, tokio
  src/
    lib.rs                      # modified: add websocket module
    websocket.rs                # new: WebSocketConnection
```

---

### Task 1: WebSocket connection

**Files:**
- Modify: `crates/kawoosh-core/Cargo.toml`
- Create: `crates/kawoosh-core/src/websocket.rs`
- Modify: `crates/kawoosh-core/src/lib.rs`

- [ ] **Step 1: Add dependencies to `crates/kawoosh-core/Cargo.toml`**

Add to `[dependencies]`:
```toml
futures-util = "0.3"
tokio = { version = "1", features = ["sync"] }
tokio-tungstenite = { version = "0.24", features = ["connect"] }
```

Note: tokio is now a regular dependency (not just dev) because the websocket module needs `tokio::sync::Mutex`.

- [ ] **Step 2: Write the websocket module**

Create `crates/kawoosh-core/src/websocket.rs`:

```rust
use std::collections::HashMap;

use futures_util::stream::SplitSink;
use futures_util::stream::SplitStream;
use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{connect_async, MaybeTlsStream, WebSocketStream};

use crate::errors::KawooshError;
use crate::request::WebSocketRequest;

type WsStream = WebSocketStream<MaybeTlsStream<TcpStream>>;

pub struct WebSocketConnection {
    sender: SplitSink<WsStream, Message>,
    receiver: SplitStream<WsStream>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum WsMessage {
    Text(String),
    Binary(Vec<u8>),
    Close,
}

impl WebSocketConnection {
    pub async fn connect(
        request: &WebSocketRequest,
    ) -> Result<Self, KawooshError> {
        let mut ws_request = request.url.as_str().into_client_request().map_err(|e| {
            KawooshError::InvalidRequest(format!(
                "Invalid WebSocket URL: {}",
                e
            ))
        })?;

        for (key, value) in &request.headers {
            ws_request.headers_mut().insert(
                key.parse().map_err(|e| {
                    KawooshError::InvalidRequest(format!(
                        "Invalid header name '{}': {}",
                        key, e
                    ))
                })?,
                value.parse().map_err(|e| {
                    KawooshError::InvalidRequest(format!(
                        "Invalid header value for '{}': {}",
                        key, e
                    ))
                })?,
            );
        }

        let (ws_stream, _response) = connect_async(ws_request)
            .await
            .map_err(|e| {
                KawooshError::HttpError(format!(
                    "WebSocket connection failed: {}",
                    e
                ))
            })?;

        let (sender, receiver) = ws_stream.split();

        Ok(WebSocketConnection { sender, receiver })
    }

    pub async fn send(&mut self, text: &str) -> Result<(), KawooshError> {
        self.sender
            .send(Message::Text(text.to_string()))
            .await
            .map_err(|e| {
                KawooshError::HttpError(format!(
                    "WebSocket send failed: {}",
                    e
                ))
            })
    }

    pub async fn receive(&mut self) -> Result<Option<WsMessage>, KawooshError> {
        match self.receiver.next().await {
            Some(Ok(msg)) => match msg {
                Message::Text(text) => Ok(Some(WsMessage::Text(text.to_string()))),
                Message::Binary(data) => {
                    Ok(Some(WsMessage::Binary(data.to_vec())))
                }
                Message::Close(_) => Ok(Some(WsMessage::Close)),
                Message::Ping(_) | Message::Pong(_) | Message::Frame(_) => {
                    // Skip control frames, try next message
                    self.receive().await
                }
            },
            Some(Err(e)) => Err(KawooshError::HttpError(format!(
                "WebSocket receive error: {}",
                e
            ))),
            None => Ok(None), // Stream ended
        }
    }

    pub async fn close(&mut self) -> Result<(), KawooshError> {
        self.sender
            .send(Message::Close(None))
            .await
            .map_err(|e| {
                KawooshError::HttpError(format!(
                    "WebSocket close failed: {}",
                    e
                ))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::SocketAddr;
    use tokio::net::TcpListener;
    use futures_util::{SinkExt, StreamExt};

    /// Start a simple echo WebSocket server, returns the address
    async fn start_echo_server() -> SocketAddr {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(async move {
                    let ws = tokio_tungstenite::accept_async(stream)
                        .await
                        .unwrap();
                    let (mut tx, mut rx) = ws.split();
                    while let Some(Ok(msg)) = rx.next().await {
                        match msg {
                            Message::Text(_) | Message::Binary(_) => {
                                let _ = tx.send(msg).await;
                            }
                            Message::Close(_) => break,
                            _ => {}
                        }
                    }
                });
            }
        });

        addr
    }

    #[tokio::test]
    async fn test_connect_and_echo() {
        let addr = start_echo_server().await;
        let request = WebSocketRequest {
            name: "test".to_string(),
            url: format!("ws://{}", addr),
            headers: HashMap::new(),
            auth: None,
        };

        let mut conn = WebSocketConnection::connect(&request)
            .await
            .unwrap();

        conn.send("hello").await.unwrap();
        let msg = conn.receive().await.unwrap().unwrap();
        assert_eq!(msg, WsMessage::Text("hello".to_string()));

        conn.send("world").await.unwrap();
        let msg = conn.receive().await.unwrap().unwrap();
        assert_eq!(msg, WsMessage::Text("world".to_string()));

        conn.close().await.unwrap();
    }

    #[tokio::test]
    async fn test_connect_invalid_url() {
        let request = WebSocketRequest {
            name: "test".to_string(),
            url: "ws://127.0.0.1:1".to_string(),
            headers: HashMap::new(),
            auth: None,
        };
        let result = WebSocketConnection::connect(&request).await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_connect_with_headers() {
        let addr = start_echo_server().await;
        let request = WebSocketRequest {
            name: "test".to_string(),
            url: format!("ws://{}", addr),
            headers: HashMap::from([(
                "X-Custom".to_string(),
                "value".to_string(),
            )]),
            auth: None,
        };

        let mut conn = WebSocketConnection::connect(&request)
            .await
            .unwrap();
        conn.send("ping").await.unwrap();
        let msg = conn.receive().await.unwrap().unwrap();
        assert_eq!(msg, WsMessage::Text("ping".to_string()));
        conn.close().await.unwrap();
    }
}
```

- [ ] **Step 3: Register module in lib.rs**

Add `pub mod websocket;` to `crates/kawoosh-core/src/lib.rs` in alphabetical order (after `workspace`).

- [ ] **Step 4: Run tests**

Run: `cargo test -p kawoosh-core`
Expected: ~113 tests pass (110 previous + 3 websocket)

- [ ] **Step 5: Commit**

```bash
git add crates/kawoosh-core/Cargo.toml crates/kawoosh-core/src/websocket.rs crates/kawoosh-core/src/lib.rs
git commit -m "feat: add WebSocket client — connect, send, receive, close"
```
