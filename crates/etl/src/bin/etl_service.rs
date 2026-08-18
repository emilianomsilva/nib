//! Local gRPC ETL service.

#[cfg(unix)]
async fn shutdown_signal() {
    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        .expect("failed to install SIGTERM handler");
    let mut interrupt = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::interrupt())
        .expect("failed to install SIGINT handler");
    tokio::select! {
        _ = terminate.recv() => {
            log::info!("signal received, shutting down");
        }
        _ = interrupt.recv() => {
            log::info!("signal received, shutting down");
        }
    }
}

#[cfg(not(unix))]
async fn shutdown_signal() {
    if tokio::signal::ctrl_c().await.is_ok() {
        log::info!("interrupt received, shutting down");
    }
}

#[tokio::main]
async fn main() {
    env_logger::init();
    let bind = std::env::var("TOTH_ETL_BIND").unwrap_or_else(|_| "127.0.0.1:50051".into());
    let address = match bind.parse() {
        Ok(value) => value,
        Err(error) => {
            eprintln!("invalid TOTH_ETL_BIND: {error}");
            std::process::exit(2);
        }
    };
    let allow_remote_bind = std::env::var("TOTH_ETL_ALLOW_REMOTE_BIND").as_deref() == Ok("true");
    let allow_remote_path =
        std::env::var("TOTH_ETL_ALLOW_REMOTE_PATH_ACCESS").as_deref() == Ok("true");
    if let Err(error) = toth_etl::grpc::run_server_with_policy_shutdown(
        address,
        allow_remote_bind,
        allow_remote_path,
        shutdown_signal(),
    )
    .await
    {
        eprintln!("ETL service error: {error}");
        std::process::exit(1);
    }
}
