//! `steadyinvest-server` starts the server. `steadyinvest-server health` asks a running one whether it
//! is well, for Docker. `steadyinvest-server reset-password NAME` helps an administrator who cannot
//! sign in any more.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;
use steadyinvest_server::settings::Settings;
use steadyinvest_services::{Access, Refusal, Services, Store, StoreError, SystemClock};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::signal::unix::{SignalKind, signal};
use tokio::time::{Instant, sleep, timeout};
use tracing_subscriber::EnvFilter;

/// What requests under way get to finish when the server stops; Docker kills it after ten seconds.
const STOP_WAIT: Duration = Duration::from_secs(5);
/// PostgreSQL starts at the same time and needs a few seconds, more on its first start.
const DATABASE_WAIT: Duration = Duration::from_secs(90);

#[tokio::main]
async fn main() -> ExitCode {
    let settings = Settings::read(|name| std::env::var(name).ok());
    match std::env::args().nth(1).as_deref() {
        None => {}
        Some("health") => return health(settings.ok().map(|s| s.listen)).await,
        Some("reset-password") => {
            let name: Vec<String> = std::env::args().skip(2).collect();
            return reset_password(settings, &name.join(" ")).await;
        }
        Some(other) => {
            eprintln!("unknown command: {other}");
            return ExitCode::FAILURE;
        }
    }
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info,sqlx=warn"));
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

/// Ends when Docker or the keyboard asks the server to stop.
fn stop_request() -> std::io::Result<impl Future<Output = ()>> {
    let mut terminate = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    Ok(async move {
        tokio::select! {
            _ = terminate.recv() => {}
            _ = interrupt.recv() => {}
        }
        tracing::info!("stopping on request");
    })
}

async fn serve(settings: Settings) -> Result<(), Box<dyn std::error::Error>> {
    let version = env!("CARGO_PKG_VERSION");
    let mut stop_request = Box::pin(stop_request()?);
    let opened = tokio::select! {
        opened = open(&settings.database) => opened,
        () = &mut stop_request => return Ok(()),
    };
    let store = match opened {
        Err(e) if e.is_unreachable() => {
            return Err(format!(
                "no database answers at {}:{}, the address of STEADYINVEST_DATABASE_HOST ({e})",
                settings.database.host, settings.database.port
            )
            .into());
        }
        Err(e) if e.is_wrong_access() => {
            return Err(format!(
                "PostgreSQL refuses STEADYINVEST_DATABASE_PASSWORD or STEADYINVEST_DATABASE_USER. \
                 It keeps the password of its first start ({e})"
            )
            .into());
        }
        store => store?,
    };
    let services =
        Services::new(store, Arc::new(SystemClock))?.with_smtp_password(settings.smtp_password);
    let address = settings.public_address;
    if let Some(code) = services.setup_code().await? {
        // A warning, so that a quieter log still shows it.
        tracing::warn!(
            "no account yet: open {} and enter the setup code {}",
            address.origin(),
            code.shown()
        );
    }
    let listener = TcpListener::bind(settings.listen).await?;
    tracing::info!(version, listen = %settings.listen, "the server is ready");
    let app = steadyinvest_server::app(services, address, &settings.web_folder);
    let (stopping, stop) = tokio::sync::oneshot::channel();
    let serving = axum::serve(listener, app).with_graceful_shutdown(async move {
        stop_request.await;
        let _ = stopping.send(());
    });
    tokio::select! {
        done = async { serving.await } => done?,
        () = async {
            // Without a request to stop, this side waits forever.
            if stop.await.is_err() {
                std::future::pending::<()>().await;
            }
            sleep(STOP_WAIT).await;
        } => tracing::warn!("a request did not finish in time"),
    }
    tracing::info!("the server has stopped");
    Ok(())
}

/// Beside a running server. The temporary password goes to the screen, never to the log.
async fn reset_password(settings: Result<Settings, Vec<String>>, name: &str) -> ExitCode {
    let settings = match settings {
        Ok(settings) => settings,
        Err(problems) => {
            eprintln!("{}", problems.join("\n"));
            return ExitCode::FAILURE;
        }
    };
    let reset = async {
        let store = Store::beside(&settings.database).await?;
        let services = Services::new(store, Arc::new(SystemClock))?;
        match services.reset_administrator(name).await {
            Err(Refusal::UnknownMember | Refusal::InvalidName { .. }) => {
                let known = services.administrators().await?;
                let names: Vec<String> = known.into_iter().map(|m| m.name).collect();
                Ok::<_, Refusal>(Err(names))
            }
            done => Ok(Ok(done?)),
        }
    };
    match reset.await {
        Ok(Ok(password)) => {
            println!("Temporary password: {password}");
            println!("The next sign-in asks for a new one. Earlier sessions have ended.");
            ExitCode::SUCCESS
        }
        Ok(Err(names)) => {
            eprintln!("No administrator has this name: \"{name}\"");
            eprintln!("Administrators: {}", names.join(", "));
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

/// The address this server answers on, as seen from the same container.
fn own_address(listen: Option<SocketAddr>) -> SocketAddr {
    let local = IpAddr::V4(Ipv4Addr::LOCALHOST);
    match listen {
        Some(l) if l.ip().is_unspecified() => SocketAddr::new(local, l.port()),
        Some(l) => l,
        None => SocketAddr::new(local, 8080),
    }
}

async fn health(listen: Option<SocketAddr>) -> ExitCode {
    let ask = async {
        let mut stream = TcpStream::connect(own_address(listen)).await?;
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
