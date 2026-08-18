use std::fs::{self, OpenOptions};
use std::io;
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use tauri::path::BaseDirectory;
use tauri::{Manager, RunEvent};

const API_ADDR: &str = "127.0.0.1:8095";

#[derive(Default)]
struct ProcessState {
    children: Mutex<Vec<Child>>,
}

impl ProcessState {
    fn start(&self, handle: &tauri::AppHandle) -> Result<(), Box<dyn std::error::Error>> {
        let legacy_dir = handle.path().app_data_dir().ok();
        let canonical_dir = handle.path().data_dir().map(|p| p.join("toth")).unwrap_or_else(|_| PathBuf::from(".toth_data"));
        let data_dir = std::env::var("TOTH_DATA_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| {
                if canonical_dir.join("toth.db").exists() {
                    canonical_dir
                } else if let Some(ref legacy) = legacy_dir {
                    if legacy.join("toth.db").exists() {
                        legacy.clone()
                    } else {
                        canonical_dir
                    }
                } else {
                    canonical_dir
                }
            });
        let resource_dir = handle.path().resolve("runtime", BaseDirectory::Resource)?;
        let log_dir = data_dir.join("logs");
        fs::create_dir_all(&log_dir)?;

        let toth_unified = resolve_toth_binary(&resource_dir).ok_or_else(|| {
            format!(
                "unified Toth binary could not be found (checked {}, /usr/lib/Toth/runtime/toth, /usr/bin/toth)",
                resource_dir.display()
            )
        })?;
        let antiword_binary = runtime_binary(&resource_dir, "antiword");
        let antiword_home = resource_dir.join("antiword-resources");

        let mut api = spawn_service(
            &toth_unified,
            &["serve", "--port", "8095", "--host", "127.0.0.1"],
            &[
                ("TOTH_DATA_DIR", data_dir.to_string_lossy().into_owned()),
                ("TOTH_DB", data_dir.join("toth.db").to_string_lossy().into_owned()),
                ("TOTH_HTTP_HOST", "127.0.0.1".to_owned()),
                ("TOTH_HTTP_PORT", "8095".to_owned()),
                ("TOTH_LOG_FORMAT", "text".to_owned()),
                (
                    "TOTH_ANTIWORD_PATH",
                    antiword_binary.to_string_lossy().into_owned(),
                ),
                ("ANTIWORDHOME", antiword_home.to_string_lossy().into_owned()),
            ],
            &log_dir.join("api.log"),
            &data_dir,
        )?;
        let _ = wait_for_port(&mut api, API_ADDR.parse()?, "API");
        if let Ok(mut children) = self.children.lock() {
            children.push(api);
        }

        Ok(())
    }

    fn stop(&self) {
        let Ok(mut children) = self.children.lock() else {
            return;
        };
        for child in children.iter_mut().rev() {
            let _ = child.kill();
        }
        for child in children.iter_mut().rev() {
            let _ = child.wait();
        }
        children.clear();
    }
}

fn runtime_binary(resource_dir: &Path, name: &str) -> PathBuf {
    let extension = if cfg!(windows) { ".exe" } else { "" };
    resource_dir.join(format!("{name}{extension}"))
}

fn resolve_toth_binary(resource_dir: &Path) -> Option<PathBuf> {
    let local = runtime_binary(resource_dir, "toth");
    if local.exists() {
        return Some(local);
    }
    let usr_lib = PathBuf::from("/usr/lib/Toth/runtime/toth");
    if usr_lib.exists() {
        return Some(usr_lib);
    }
    if let Ok(exe) = std::env::current_exe() {
        let sibling = exe.with_file_name("toth");
        if sibling.exists() {
            return Some(sibling);
        }
    }
    let usr_bin = PathBuf::from("/usr/bin/toth");
    if usr_bin.exists() {
        return Some(usr_bin);
    }
    None
}

