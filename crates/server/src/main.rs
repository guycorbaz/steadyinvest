//! `steadyinvest-server` starts the server. `steadyinvest-server health` asks a running one whether it
//! is well, for Docker. `steadyinvest-server reset-password NAME` helps an administrator who cannot
//! sign in any more. `steadyinvest-server restore FILE` replaces all data by those of a backup.

use jiff::Timestamp;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;
use steadyinvest_server::settings::Settings;
use steadyinvest_services::{
    Backups, EODHD_ADDRESS, Kind, Refusal, Services, Store, StoreError, SystemClock,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::signal::unix::{SignalKind, signal};
use tokio::time::{Instant, sleep, timeout};
use tracing_subscriber::EnvFilter;

/// What requests under way get to finish when the server stops; Docker kills it after ten seconds.
const STOP_WAIT: Duration = Duration::from_secs(5);
/// What a backup or a run under way gets after them. Two seconds are left to record one that did not end.
const BACKUP_WAIT: Duration = Duration::from_secs(3);
/// PostgreSQL starts at the same time and needs a few seconds, more on its first start.
const DATABASE_WAIT: Duration = Duration::from_secs(90);

#[tokio::main]
async fn main() -> ExitCode {
    let settings = Settings::read(|name| std::env::var(name).ok());
    match std::env::args().nth(1).as_deref() {
        None => {}
        Some("health") => return health(settings.ok().map(|s| s.listen)).await,
        Some("restore") => {
            let name: Vec<String> = std::env::args().skip(2).collect();
            return restore(settings, &name.join(" ")).await;
        }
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

/// Try again for a while, as long as the database does not answer.
async fn once_there<T>(work: impl AsyncFn() -> Result<T, StoreError>) -> Result<T, StoreError> {
    let end = Instant::now() + DATABASE_WAIT;
    let mut told = false;
    loop {
        match work().await {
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
    let backups = settings.backups();
    let opened = tokio::select! {
        opened = once_there(async || {
            Store::open(&settings.database, &backups, Timestamp::now()).await
        }) => opened,
        () = &mut stop_request => return Ok(()),
    };
    let (store, before_update) = match opened {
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
        opened => opened?,
    };
    if settings.eodhd_address.is_some() {
        tracing::warn!("EODHD is asked at another address, set by STEADYINVEST_EODHD_ADDRESS");
    }
    let eodhd = settings.eodhd_address.as_deref().unwrap_or(EODHD_ADDRESS);
    let services = Services::new(store, Arc::new(SystemClock), settings.private_folder, eodhd)?
        .with_backups(backups.clone());
    let backed_up = before_update.is_some();
    if let Some(file) = before_update {
        tracing::info!(file = file.name, "backup written before the update");
        services.record_backup_before_update(&file).await?;
    }
    if let Err(e) = backups.remove_partial().await {
        tracing::error!(error = %e, "the backup folder cannot be used");
    }
    // E01-REQ-42 — once, after the migrations and the backup before an update (one is written
    // first if none was), before any run or request: the validations made under an earlier method
    // are read again under the current one. A request to stop ends it; what is read stays, and
    // the next start reads the rest.
    tokio::select! {
        read = services.reread_validations_at_start(backed_up) => {
            if let Err(e) = read {
                tracing::error!(error = %e, "the validations are not read again under the current method");
            }
        }
        () = &mut stop_request => {
            // A backup written before the reading is recorded as stopped.
            services.end_backups(BACKUP_WAIT).await;
            return Ok(());
        }
    }
    tokio::spawn(nightly_backups(services.clone()));
    tokio::spawn(scheduled_updates(services.clone()));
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
    let app = steadyinvest_server::app(services.clone(), address, &settings.web_folder);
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
    // A backup answers its request at once and goes on: the stop waits for it too.
    // So does a run, which ends at once and records why.
    tokio::join!(
        services.end_backups(BACKUP_WAIT),
        services.end_updates(BACKUP_WAIT)
    );
    tracing::info!("the server has stopped");
    Ok(())
}

async fn nightly_backups(services: Services) {
    loop {
        match services.nightly_backup().await {
            Ok(None) => {}
            Ok(Some(file)) => tracing::info!(file = file.name, "nightly backup written"),
            Err(e) => tracing::error!(error = %e, "no nightly backup"),
        }
        sleep(Duration::from_secs(60)).await;
    }
}

/// The scheduled run starts within this time of its update time (E04-REQ-36). The decision is
/// `Services::scheduled_update`; this loop only asks.
const SCHEDULE_TICK: Duration = Duration::from_secs(15);

async fn scheduled_updates(services: Services) {
    loop {
        match services.scheduled_update().await {
            Ok(None) => {}
            Ok(Some((run, _))) => tracing::info!(%run, "the scheduled update has started"),
            Err(e) => tracing::error!(error = %e, "the scheduled update cannot be checked"),
        }
        sleep(SCHEDULE_TICK).await;
    }
}

/// What the person must type: a word that nobody enters by habit.
const CONFIRMATION: &str = "RESTORE";

/// The second confirmation, when the present data cannot be saved.
const WITHOUT_COPY: &str = "WITHOUT COPY";

fn confirm(word: &str) -> Result<(), String> {
    println!("Type {word} to go on:");
    let mut typed = String::new();
    std::io::stdin()
        .read_line(&mut typed)
        .map_err(|e| e.to_string())?;
    if typed.trim() == word {
        Ok(())
    } else {
        Err("not confirmed".to_string())
    }
}

/// While no server runs.
async fn restore(settings: Result<Settings, Vec<String>>, name: &str) -> ExitCode {
    let settings = match settings {
        Ok(settings) => settings,
        Err(problems) => {
            eprintln!("{}", problems.join("\n"));
            return ExitCode::FAILURE;
        }
    };
    match try_restore(&settings.backups(), name).await {
        Ok(()) => {
            println!(
                "The backup is restored. Agent keys are as they were at its date: a key revoked since \
                 then is active again.\nStart the server: it updates the database if needed. Before \
                 you let agents and members back in, open Agent keys and revoke again every key that \
                 must not work."
            );
            ExitCode::SUCCESS
        }
        Err(reason) => {
            eprintln!("Nothing has changed: {reason}");
            ExitCode::FAILURE
        }
    }
}

async fn try_restore(backups: &Backups, name: &str) -> Result<(), String> {
    let in_folder = std::path::Path::new(name).file_name() == Some(name.as_ref());
    if !in_folder {
        let files = backups.list().await.map_err(|e| e.to_string())?;
        let names: Vec<String> = files.into_iter().map(|f| f.name).collect();
        return Err(format!(
            "give the name of one file of the backup folder\n{}",
            names.join("\n")
        ));
    }
    let content = backups
        .check(name)
        .await
        .map_err(|e| format!("{name}: {e}"))?;
    let structure = once_there(async || backups.present_structure().await)
        .await
        .map_err(|e| e.to_string())?;
    let ready = backups.ready_for_restore().await;
    ready.map_err(|e| e.to_string())?;
    println!("{name}");
    println!("Saved on {} by version {}.", content.at, content.version);
    println!("All present data of the database will be replaced.");
    confirm(CONFIRMATION)?;
    if let Some(structure) = structure {
        let saved = backups.write(Kind::BeforeRestore, structure, Timestamp::now());
        match saved.await {
            Ok(saved) => println!("The present data are saved in {}", saved.name),
            // A damaged database is a reason to restore.
            Err(e) => {
                println!("The present data cannot be saved first: {e}");
                println!("Without that copy they are lost for good.");
                confirm(WITHOUT_COPY)?;
            }
        }
    }
    let restored = backups.restore(name, &content).await;
    restored.map_err(|e| e.to_string())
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
        let eodhd = settings.eodhd_address.as_deref().unwrap_or(EODHD_ADDRESS);
        let services = Services::new(store, Arc::new(SystemClock), settings.private_folder, eodhd)?;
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
