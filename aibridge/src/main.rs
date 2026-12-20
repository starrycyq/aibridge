use std::path::PathBuf;

use clap::{Parser, Subcommand};

use aibridge_core::message::ChatMessage;

#[derive(Parser)]
#[command(
    name = "aibridge",
    about = "Unified LLM client — 30+ providers, CLI, daemon, library"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    Chat {
        #[arg(short, long)]
        model: String,
        message: String,
        #[arg(short, long)]
        system: Option<String>,
        #[arg(short, long)]
        temperature: Option<f64>,
        #[arg(short = 'n', long)]
        max_tokens: Option<i32>,
        #[arg(long)]
        stream: bool,
        #[arg(short, long)]
        json: bool,
        /// 跳过 daemon，直连 provider（需要环境变量里有 API key）
        #[arg(long)]
        direct: bool,
    },
    Stream {
        #[arg(short, long)]
        model: String,
        message: String,
        #[arg(short, long)]
        system: Option<String>,
        /// 跳过 daemon，直连 provider
        #[arg(long)]
        direct: bool,
    },
    Providers,
    Transcribe {
        #[arg(short, long)]
        model: String,
        #[arg(short, long)]
        file: PathBuf,
        #[arg(short, long)]
        language: Option<String>,
    },
    /// 语音转写（URL 方式，paraformer-v2 等需要公网 URL 的模型）
    TranscribeUrl {
        #[arg(short, long)]
        model: String,
        /// 音频文件的公网 URL
        url: String,
    },
    /// 语音合成（文本 → 音频，sambert 系列 WebSocket）
    Tts {
        #[arg(short, long)]
        model: String,
        /// 要合成的文本
        text: String,
        /// 音色（默认 longanhuan_v3.1）
        #[arg(long)]
        voice: Option<String>,
        /// 音频格式（默认 wav）
        #[arg(long)]
        format: Option<String>,
        /// 保存路径
        #[arg(long)]
        save: Option<PathBuf>,
    },
    Image {
        #[command(subcommand)]
        action: ImageAction,
    },
    Video {
        #[command(subcommand)]
        action: VideoAction,
    },
    Serve {
        #[arg(short, long, default_value = "8080")]
        port: u16,
    },
    Daemon {
        #[command(subcommand)]
        action: DaemonAction,
    },
    Key {
        #[command(subcommand)]
        action: KeyAction,
    },
    /// 给 agent/流水线一行命令交付全部上下文：daemon 地址、已配 provider、调用示例
    Ctx {
        /// 输出可 source 的 shell 片段（export AIBRIDGE_*）
        #[arg(long)]
        shell: bool,
    },
}

#[derive(Subcommand)]
enum DaemonAction {
    Start {
        #[arg(short, long, default_value = "0")]
        port: u16,
        #[arg(short, long)]
        data_dir: Option<PathBuf>,
    },
    Status,
    Stop,
    /// 安装开机自启：在启动文件夹放一个 bat（daemon 常驻，不用每次手动起）
    Install {
        /// aibridge.exe 的绝对路径
        #[arg(long)]
        exe: PathBuf,
    },
    /// 移除开机自启
    Uninstall,
}

#[derive(Subcommand)]
enum ImageAction {
    /// 文生图 / 图生图（同步返回 URL，--save 下载到本地）
    Generate {
        #[arg(short, long)]
        model: String,
        prompt: String,
        #[arg(long)]
        size: Option<String>,
        /// 输入图 URL（图生图；modelscope 编辑模型需要）
        #[arg(long)]
        image_url: Option<String>,
        /// 保存路径（默认当前目录，文件名取 URL 末段）
        #[arg(long)]
        save: Option<PathBuf>,
    },
}

