use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use nib_app::{Config, Service, ServiceImpl};
use nib_httpapi::{create_router_with_activity, serve, serve_with_idle_shutdown, ActivityCounter};

pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    pub db_path: PathBuf,
    pub data_dir: PathBuf,
    pub attachment_dir: PathBuf,
    pub open_browser: bool,
}

pub async fn run_server(config: ServerConfig) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(&config.data_dir)?;
    std::fs::create_dir_all(&config.attachment_dir)?;

    let app_config = Config {
        data_dir: config.data_dir.clone(),
        database_path: config.db_path.clone(),
        index_database_path: config.data_dir.join("nib.index.db"),
        attachment_dir: config.attachment_dir,
        lock_path: config.data_dir.join("nib.lock"),
        http_host: config.host.clone(),
        http_port: config.port,
        ..Config::default()
    };

    let service = Arc::new(ServiceImpl::open(&config.db_path, Some(app_config))?);
    let _worker_cancel = service.start_job_worker();
    let activity = ActivityCounter::default();
    let router = create_router_with_activity(service, activity.clone());
    let address: SocketAddr = format!("{}:{}", config.host, config.port).parse()?;

    if config.open_browser {
        let url = format!("http://{}:{}", config.host, config.port);
        tokio::spawn(async move {
            tokio::time::sleep(tokio::time::Duration::from_millis(200)).await;
            #[cfg(target_os = "linux")]
            let _ = std::process::Command::new("xdg-open").arg(&url).spawn();
            #[cfg(target_os = "macos")]
            let _ = std::process::Command::new("open").arg(&url).spawn();
            #[cfg(target_os = "windows")]
            let _ = std::process::Command::new("cmd")
                .args(["/C", "start", &url])
                .spawn();
        });
        // The UI watchdog: when the browser tab closes, activity stops and
        // the server shuts down after a 20-second grace period.
        serve_with_idle_shutdown(address, router, activity, Duration::from_secs(20)).await?;
    } else {
        serve(address, router).await?;
    }
    Ok(())
}
