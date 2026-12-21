use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::Mutex;

use tauri::State;

struct DaemonState {
    daemon: Mutex<Option<Child>>,
    port: Mutex<Option<u16>>,
}

#[tauri::command]
fn start_daemon(state: State<DaemonState>) -> Result<u16, String> {
    let mut port_guard = state.port.lock().map_err(|e| e.to_string())?;
    if let Some(port) = *port_guard {
        return Ok(port);
    }

    // 检查 port 文件（CLI 或上次 GUI 起的 daemon 可能还在跑）
    let port_file = daemon_data_dir().join("port");
    if let Ok(port_str) = std::fs::read_to_string(&port_file) {
        if let Ok(port) = port_str.trim().parse::<u16>() {
            *port_guard = Some(port);
            return Ok(port);
        }
    }

    let mut daemon_guard = state.daemon.lock().map_err(|e| e.to_string())?;
    let exe = find_daemon_exe()?;

    let mut cmd = Command::new(&exe);
    cmd.arg("daemon").arg("start").arg("--port").arg("0");
    // Windows: 隐藏 aibridged 子进程的控制台窗口
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    let child = cmd
        .spawn()
        .map_err(|e| format!("Failed to start daemon: {}", e))?;

    let port_file = daemon_data_dir().join("port");
    for _ in 0..50 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        if let Ok(port_str) = std::fs::read_to_string(&port_file) {
            if let Ok(port) = port_str.trim().parse::<u16>() {
                *port_guard = Some(port);
                *daemon_guard = Some(child);
                return Ok(port);
            }
        }
    }

    Err("Daemon failed to start in 5 seconds".into())
}

#[tauri::command]
fn daemon_port(state: State<DaemonState>) -> Result<Option<u16>, String> {
    // 先查内存状态（GUI 自己 spawn 的）
    {
        let port = state.port.lock().map_err(|e| e.to_string())?;
        if let Some(p) = *port {
            return Ok(Some(p));
        }
    }
    // 再读 port 文件（CLI 或上次 GUI 起的 daemon）
    let port_file = daemon_data_dir().join("port");
    if let Ok(port_str) = std::fs::read_to_string(&port_file) {
        if let Ok(port) = port_str.trim().parse::<u16>() {
            return Ok(Some(port));
        }
    }
    Ok(None)
}

fn find_daemon_exe() -> Result<String, String> {
    let candidates = vec![
        PathBuf::from("aibridge.exe"),
        PathBuf::from("aibridged.exe"),
        PathBuf::from("../aibridge.exe"),
        PathBuf::from("../aibridged.exe"),
        PathBuf::from("../../target/debug/aibridge.exe"),
        PathBuf::from("../../target/debug/aibridged.exe"),
        PathBuf::from("../../target/release/aibridge.exe"),
        PathBuf::from("../../target/release/aibridged.exe"),
    ];

    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let nearby = dir.join("aibridged.exe");
            if nearby.exists() {
                return Ok(nearby.to_string_lossy().to_string());
            }
        }
    }

    for c in &candidates {
        if c.exists() {
            return Ok(c.to_string_lossy().to_string());
        }
    }

    Err("aibridged.exe not found. Build it first: cargo build -p aibridged".into())
}

fn daemon_data_dir() -> PathBuf {
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".aibridged")
}

/// 通用 HTTP 请求（Rust 侧发请求，绕过 WebView 代理）
#[tauri::command]
async fn api_request(
    state: State<'_, DaemonState>,
    path: String,
    method: Option<String>,
    body: Option<serde_json::Value>,
) -> Result<serde_json::Value, String> {
    let port = {
        let port_guard = state.port.lock().map_err(|e| e.to_string())?;
        if let Some(p) = *port_guard {
            p
        } else {
            // 读 port 文件
            let port_file = daemon_data_dir().join("port");
            std::fs::read_to_string(&port_file)
                .ok()
                .and_then(|s| s.trim().parse::<u16>().ok())
                .ok_or("daemon not running")?
        }
    };

    let url = format!("http://127.0.0.1:{}{}", port, path);
    let method: reqwest::Method = method
        .unwrap_or("GET".to_string())
        .parse()
        .unwrap_or(reqwest::Method::GET);

    let client = reqwest::Client::builder()
        .no_proxy()
        .build()
        .map_err(|e| e.to_string())?;

    let mut builder = client.request(method, url);

    if let Some(b) = &body {
        builder = builder.json(b);
    }

    let resp = builder
        .send()
        .await
        .map_err(|e| format!("HTTP error: {}", e))?;

    let status = resp.status();
    let text = resp
        .text()
        .await
        .map_err(|e| format!("read error: {}", e))?;

    if !status.is_success() {
        return Err(format!("HTTP {}: {}", status, text));
    }

    serde_json::from_str(&text).map_err(|e| format!("parse error: {}", e))
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .manage(DaemonState {
            daemon: Mutex::new(None),
            port: Mutex::new(None),
        })
        .invoke_handler(tauri::generate_handler![
            start_daemon,
            daemon_port,
            api_request
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
