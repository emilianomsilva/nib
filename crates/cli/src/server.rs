use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use toth_app::{Config, Service, ServiceImpl};
use toth_httpapi::{create_router, serve};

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
        index_database_path: config.data_dir.join("toth.index.db"),
        attachment_dir: config.attachment_dir,
        lock_path: config.data_dir.join("toth.lock"),
        http_host: config.host.clone(),
        http_port: config.port,
        ..Config::default()
    };

    let service = Arc::new(ServiceImpl::open(&config.db_path, Some(app_config))?);
    let _worker_cancel = service.start_job_worker();
    let router = create_router(service);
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
    }

    serve(address, router).await?;
    Ok(())
}