#[derive(Subcommand)]
enum VideoAction {
    /// 文生视频（异步：提交 → 轮询 → --save 下载）
    Generate {
        #[arg(short, long)]
        model: String,
        prompt: String,
        /// 生成模式（agnes: text=文生视频）
        #[arg(long)]
        mode: Option<String>,
        /// 尺寸（agnes 3.0-preview 需 1080P；2.5-flash 不需要）
        #[arg(long)]
        size: Option<String>,
        /// 保存路径（默认当前目录，文件名取 URL 末段）
        #[arg(long)]
        save: Option<PathBuf>,
        /// 轮询间隔秒数
        #[arg(long, default_value = "5")]
        interval: u64,
        /// 最长等待分钟数
        #[arg(long, default_value = "10")]
        timeout: u64,
    },
}

#[derive(Subcommand)]
enum KeyAction {
    Set {
        provider: String,
        key: String,
        #[arg(short, long)]
        base_url: Option<String>,
        #[arg(short, long)]
        daemon: Option<u16>,
    },
    List {
        #[arg(short, long)]
        daemon: Option<u16>,
    },
    Guide,
}

fn default_data_dir() -> PathBuf {
    let home = std::env::var("HOME")
        .or_else(|_| std::env::var("USERPROFILE"))
        .unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join(".aibridged")
}

fn daemon_url(port: u16) -> String {
    format!("http://127.0.0.1:{}", port)
}

fn find_daemon_port() -> Option<u16> {
    let port_file = default_data_dir().join("port");
    std::fs::read_to_string(&port_file)
        .ok()?
        .trim()
        .parse()
        .ok()
}

/// Windows 启动文件夹（开机自启位）
fn startup_dir() -> PathBuf {
    let appdata = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    PathBuf::from(appdata).join("Microsoft\\Windows\\Start Menu\\Programs\\Startup")
}

/// 安装开机自启：启动文件夹放一个 bat，daemon 常驻
fn install_autostart(exe: &PathBuf) {
    let dir = startup_dir();
    std::fs::create_dir_all(&dir).ok();
    let bat = dir.join("aibridge-daemon.bat");
    let content = format!("@echo off\nstart \"\" \"{}\" daemon start\n", exe.display());
    std::fs::write(&bat, content).expect("write autostart bat");
    println!("installed: {}", bat.display());
    println!("daemon 将在开机时自动启动（无需每次手动起）");
}

fn uninstall_autostart() {
    let bat = startup_dir().join("aibridge-daemon.bat");
    if bat.exists() {
        std::fs::remove_file(&bat).ok();
        println!("removed: {}", bat.display());
    } else {
        println!("not installed");
    }
}

/// 下载 URL 到本地文件
async fn download_to(url: &str, path: &PathBuf) -> anyhow::Result<()> {
    let client = reqwest::Client::new();
    let resp = client.get(url).send().await?;
    let bytes = resp.bytes().await?;
    std::fs::write(path, &bytes)?;
    Ok(())
}

/// CLI 默认走 daemon：key 在 keys.json 里，代码/agent 不需要碰 key。
/// --direct 时直连 provider（需要环境变量里有 API key），跳过 daemon 检查。
fn build_client(direct: bool) -> aibridge_core::Client {
    if direct {
        aibridge_core::Client::new()
    } else {
        aibridge_core::Client::builder().auto_daemon().build()
    }
}

/// 确认 daemon 可用：Daemon 模式做健康检查；没发现 daemon 则给出可执行的提示。
/// 仅在未传 --direct 时调用（--direct 表示用户明确要直连，不检查）。
async fn check_daemon(client: &aibridge_core::Client) -> Result<(), String> {
    match client.mode() {
        aibridge_core::ClientMode::Daemon { base_url } => {
            let hc = reqwest::Client::builder()
                .no_proxy()
                .build()
                .map_err(|e| format!("health check client failed: {}", e))?;
            match hc
                .get(format!("{}/health", base_url))
                .timeout(std::time::Duration::from_secs(2))
                .send()
                .await
            {
                Ok(resp) if resp.status().is_success() => Ok(()),
                _ => Err(format!(
                    "daemon discovered at {} but not responding. Run `aibridge daemon start` first.",
                    base_url
                )),
            }
        }
        aibridge_core::ClientMode::Direct => Err(
            "no daemon discovered. Start it with `aibridge daemon start`, or pass --direct with the provider API key in your environment.".into(),
        ),
    }
}

