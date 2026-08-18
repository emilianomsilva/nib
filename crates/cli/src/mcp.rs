use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;

use toth_app::{Config, ServiceImpl};

pub async fn run_stdio_mcp_server(
    db_path: PathBuf,
    data_dir: PathBuf,
    attachment_dir: PathBuf,
) -> Result<(), Box<dyn std::error::Error>> {
    std::fs::create_dir_all(&data_dir)?;
    std::fs::create_dir_all(&attachment_dir)?;
    let config = Config {
        data_dir: data_dir.clone(),
        database_path: db_path.clone(),
        index_database_path: data_dir.join("toth.index.db"),
        attachment_dir,
        lock_path: data_dir.join("toth.lock"),
        ..Config::default()
    };
    let service = ServiceImpl::open(&db_path, Some(config))?;
    toth_mcp::run_stdio(Arc::new(service)).await?;
    Ok(())
}

pub fn print_mcp_config(
    name: &str,
    command: &str,
    json_output: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let config = serde_json::json!({
        "name": name,
        "command": command,
        "mcpServers": {
            name: { "command": command, "args": ["mcp"] }
        }
    });
    if json_output {
        println!("{}", serde_json::to_string_pretty(&config)?);
    } else {
        println!("MCP command: {command} mcp");
        println!(
            "{}",
            serde_json::to_string_pretty(&serde_json::json!({"mcpServers": config["mcpServers"]}))?
        );
    }
    Ok(())
}

pub fn install_mcp_client(
    client: &str,
    name: &str,
    command: &str,
    config_path: Option<&str>,
    dry_run: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let normalized = match client.to_ascii_lowercase().as_str() {
        "claude" | "claudecode" => "claude-code".to_string(),
        "open-code" => "opencode".to_string(),
        value => value.to_string(),
    };

    if normalized == "opencode" {
        let path = config_path
            .map(PathBuf::from)
            .or_else(|| dirs::config_dir().map(|dir| dir.join("opencode").join("opencode.json")))
            .unwrap_or_else(|| PathBuf::from(".config/opencode/opencode.json"));
        if dry_run {
            println!(
                "Would update {} with server {name:?} -> {command} mcp",
                path.display()
            );
            return Ok(());
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut value = if path.exists() {
            serde_json::from_str(&std::fs::read_to_string(&path)?)
                .unwrap_or_else(|_| serde_json::json!({}))
        } else {
            serde_json::json!({})
        };
        if !value.is_object() {
            value = serde_json::json!({});
        }
        let servers = value
            .as_object_mut()
            .expect("object initialized")
            .entry("mcp")
            .or_insert_with(|| serde_json::json!({}));
        servers[name] = serde_json::json!({
            "type": "local",
            "command": [command, "mcp"],
            "enabled": true
        });
        std::fs::write(&path, serde_json::to_string_pretty(&value)?)?;
        println!("Configured Toth MCP for OpenCode in {}", path.display());
        return Ok(());
    }

    let (program, args): (&str, Vec<&str>) = if normalized == "claude-code" {
        (
            "claude",
            vec![
                "mcp",
                "add",
                "--transport",
                "stdio",
                "--scope",
                "user",
                name,
                "--",
                command,
                "mcp",
            ],
        )
    } else {
        (
            normalized.as_str(),
            vec!["mcp", "add", name, "--", command, "mcp"],
        )
    };
    if dry_run {
        println!("{} {}", program, args.join(" "));
        return Ok(());
    }
    match Command::new(program).args(&args).status() {
        Ok(status) if status.success() => println!("Configured Toth MCP for {normalized}"),
        Ok(status) => eprintln!("{normalized} exited with {status}"),
        Err(_) => println!(
            "Client {normalized:?} was not found. Run: {program} {}",
            args.join(" ")
        ),
    }
    Ok(())
}

pub fn install_all_mcp_clients(
    name: &str,
    command: &str,
    config_path: Option<&str>,
    dry_run: bool,
) -> Result<(), Box<dyn std::error::Error>> {
    for client in ["opencode", "codex", "claude-code", "agy"] {
        install_mcp_client(client, name, command, config_path, dry_run)?;
    }
    Ok(())
}