fn spawn_service(
    binary: &Path,
    args: &[&str],
    environment: &[(&str, String)],
    log_path: &Path,
    data_dir: &Path,
) -> io::Result<Child> {
    let log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)?;
    let stderr = log.try_clone()?;
    let mut command = Command::new(binary);
    command
        .args(args)
        .current_dir(data_dir)
        .envs(environment.iter().map(|(key, value)| (*key, value)))
        .stdin(Stdio::null())
        .stdout(Stdio::from(log))
        .stderr(Stdio::from(stderr));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    command.spawn()
}

fn wait_for_port(
    child: &mut Child,
    address: SocketAddr,
    label: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let deadline = Instant::now() + Duration::from_secs(20);
    while Instant::now() < deadline {
        if let Some(status) = child.try_wait()? {
            return Err(format!("{label} service exited before becoming ready: {status}").into());
        }
        if TcpStream::connect_timeout(&address, Duration::from_millis(250)).is_ok() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(100));
    }
    Err(format!("{label} service did not become ready at {address}").into())
}

#[derive(serde::Serialize)]
struct PickedFile {
    name: String,
    path: String,
    size: u64,
    content_base64: String,
}

#[tauri::command]
fn pick_folder_files() -> Result<Vec<PickedFile>, String> {
    let folder = rfd::FileDialog::new()
        .set_title("Select Folder to Import")
        .pick_folder();

    let Some(dir_path) = folder else {
        return Ok(Vec::new());
    };

    let mut result = Vec::new();
    for entry in walkdir::WalkDir::new(&dir_path).into_iter().filter_map(|e| e.ok()) {
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        let supported = matches!(
            ext.as_str(),
            "pdf"
                | "epub"
                | "txt"
                | "text"
                | "html"
                | "htm"
                | "docx"
                | "doc"
                | "md"
                | "markdown"
                | "tex"
                | "latex"
                | "bib"
                | "bibtex"
                | "ris"
                | "json"
                | "csljson"
        );
        if !supported {
            continue;
        }

        let Ok(meta) = fs::metadata(path) else { continue };
        if meta.len() > 256 * 1024 * 1024 {
            continue;
        }

        let Ok(bytes) = fs::read(path) else { continue };
        use base64::Engine;
        let base64_str = base64::engine::general_purpose::STANDARD.encode(&bytes);
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("file")
            .to_string();

        result.push(PickedFile {
            name,
            path: path.to_string_lossy().into_owned(),
            size: meta.len(),
            content_base64: base64_str,
        });
    }

    Ok(result)
}

#[tauri::command]
fn pick_files() -> Result<Vec<PickedFile>, String> {
    let files = rfd::FileDialog::new()
        .set_title("Select Files to Import")
        .add_filter(
            "Academic Documents & References",
            &["pdf", "epub", "docx", "txt", "html", "htm", "md", "bib", "ris", "json"],
        )
        .pick_files();

    let Some(file_paths) = files else {
        return Ok(Vec::new());
    };

    let mut result = Vec::new();
    for path in file_paths {
        let Ok(meta) = fs::metadata(&path) else { continue };
        let Ok(bytes) = fs::read(&path) else { continue };
        use base64::Engine;
        let base64_str = base64::engine::general_purpose::STANDARD.encode(&bytes);
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("file")
            .to_string();

        result.push(PickedFile {
            name,
            path: path.to_string_lossy().into_owned(),
            size: meta.len(),
            content_base64: base64_str,
        });
    }

    Ok(result)
}

fn main() {
    tauri::Builder::default()
        .manage(ProcessState::default())
        .invoke_handler(tauri::generate_handler![pick_folder_files, pick_files])
        .setup(|app| {
            let state = app.state::<ProcessState>();
            let _ = state.start(app.handle());
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building Toth desktop application")
        .run(|app_handle, event| {
            if matches!(event, RunEvent::Exit) {
                if let Some(state) = app_handle.try_state::<ProcessState>() {
                    state.stop();
                }
            }
        });
}
