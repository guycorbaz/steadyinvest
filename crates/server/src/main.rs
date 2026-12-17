//! `steadyinvest-server` starts the server; `steadyinvest-server health` asks a running one whether
//! it is well, for Docker.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;
use steadyinvest_server::settings::Settings;
use steadyinvest_services::{Access, Services, Store, StoreError, SystemClock};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::signal::unix::{SignalKind, signal};
use tokio::time::{Instant, sleep, timeout};
use tracing_subscriber::EnvFilter;

/// PostgreSQL starts at the same time and needs a few seconds, more on its first start.
const DATABASE_WAIT: Duration = Duration::from_secs(90);

#[tokio::main]
async fn main() -> ExitCode {
    let settings = Settings::read(|name| std::env::var(name).ok());
    match std::env::args().nth(1).as_deref() {
        None => {}
        Some("health") => return health(settings.ok().map(|s| s.listen)).await,
        Some(other) => {
            eprintln!("unknown command: {other}");
            return ExitCode::FAILURE;
        }
    }
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(false)
        .init();
    let settings = match settings {
        Ok(settings) => settings,
        Err(problems) => {
            for problem in problems {
                tracing::error!("{problem}");
            }
            return ExitCode::FAILURE;
        }
    };
    match serve(settings).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            tracing::error!(error = %e, "the server stops");
            ExitCode::FAILURE
        }
    }
}

async fn open(access: &Access) -> Result<Store, StoreError> {
    let end = Instant::now() + DATABASE_WAIT;
    let mut told = false;
    loop {
        match Store::open(access).await {
            Err(e) if e.is_unreachable() && Instant::now() < end => {
                if !told {
                    tracing::info!("waiting for the database");
                    told = true;
                }
                sleep(Duration::from_secs(1)).await;
            }
            done => return done,
        }
    }
}

async fn serve(settings: Settings) -> Result<(), Box<dyn std::error::Error>> {
    let version = env!("CARGO_PKG_VERSION");
    let store = open(&settings.database).await?;
    let services = Services::new(store, Arc::new(SystemClock))?;
    let address = settings.public_address;
    if let Some(code) = services.setup_code().await? {
        tracing::info!(
            "no account yet: open {} and enter the setup code {}",
            address.origin(),
            code.shown()
        );
    }
    let listener = TcpListener::bind(settings.listen).await?;
    tracing::info!(version, listen = %settings.listen, "the server is ready");
    let app = steadyinvest_server::app(services, address, &settings.web_folder);
    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            tokio::select! {
                _ = terminate.recv() => {}
                _ = interrupt.recv() => {}
            }
            tracing::info!("the server stops on request");
        })
        .await?;
    Ok(())
}

async fn health(listen: Option<SocketAddr>) -> ExitCode {
    let port = listen.map_or(8080, |l| l.port());
    let ask = async {
        let local = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port);
        let mut stream = TcpStream::connect(local).await?;
        stream
            .write_all(b"GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            .await?;
        let mut answer = String::new();
        stream.read_to_string(&mut answer).await?;
        Ok::<_, std::io::Error>(answer)
    };
    match timeout(Duration::from_secs(8), ask).await {
        Ok(Ok(answer)) => {
            println!("{}", answer.lines().last().unwrap_or_default());
            if answer.starts_with("HTTP/1.1 200 ") {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        _ => {
            eprintln!("the server does not answer");
            ExitCode::FAILURE
        }
    }
}
