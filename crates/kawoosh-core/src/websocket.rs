use futures_util::stream::SplitSink;
use futures_util::stream::SplitStream;
use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::header::HeaderName;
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
                key.parse::<HeaderName>().map_err(|e| {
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
        loop {
            match self.receiver.next().await {
                Some(Ok(msg)) => match msg {
                    Message::Text(text) => {
                        return Ok(Some(WsMessage::Text(text.to_string())))
                    }
                    Message::Binary(data) => {
                        return Ok(Some(WsMessage::Binary(data.to_vec())))
                    }
                    Message::Close(_) => return Ok(Some(WsMessage::Close)),
                    Message::Ping(_) | Message::Pong(_) | Message::Frame(_) => {
                        // Skip control frames, try next message
                        continue;
                    }
                },
                Some(Err(e)) => {
                    return Err(KawooshError::HttpError(format!(
                        "WebSocket receive error: {}",
                        e
                    )))
                }
                None => return Ok(None),
            }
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
    use futures_util::{SinkExt, StreamExt};
    use std::collections::HashMap;
    use std::net::SocketAddr;
    use tokio::net::TcpListener;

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
