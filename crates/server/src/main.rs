use std::net::SocketAddr;
use std::path::PathBuf;

use questions::Pool;
use server::{Rooms, router, sweep_forever};

fn env(name: &str, default: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| default.to_owned())
}

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let web = PathBuf::from(env("WEB_DIR", "app/dist"));
    let address: SocketAddr = env("LISTEN", "127.0.0.1:8787").parse().map_err(|e| {
        std::io::Error::new(std::io::ErrorKind::InvalidInput, format!("LISTEN: {e}"))
    })?;
    let pool = match env("QUESTIONS", "reviewed").as_str() {
        "drafts" => Pool::IncludingDrafts,
        _ => Pool::ReviewedOnly,
    };

    let rooms = Rooms::new(pool);
    tokio::spawn(sweep_forever(rooms.clone()));
    let listener = tokio::net::TcpListener::bind(address).await?;
    println!("listening on http://{address}");
    axum::serve(listener, router(rooms, &web))
        .with_graceful_shutdown(shutdown())
        .await
}

async fn shutdown() {
    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        .expect("signal handlers can be installed");
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {}
        _ = terminate.recv() => {}
    }
}
