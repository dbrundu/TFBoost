//! `tfboost-gui healthcheck`, for Podman. A plain HTTP request over TCP, so
//! neither the image nor this program needs an HTTP client.

use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

pub async fn check() -> bool {
    let port = std::env::var("LEPTOS_SITE_ADDR")
        .ok()
        .and_then(|addr| addr.rsplit_once(':')?.1.parse().ok())
        .unwrap_or(8430);
    let answer = tokio::time::timeout(Duration::from_secs(2), request(port)).await;
    matches!(answer, Ok(Ok(true)))
}

async fn request(port: u16) -> std::io::Result<bool> {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).await?;
    stream
        .write_all(b"GET /healthz HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
        .await?;
    let mut head = [0_u8; 12];
    stream.read_exact(&mut head).await?;
    Ok(&head == b"HTTP/1.1 200")
}