/// ctx 命令的上下文结构（JSON 输出用）
#[derive(serde::Serialize)]
struct CtxInfo {
    daemon_running: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    daemon_url: Option<String>,
    providers: Vec<CtxProvider>,
    #[serde(skip_serializing_if = "Option::is_none")]
    default_model: Option<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    cli_example: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    http_endpoint: Option<String>,
}

#[derive(serde::Serialize)]
struct CtxProvider {
    provider: String,
    masked_key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    base_url: Option<String>,
    default_model: String,
}

/// 从（provider, 脱敏 key, base_url）三元组构建 ctx 信息——纯函数，可单测
fn ctx_from_keys(keys: &[(String, String, Option<String>)]) -> CtxInfo {
    let providers: Vec<CtxProvider> = keys
        .iter()
        .map(|(p, masked, base_url)| CtxProvider {
            provider: p.clone(),
            masked_key: masked.clone(),
            base_url: base_url.clone(),
            default_model: aibridge_core::providers::default_model(p).to_string(),
        })
        .collect();

    CtxInfo {
        daemon_running: false,
        daemon_url: None,
        providers,
        default_model: None,
        cli_example: String::new(),
        http_endpoint: None,
    }
}

/// 组装 ctx：daemon 在跑就拉它的 keys（脱敏），否则回退读本地 keys.json
async fn build_context() -> CtxInfo {
    if let Some(ep) = aibridge_core::DaemonEndpoint::discover() {
        let http = reqwest::Client::builder()
            .no_proxy()
            .build()
            .unwrap_or_default();
        let url = ep.base_url.clone();
        if let Ok(resp) = http
            .get(format!("{}/health", url))
            .timeout(std::time::Duration::from_secs(2))
            .send()
            .await
        {
            if resp.status().is_success() {
                let mut keys: Vec<(String, String, Option<String>)> = Vec::new();
                if let Ok(resp) = http
                    .get(format!("{}/keys", url))
                    .timeout(std::time::Duration::from_secs(2))
                    .send()
                    .await
                {
                    if let Ok(body) = resp.json::<serde_json::Value>().await {
                        if let Some(map) = body.get("keys").and_then(|k| k.as_object()) {
                            for (p, v) in map {
                                // daemon 的 /keys 返回 {"provider": "脱敏字符串"}，值是字符串
                                keys.push((
                                    p.clone(),
                                    v.as_str().unwrap_or("****").to_string(),
                                    None,
                                ));
                            }
                        }
                    }
                }
                let mut info = ctx_from_keys(&keys);
                info.daemon_running = true;
                info.daemon_url = Some(url.clone());
                if let Some(first) = info.providers.first() {
                    info.default_model =
                        Some(format!("{}:{}", first.provider, first.default_model));
                    info.cli_example = format!(
                        "aibridge chat -m {}:{} \"问题\"",
                        first.provider, first.default_model
                    );
                    info.http_endpoint = Some(format!("POST {}/v1/chat/completions", url));
                }
                return info;
            }
        }
    }

    // daemon 不在：回退读本地 keys.json，至少让用户看到配了什么
    let dd = default_data_dir();
    let ks = aibridged::key_store::KeyStore::new(&dd.to_string_lossy());
    let keys: Vec<(String, String, Option<String>)> = ks
        .list_masked()
        .into_iter()
        .map(|(p, masked)| {
            let base_url = ks.get(&p).and_then(|c| c.base_url.clone());
            (p, masked, base_url)
        })
        .collect();
    ctx_from_keys(&keys)
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .init();

    let cli = Cli::parse();

    match cli.command {
        Commands::Chat {
            model,
            message,
            system,
            temperature,
            max_tokens,
            stream,
            json,
            direct,
        } => {
            let client = build_client(direct);
            if !direct {
                if let Err(msg) = check_daemon(&client).await {
                    eprintln!("{}", msg);
                    std::process::exit(1);
                }
            }
            let mut messages = Vec::new();
            if let Some(sys) = system {
                messages.push(ChatMessage::system(&sys));
            }
            messages.push(ChatMessage::user(&message));

            if stream {
                let mut s = client
                    .chat_completions_create_stream(
                        &model,
                        messages,
                        None,
                        temperature,
                        max_tokens,
                        None,
                    )
                    .await?;
                use futures::StreamExt;
                while let Some(chunk) = s.next().await {
                    match chunk {
                        Ok(chunk) => {
                            for choice in chunk.choices {
                                if let Some(content) = choice.delta.content {
                                    print!("{}", content);
                                }
                            }
                        }
                        Err(e) => eprintln!("\nError: {}", e),
                    }
                }
                println!();
            } else {
                let response = client
                    .chat_completions_create(&model, messages, None, temperature, max_tokens, None)
                    .await?;
                if json {
                    println!("{}", serde_json::to_string_pretty(&response)?);
                } else if let Some(choice) = response.choices.first() {
                    if let Some(content) = &choice.message.content {
                        println!("{}", content);
                    }
                    if let Some(usage) = &response.usage {
                        eprintln!(
                            "\n--- Tokens: {} prompt, {} completion, {} total ---",
                            usage.prompt_tokens.unwrap_or(0),
                            usage.completion_tokens.unwrap_or(0),
                            usage.total_tokens.unwrap_or(0)
                        );
                    }
                }
            }
        }

        Commands::Stream {
            model,
            message,
            system,
            direct,
        } => {
            let client = build_client(direct);
            if !direct {
                if let Err(msg) = check_daemon(&client).await {
                    eprintln!("{}", msg);
                    std::process::exit(1);
                }
            }
            let mut messages = Vec::new();
            if let Some(sys) = system {
                messages.push(ChatMessage::system(&sys));
            }
            messages.push(ChatMessage::user(&message));
            let mut s = client
                .chat_completions_create_stream(&model, messages, None, None, None, None)
                .await?;
            use futures::StreamExt;
            while let Some(chunk) = s.next().await {
                match chunk {
                    Ok(chunk) => {
                        for choice in chunk.choices {
                            if let Some(content) = choice.delta.content {
                                print!("{}", content);
                            }
                        }
                    }
                    Err(e) => eprintln!("\nError: {}", e),
                }
            }
            println!();
        }

        Commands::Providers => {
            println!("Supported providers (30+):");
            println!("{:<20} {:<30} {}", "Provider", "Env Variable", "Type");
            println!("{:-<20} {:-<30} {:-<10}", "", "", "");
            for (key, env_var) in aibridge_core::providers::PROVIDER_ENV_MAP {
                let provider_type = if *env_var == "AWS_ACCESS_KEY_ID" {
                    "native"
                } else if ["anthropic", "gemini", "cohere", "mistral", "deepgram"].contains(key) {
                    "native"
                } else {
                    "openai-compat"
                };
                let env_display = if env_var.is_empty() {
                    "(none)"
                } else {
                    env_var
                };
                println!("{:<20} {:<30} {}", key, env_display, provider_type);
            }
        }

        Commands::Transcribe {
            model,
            file,
            language,
        } => {
            let client = aibridge_core::Client::new();
            let audio_data = tokio::fs::read(&file).await?;
            let filename = file.file_name().and_then(|s| s.to_str());
            let result = client
                .transcriptions_create(
                    &model,
                    audio_data,
                    filename,
                    language.as_deref(),
                    None,
                    None,
                    None,
                )
                .await?;
            println!("{}", result.text);
            if let Some(confidence) = result.confidence {
                eprintln!("Confidence: {:.2}", confidence);
            }
        }

        Commands::TranscribeUrl { model, url } => {
            let client = build_client(false);
            if let Err(msg) = check_daemon(&client).await {
                eprintln!("{}", msg);
                std::process::exit(1);
            }
            let result = client.transcribe_url(&model, &url).await?;
            println!("{}", result.text);
        }

        Commands::Tts {
            model,
            text,
            voice,
            format,
            save,
        } => {
            let client = build_client(false);
            if let Err(msg) = check_daemon(&client).await {
                eprintln!("{}", msg);
                std::process::exit(1);
            }
            let result = client
                .tts_create(&model, &text, voice.as_deref(), format.as_deref())
                .await?;
            if let Some(data) = &result.audio_data {
                if let Some(path) = save {
                    std::fs::write(&path, data)?;
                    println!("saved: {} ({} bytes)", path.display(), data.len());
                } else {
                    // 保存到当前目录
                    let filename = format!(
                        "{}.{}",
                        "output",
                        format.unwrap_or_else(|| "wav".to_string())
                    );
                    std::fs::write(&filename, data)?;
                    println!("saved: {} ({} bytes)", filename, data.len());
                }
            } else if let Some(url) = &result.url {
                println!("{}", url);
            }
        }

        Commands::Serve { port } => {
            println!("aibridge proxy on http://0.0.0.0:{}", port);
            let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{}", port)).await?;
            loop {
                let (stream, addr) = listener.accept().await?;
                tracing::info!("Connection from {}", addr);
                tokio::spawn(async move {
                    use tokio::io::{AsyncReadExt, AsyncWriteExt};
                    let mut stream = stream;
                    let mut buf = vec![0u8; 8192];
                    if stream.read(&mut buf).await.is_err() {
                        return;
                    }
                    let request = String::from_utf8_lossy(&buf);
                    if request.starts_with("POST /v1/chat/completions") {
                        if let Some(body) = request.split("\r\n\r\n").nth(1) {
                            if let Ok(completion_req) = serde_json::from_str::<serde_json::Value>(
                                body.trim_end_matches(char::from(0)),
                            ) {
                                let model = completion_req
                                    .get("model")
                                    .and_then(|m| m.as_str())
                                    .unwrap_or("openai:gpt-4o");
                                let messages: Vec<ChatMessage> = completion_req
                                    .get("messages")
                                    .and_then(|m| serde_json::from_value(m.clone()).ok())
                                    .unwrap_or_default();
                                let stream_req = completion_req
                                    .get("stream")
                                    .and_then(|s| s.as_bool())
                                    .unwrap_or(false);
                                let client = aibridge_core::Client::new();
                                if stream_req {
                                    let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n").await;
                                    if let Ok(mut s) = client
                                        .chat_completions_create_stream(
                                            model, messages, None, None, None, None,
                                        )
                                        .await
                                    {
                                        use futures::StreamExt;
                                        while let Some(chunk) = s.next().await {
                                            if let Ok(chunk) = chunk {
                                                let line = format!(
                                                    "data: {}\n\n",
                                                    serde_json::to_string(&chunk)
                                                        .unwrap_or_default()
                                                );
                                                let _ = stream.write_all(line.as_bytes()).await;
                                            }
                                        }
                                        let _ = stream.write_all(b"data: [DONE]\n\n").await;
                                    }
                                } else {
                                    match client
                                        .chat_completions_create(
                                            model, messages, None, None, None, None,
                                        )
                                        .await
                                    {
                                        Ok(response) => {
                                            let body = serde_json::to_string(&response)
                                                .unwrap_or_default();
                                            let _ = stream.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}", body.len(), body).as_bytes()).await;
                                        }
                                        Err(e) => {
                                            let error = format!(r#"{{"error":"{}"}}"#, e);
                                            let _ = stream.write_all(format!("HTTP/1.1 500 Internal Server Error\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}", error.len(), error).as_bytes()).await;
                                        }
                                    }
                                }
                                return;
                            }
                        }
                    }
                    let _ = stream.write_all(b"HTTP/1.1 400 Bad Request\r\nContent-Type: application/json\r\n\r\n{\"error\":\"expected POST /v1/chat/completions\"}").await;
                });
            }
        }

        Commands::Daemon { action } => match action {
            DaemonAction::Start { port, data_dir } => {
                let dd = data_dir.unwrap_or_else(default_data_dir);
                std::fs::create_dir_all(&dd)?;
                let key_store = std::sync::Arc::new(tokio::sync::Mutex::new(
                    aibridged::key_store::KeyStore::new(&dd.to_string_lossy()),
                ));
                let sessions = std::sync::Arc::new(tokio::sync::Mutex::new(
                    aibridged::session::SessionManager::new(&dd.to_string_lossy()),
                ));
                let daemon = aibridged::server::Daemon::new(key_store, sessions, dd);
                daemon.run(port).await?;
            }
            DaemonAction::Status => match find_daemon_port() {
                Some(port) => {
                    let client = reqwest::Client::new();
                    match client
                        .get(&format!("{}/health", daemon_url(port)))
                        .timeout(std::time::Duration::from_secs(3))
                        .send()
                        .await
                    {
                        Ok(resp) => {
                            let body: serde_json::Value = resp.json().await.unwrap_or_default();
                            println!(
                                "Daemon running: {}",
                                serde_json::to_string_pretty(&body).unwrap_or_default()
                            );
                        }
                        Err(e) => println!("Daemon not responding: {}", e),
                    }
                }
                None => println!("Daemon not running"),
            },
            DaemonAction::Stop => match find_daemon_port() {
                Some(port) => {
                    let client = reqwest::Client::new();
                    match client
                        .post(&format!("{}/stop", daemon_url(port)))
                        .timeout(std::time::Duration::from_secs(5))
                        .send()
                        .await
                    {
                        Ok(_) => println!("Daemon stopped"),
                        Err(e) => eprintln!("Failed: {}", e),
                    }
                    let _ = std::fs::remove_file(default_data_dir().join("port"));
                }
                None => println!("Daemon not running"),
            },
            DaemonAction::Install { exe } => {
                install_autostart(&exe);
            }
            DaemonAction::Uninstall => {
                uninstall_autostart();
            }
        },

        Commands::Image { action } => match action {
            ImageAction::Generate {
                model,
                prompt,
                size,
                image_url,
                save,
            } => {
                let client = build_client(false);
                if let Err(msg) = check_daemon(&client).await {
                    eprintln!("{}", msg);
                    std::process::exit(1);
                }
                let extra = image_url.map(|u| serde_json::json!({ "image_url": [u] }));
                let result = client
                    .images_generations_create(&model, &prompt, size.as_deref(), None, extra)
                    .await?;
                match (&result.url, &result.b64_json, save) {
                    (Some(url), _, Some(path)) => {
                        download_to(url, &path).await?;
                        println!("saved: {}", path.display());
                    }
                    (Some(url), _, None) => println!("{}", url),
                    (_, Some(b64), Some(path)) => {
                        use base64::Engine;
                        let bytes = base64::engine::general_purpose::STANDARD.decode(b64)?;
                        std::fs::write(&path, &bytes)?;
                        println!("saved: {}", path.display());
                    }
                    (_, Some(_), None) => println!("<b64 data>"),
                    _ => eprintln!("no url and no b64 in response"),
                }
            }
        },

        Commands::Video { action } => match action {
            VideoAction::Generate {
                model,
                prompt,
                mode,
                size,
                save,
                interval,
                timeout,
            } => {
                let client = build_client(false);
                if let Err(msg) = check_daemon(&client).await {
                    eprintln!("{}", msg);
                    std::process::exit(1);
                }
                let mode = mode.unwrap_or_else(|| "text".to_string());
                let (video_provider, _) = model.split_once(':').unwrap_or((&model, ""));
                let result = client
                    .videos_create(&model, &prompt, Some(&mode), None, size.as_deref(), None)
                    .await?;
                let video_id = result
                    .video_id
                    .clone()
                    .ok_or_else(|| anyhow::anyhow!("video submit returned no video id"))?;

                let deadline =
                    std::time::Instant::now() + std::time::Duration::from_secs(timeout * 60);
                loop {
                    let poll = client.videos_get(video_provider, &video_id, None).await?;
                    let st = poll.status.clone().unwrap_or_default();
                    if st == "succeeded" {
                        if let Some(url) = poll.url {
                            if let Some(path) = save {
                                download_to(&url, &path).await?;
                                println!("saved: {}", path.display());
                            } else {
                                println!("{}", url);
                            }
                            break;
                        }
                        // succeeded 但无 url：继续等一回合兑底
                    } else if st == "failed" {
                        eprintln!("video generation failed");
                        std::process::exit(1);
                    }
                    if std::time::Instant::now() >= deadline {
                        eprintln!("timeout waiting for video (video_id: {})", video_id);
                        std::process::exit(1);
                    }
                    tokio::time::sleep(std::time::Duration::from_secs(interval)).await;
                }
            }
        },

        Commands::Key { action } => match action {
            KeyAction::Set {
                provider,
                key,
                base_url,
                daemon,
            } => {
                if let Some(port) = daemon.or_else(find_daemon_port) {
                    let client = reqwest::Client::new();
                    let mut payload = serde_json::json!({"provider": provider, "key": key});
                    if let Some(url) = base_url {
                        payload["base_url"] = serde_json::json!(url);
                    }
                    match client
                        .post(&format!("{}/keys", daemon_url(port)))
                        .json(&payload)
                        .send()
                        .await
                    {
                        Ok(_) => println!("Key set for '{}' via daemon", provider),
                        Err(e) => eprintln!("Failed: {}", e),
                    }
                } else {
                    let dd = default_data_dir();
                    std::fs::create_dir_all(&dd)?;
                    let mut ks = aibridged::key_store::KeyStore::new(&dd.to_string_lossy());
                    ks.set(&provider, &key, base_url.as_deref());
                    println!("Key set for '{}' (local)", provider);
                }
            }
            KeyAction::Guide => {
                println!("API Key Acquisition Guide");
                println!("========================\n");
                println!("{:<20} {:<50}", "Provider", "URL");
                println!("{:-<20} {:-<50}", "", "");
                let guides = vec![
                    ("openai", "https://platform.openai.com/api-keys"),
                    ("anthropic", "https://console.anthropic.com/keys"),
                    ("deepseek", "https://platform.deepseek.com/api_keys"),
                    ("gemini", "https://aistudio.google.com/app/apikey"),
                    ("groq", "https://console.groq.com/keys"),
                    ("cohere", "https://dashboard.cohere.com/api-keys"),
                    ("mistral", "https://console.mistral.ai/api-keys/"),
                    ("together", "https://api.together.ai/settings/api-keys"),
                    ("openrouter", "https://openrouter.ai/keys"),
                    ("zhipu", "https://open.bigmodel.cn/usercenter/apikeys"),
                    ("tongyi", "https://dashscope.aliyun.com/"),
                    ("deepgram", "https://console.deepgram.com/"),
                    ("huggingface", "https://huggingface.co/settings/tokens"),
                    ("azure", "https://portal.azure.com/"),
                    ("aws-bedrock", "https://aws.amazon.com/bedrock/"),
                    ("perplexity", "https://www.perplexity.ai/settings/api"),
                ];
                for (provider, url) in guides {
                    println!("{:<20} {:<50}", provider, url);
                }
                println!("\nSet a key: aibridge key set <provider> <key>");
            }
            KeyAction::List { daemon } => {
                if let Some(port) = daemon.or_else(find_daemon_port) {
                    let client = reqwest::Client::new();
                    match client
                        .get(&format!("{}/keys", daemon_url(port)))
                        .timeout(std::time::Duration::from_secs(3))
                        .send()
                        .await
                    {
                        Ok(resp) => {
                            let body: serde_json::Value = resp.json().await.unwrap_or_default();
                            if let Some(keys) = body["keys"].as_object() {
                                for (p, k) in keys {
                                    println!("  {}: {}", p, k.as_str().unwrap_or("****"));
                                }
                            }
                        }
                        Err(e) => eprintln!("Failed: {}", e),
                    }
                } else {
                    let ks =
                        aibridged::key_store::KeyStore::new(&default_data_dir().to_string_lossy());
                    let keys = ks.list_masked();
                    if keys.is_empty() {
                        println!("No keys configured.");
                    } else {
                        println!("Configured API keys:");
                        for (provider, masked) in &keys {
                            println!("  {}: {}", provider, masked);
                        }
                    }
                }
            }
        },

        Commands::Ctx { shell } => {
            let info = build_context().await;
            if shell {
                // 可直接 source 的环境片段：agent/流水线一行拿全上下文
                if info.providers.is_empty() && !info.daemon_running {
                    println!("# aibridge: no daemon running and no keys configured");
                }
                if let Some(url) = &info.daemon_url {
                    println!(
                        "export AIBRIDGE_DAEMON_URL=\"{}\"",
                        url.replace('"', "\\\"")
                    );
                }
                if !info.providers.is_empty() {
                    let names: Vec<&str> =
                        info.providers.iter().map(|p| p.provider.as_str()).collect();
                    println!("export AIBRIDGE_PROVIDERS=\"{}\"", names.join(" "));
                }
                if let Some(dm) = &info.default_model {
                    println!(
                        "export AIBRIDGE_DEFAULT_MODEL=\"{}\"",
                        dm.replace('"', "\\\"")
                    );
                }
            } else {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&info).unwrap_or_default()
                );
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ctx_from_keys_maps_provider_fields() {
        let keys = vec![
            (
                "agnes".to_string(),
                "agnes...flash".to_string(),
                Some("https://apihub.agnes-ai.com/v1".to_string()),
            ),
            ("openai".to_string(), "sk-abcd...wxyz".to_string(), None),
        ];
        let info = ctx_from_keys(&keys);

        assert_eq!(info.providers.len(), 2);
        let agnes = &info.providers[0];
        assert_eq!(agnes.provider, "agnes");
        assert_eq!(agnes.masked_key, "agnes...flash");
        assert_eq!(
            agnes.base_url.as_deref(),
            Some("https://apihub.agnes-ai.com/v1")
        );
        assert_eq!(agnes.default_model, "agnes-2.5-flash");

        let openai = &info.providers[1];
        assert_eq!(openai.provider, "openai");
        assert_eq!(openai.base_url, None);
        assert_eq!(openai.default_model, "gpt-4o");
    }

    #[test]
    fn test_ctx_from_keys_empty() {
        let info = ctx_from_keys(&[]);
        assert!(info.providers.is_empty());
        assert!(!info.daemon_running);
        assert!(info.daemon_url.is_none());
        assert!(info.default_model.is_none());
        assert!(info.cli_example.is_empty());
    }

    #[test]
    fn test_ctx_json_serialization() {
        let keys = vec![("deepseek".to_string(), "ds...chat".to_string(), None)];
        let info = ctx_from_keys(&keys);
        let json = serde_json::to_string(&info).unwrap();
        assert!(json.contains("deepseek"));
        assert!(json.contains("deepseek-chat"));
        // base_url 为 None 时不应出现在 JSON 里
        assert!(!json.contains("base_url"));
    }
}
