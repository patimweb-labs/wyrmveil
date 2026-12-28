//! `wyrmveil-broker` serves, `wyrmveil-broker gesund` asks whether it does.
use anyhow::{Context, Result, ensure};
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;
use wyrmveil_broker::{Settings, router};

fn setting(name: &str) -> String {
    std::env::var(name).unwrap_or_default().trim().to_owned()
}
#[tokio::main]
async fn main() -> Result<()> {
    if std::env::args().nth(1).as_deref() == Some("gesund") {
        let mut s = TcpStream::connect(("127.0.0.1", 8080))?;
        s.set_read_timeout(Some(Duration::from_secs(3)))?;
        s.write_all(b"GET /gesund HTTP/1.0\r\n\r\n")?;
        let mut a = [0; 12];
        s.read_exact(&mut a)?;
        ensure!(a.ends_with(b"200"), "antwortet nicht richtig");
        return Ok(());
    }
    let settings = Settings {
        proxy: setting("WYRMVEIL_PROXY") == "1",
        turn_urls: setting("WYRMVEIL_TURN_URLS")
            .split_whitespace()
            .map(Into::into)
            .collect(),
        turn_secret: setting("WYRMVEIL_TURN_GEHEIMNIS"),
        ..Default::default()
    };
    ensure!(
        settings.turn_urls.is_empty() || settings.turn_secret.len() >= 32,
        "WYRMVEIL_TURN_GEHEIMNIS braucht mindestens 32 Zeichen"
    );
    let door = tokio::net::TcpListener::bind("[::]:8080")
        .await
        .context("Port 8080 ist belegt")?;
    println!("Wyrmveil · Vermittler bereit");
    let service = router(settings).into_make_service_with_connect_info::<SocketAddr>();
    axum::serve(door, service)
        .with_graceful_shutdown(stopped())
        .await?;
    Ok(())
}
async fn stopped() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut end) = signal(SignalKind::terminate()) {
            tokio::select! { _ = end.recv() => (), _ = tokio::signal::ctrl_c() => () }
            // Open sessions would hold us for minutes.
            std::process::exit(0)
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}
