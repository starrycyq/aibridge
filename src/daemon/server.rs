use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{delete, get, post},
    Json, Router,
};
use futures::StreamExt;
use serde::Deserialize;
use serde_json::json;
use tokio::sync::Mutex;
use tower_http::{cors::CorsLayer, trace::TraceLayer};

use crate::client::Client;
use crate::message::{ChatMessage, Tool, ToolCall};
use crate::provider::{ImageProvider, ProviderConfig, ProviderFactory, VideoProvider};
use crate::providers;

use crate::daemon::audit::{AuditEntry, AuditLog};
use crate::daemon::fallback::FallbackManager;
use crate::daemon::key_store::KeyStore;
use crate::daemon::session::SessionManager;
use crate::daemon::usage::UsageTracker;

/// 应用共享状态
#[derive(Clone)]
pub struct AppState {
    pub key_store: Arc<Mutex<KeyStore>>,
    pub sessions: Arc<Mutex<SessionManager>>,
    pub usage: Arc<UsageTracker>,
    pub audit: Arc<AuditLog>,
    pub fallback: Arc<Mutex<FallbackManager>>,
}

pub struct Daemon {
    state: AppState,
    data_dir: PathBuf,
}

impl Daemon {
    pub fn new(
        key_store: Arc<Mutex<KeyStore>>,
        sessions: Arc<Mutex<SessionManager>>,
        data_dir: PathBuf,
    ) -> Self {
        let usage = Arc::new(UsageTracker::new(&data_dir));
        let audit = Arc::new(AuditLog::new(&data_dir));
        let fallback = Arc::new(Mutex::new(FallbackManager::new(&data_dir)));
        Self {
            state: AppState {
                key_store,
                sessions,
                usage,
                audit,
                fallback,
            },
            data_dir,
        }
    }

    pub async fn run(self, port: u16) -> anyhow::Result<()> {
        let bind_addr = if port == 0 {
            "127.0.0.1:0".to_string()
        } else {
            format!("127.0.0.1:{}", port)
        };
        let listener = tokio::net::TcpListener::bind(&bind_addr).await?;
        let actual_port = listener.local_addr()?.port();

        let port_file = self.data_dir.join("port");
        tokio::fs::write(&port_file, actual_port.to_string()).await?;
        tracing::info!("aibridged listening on 127.0.0.1:{}", actual_port);

        let app = build_router(self.state.clone());
        axum::serve(listener, app)
            .with_graceful_shutdown(shutdown_signal())
            .await?;
        Ok(())
    }
}

fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/health", get(handle_health))
        .route("/v1/models", get(handle_v1_models))
        .route("/v1/chat/completions", post(handle_v1_chat))
        .route("/v1/images/generations", post(handle_v1_images))
        .route("/v1/videos", post(handle_v1_videos))
        .route("/v1/videos/:provider/:id", get(handle_v1_video_get))
        .route("/v1/transcriptions", post(handle_v1_transcriptions))
        .route("/v1/audio/speech", post(handle_v1_tts))
        .route("/providers", get(handle_providers))
        .route("/keys", post(handle_set_key).get(handle_list_keys))
        .route(
            "/keys/:provider/models",
            post(handle_add_model).delete(handle_remove_model),
        )
        .route(
            "/sessions",
            get(handle_list_sessions).delete(handle_clear_session),
        )
        .route(
            "/sessions/:id",
            get(handle_get_session).delete(handle_delete_session),
        )
        .route("/capture", get(handle_capture))
        .route("/stop", post(handle_stop))
        // P2 新增：用量统计 / 审计日志 / fallback 配置
        .route("/usage", get(handle_usage).delete(handle_usage_reset))
        .route("/audit", get(handle_audit))
        .route(
            "/fallback",
            get(handle_fallback_list).post(handle_fallback_set),
        )
        .route("/fallback/:provider", delete(handle_fallback_delete))
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        let _ = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .map(|mut s| s.recv());
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("shutdown signal received");
}

// ==================== Handlers ====================

async fn handle_health() -> Json<serde_json::Value> {
    Json(json!({"ok": true, "version": "0.2.0"}))
}

async fn handle_stop() -> Json<serde_json::Value> {
    // 触发 graceful shutdown
    tokio::spawn(async {
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        std::process::exit(0);
    });
    Json(json!({"ok": true}))
}

async fn handle_v1_models(State(state): State<AppState>) -> Json<serde_json::Value> {
    let ks = state.key_store.lock().await;
    let mut data = Vec::new();
    for (provider, _) in providers::PROVIDER_ENV_MAP {
        if ks.get(provider).is_some() {
            data.push(json!({
                "id": format!("{}:*", provider),
                "object": "model",
                "provider": provider,
            }));
        }
    }
    // 如果没有任何配置的 key，返回所有 provider（开发友好）
    if data.is_empty() {
        for (provider, _) in providers::PROVIDER_ENV_MAP {
            data.push(json!({
                "id": format!("{}:*", provider),
                "object": "model",
                "provider": provider,
            }));
        }
    }
    drop(ks);
    Json(json!({"object": "list", "data": data}))
}

async fn handle_providers(State(state): State<AppState>) -> Json<serde_json::Value> {
    let ks = state.key_store.lock().await;
    let mut list = Vec::new();
    let known: std::collections::HashSet<String> = providers::PROVIDER_ENV_MAP
        .iter()
        .map(|(k, _)| k.to_string())
        .collect();
    for (key, env_var) in providers::PROVIDER_ENV_MAP {
        let configured =
            ks.get(key).is_some() || (!env_var.is_empty() && std::env::var(env_var).is_ok());
        list.push(json!({
            "id": key,
            "env_var": env_var,
            "configured": configured,
        }));
    }
    // 自定义 provider（keys.json 里不在注册表里的）
    for (id, _kc) in ks.list() {
        if !known.contains(id.as_str()) {
            list.push(json!({
                "id": id,
                "env_var": "",
                "configured": true,
                "custom": true,
                "base_url": _kc.base_url,
            }));
        }
    }
    drop(ks);
    Json(json!({"ok": true, "providers": list}))
}

#[derive(Deserialize)]
struct SetKeyRequest {
    provider: String,
    key: String,
    base_url: Option<String>,
}

async fn handle_set_key(
    State(state): State<AppState>,
    Json(req): Json<SetKeyRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    if req.provider.is_empty() || req.key.is_empty() {
        return Err((StatusCode::BAD_REQUEST, "provider and key required".into()));
    }
    let mut ks = state.key_store.lock().await;
    ks.set(&req.provider, &req.key, req.base_url.as_deref());
    drop(ks);
    Ok(Json(json!({"ok": true, "provider": req.provider})))
}

async fn handle_list_keys(State(state): State<AppState>) -> Json<serde_json::Value> {
    let ks = state.key_store.lock().await;
    let mut result = serde_json::Map::new();
    for (id, cfg) in ks.list() {
        let masked = if cfg.api_key.len() > 8 {
            format!(
                "{}...{}",
                &cfg.api_key[..6],
                &cfg.api_key[cfg.api_key.len() - 4..]
            )
        } else {
            "****".into()
        };
        result.insert(
            id.clone(),
            json!({
                "key": masked,
                "base_url": cfg.base_url,
                "models": cfg.models,
            }),
        );
    }
    drop(ks);
    Json(json!({"ok": true, "keys": result}))
}

#[derive(Deserialize)]
struct ModelRequest {
    name: String,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    kind: Option<String>,
}

async fn handle_add_model(
    State(state): State<AppState>,
    Path(provider): Path<String>,
    Json(req): Json<ModelRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let mut ks = state.key_store.lock().await;
    ks.add_model(
        &provider,
        crate::daemon::key_store::ModelConfig {
            name: req.name,
            url: req.url,
            kind: req.kind,
        },
    );
    drop(ks);
    Ok(Json(json!({"ok": true})))
}

async fn handle_remove_model(
    State(state): State<AppState>,
    Path((provider, name)): Path<(String, String)>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let mut ks = state.key_store.lock().await;
    ks.remove_model(&provider, &name);
    drop(ks);
    Ok(Json(json!({"ok": true})))
}

async fn handle_list_sessions(State(state): State<AppState>) -> Json<serde_json::Value> {
    let sess = state.sessions.lock().await;
    let list = sess.list();
    drop(sess);
    Json(json!({"ok": true, "sessions": list}))
}

#[derive(Deserialize)]
struct ClearSessionRequest {
    id: Option<String>,
}

async fn handle_clear_session(
    State(state): State<AppState>,
    Query(req): Query<ClearSessionRequest>,
) -> Json<serde_json::Value> {
    let id = req.id.unwrap_or_else(|| "default".into());
    let sess = state.sessions.lock().await;
    sess.remove(&id);
    drop(sess);
    Json(json!({"ok": true}))
}

async fn handle_get_session(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Json<serde_json::Value> {
    let sess = state.sessions.lock().await;
    let session = sess.load(&id);
    drop(sess);
    Json(json!({"ok": true, "session": session}))
}

async fn handle_delete_session(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Json<serde_json::Value> {
    let sess = state.sessions.lock().await;
    sess.remove(&id);
    drop(sess);
    Json(json!({"ok": true}))
}

#[derive(Deserialize)]
struct ChatCompletionRequest {
    model: Option<String>,
    messages: Vec<ChatMessageDto>,
    #[serde(default)]
    stream: bool,
    session: Option<String>,
    temperature: Option<f64>,
    max_tokens: Option<i32>,
    #[serde(default)]
    tools: Option<Vec<Tool>>,
}

#[derive(Deserialize)]
struct ChatMessageDto {
    role: String,
    #[serde(default)]
    content: Option<String>,
    #[serde(rename = "tool_call_id")]
    tool_call_id: Option<String>,
    #[serde(default)]
    tool_calls: Option<Vec<ToolCall>>,
}

impl From<ChatMessageDto> for ChatMessage {
    fn from(dto: ChatMessageDto) -> Self {
        match dto.role.as_str() {
            "system" => ChatMessage::system(dto.content.as_deref().unwrap_or("")),
            "user" => ChatMessage::user(dto.content.as_deref().unwrap_or("")),
            "assistant" => ChatMessage {
                role: "assistant".into(),
                content: dto.content,
                tool_calls: dto.tool_calls,
                name: None,
                tool_call_id: None,
                refusal: None,
            },
            "tool" => ChatMessage::tool_result(
                dto.tool_call_id.as_deref().unwrap_or(""),
                dto.content.as_deref().unwrap_or(""),
            ),
            _ => ChatMessage::user(dto.content.as_deref().unwrap_or("")),
        }
    }
}

async fn handle_v1_chat(
    State(state): State<AppState>,
    Json(req): Json<ChatCompletionRequest>,
) -> Result<Response, (StatusCode, String)> {
    let raw_model = req.model.unwrap_or_else(|| "gpt-4o".into());
    let session_id = req.session.unwrap_or_else(|| "default".into());
    let messages: Vec<ChatMessage> = req.messages.into_iter().map(|m| m.into()).collect();

    // model 支持 "provider:model" 和裸 "model" 两种格式
    // 裸 model 时：用 key_store 里第一个配置了 key 的 provider 作为默认
    let model = if raw_model.contains(':') {
        raw_model
    } else {
        let ks = state.key_store.lock().await;
        let default_provider = ks
            .list()
            .keys()
            .next()
            .cloned()
            .unwrap_or_else(|| "openai".into());
        format!("{}:{}", default_provider, raw_model)
    };

    if req.stream {
        handle_streaming_chat(
            state,
            &model,
            messages,
            &session_id,
            req.temperature,
            req.max_tokens,
            req.tools.unwrap_or_default(),
        )
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))
    } else {
        handle_sync_chat(
            state,
            &model,
            messages,
            &session_id,
            req.temperature,
            req.max_tokens,
            req.tools.unwrap_or_default(),
        )
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))
    }
}

fn get_config_for(provider_key: &str, key_store: &KeyStore) -> ProviderConfig {
    let mut config = ProviderConfig::default();
    if let Some(kc) = key_store.get(provider_key) {
        config.api_key = Some(kc.api_key.clone());
        config.base_url = kc.base_url.clone();
    }
    config
}

/// 展开 UI 下发的 "provider:*" / 裸 provider 为 "provider:<默认模型>"
fn expand_model_label(model: &str) -> String {
    if let Some((p, m)) = model.split_once(':') {
        if m.is_empty() || m == "*" {
            return format!("{}:{}", p, crate::providers::default_model(p));
        }
    }
    model.to_string()
}

#[derive(serde::Deserialize)]
struct ImagesRequest {
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    prompt: String,
    #[serde(default)]
    size: Option<String>,
    #[serde(default)]
    n: Option<i32>,
    #[serde(default)]
    extra: Option<serde_json::Value>,
}

/// 图像生成路由：key 从 key_store 取，调用方零 key
async fn handle_v1_images(
    State(state): State<AppState>,
    Json(req): Json<ImagesRequest>,
) -> Result<Response, (StatusCode, String)> {
    let raw_model = req
        .model
        .clone()
        .unwrap_or_else(|| crate::providers::default_media_model("image").to_string());
    let model = expand_model_label(&raw_model);
    let (provider_key, model_name) = model
        .split_once(':')
        .map(|(p, m)| (p.to_string(), m.to_string()))
        .unwrap_or((model.clone(), model));

    let config = {
        let ks = state.key_store.lock().await;
        get_config_for(&provider_key, &ks)
    };
    let provider = crate::providers::create_image_provider(&provider_key, config)
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;

    let result = provider
        .images_generations_create(
            &model_name,
            &req.prompt,
            req.size.as_deref(),
            req.n,
            req.extra,
        )
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(serde_json::to_value(&result).unwrap_or_default()).into_response())
}

#[derive(serde::Deserialize)]
struct VideosRequest {
    #[serde(default)]
    model: Option<String>,
    #[serde(default)]
    prompt: String,
    #[serde(default)]
    mode: Option<String>,
    #[serde(default)]
    duration: Option<String>,
    #[serde(default)]
    size: Option<String>,
    #[serde(default)]
    extra: Option<serde_json::Value>,
}

/// 视频提交路由：异步任务，返回 video_id 供轮询
async fn handle_v1_videos(
    State(state): State<AppState>,
    Json(req): Json<VideosRequest>,
) -> Result<Response, (StatusCode, String)> {
    let raw_model = req
        .model
        .clone()
        .unwrap_or_else(|| crate::providers::default_media_model("video").to_string());
    let model = expand_model_label(&raw_model);
    let (provider_key, model_name) = model
        .split_once(':')
        .map(|(p, m)| (p.to_string(), m.to_string()))
        .unwrap_or((model.clone(), model));

    let config = {
        let ks = state.key_store.lock().await;
        get_config_for(&provider_key, &ks)
    };
    let provider = crate::providers::create_video_provider(&provider_key, config)
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;

    let result = provider
        .videos_create(
            &model_name,
            &req.prompt,
            req.mode.as_deref(),
            req.duration.as_deref(),
            req.size.as_deref(),
            req.extra,
        )
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(serde_json::to_value(&result).unwrap_or_default()).into_response())
}

/// 视频轮询路由：GET /v1/videos/:id
async fn handle_v1_video_get(
    State(state): State<AppState>,
    Path((provider, id)): Path<(String, String)>,
) -> Result<Response, (StatusCode, String)> {
    let config = {
        let ks = state.key_store.lock().await;
        get_config_for(&provider, &ks)
    };
    let provider = crate::providers::create_video_provider(&provider, config)
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;

    let result = provider
        .videos_get(&id, None)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(serde_json::to_value(&result).unwrap_or_default()).into_response())
}

async fn handle_sync_chat(
    state: AppState,
    model: &str,
    messages: Vec<ChatMessage>,
    session_id: &str,
    temperature: Option<f64>,
    max_tokens: Option<i32>,
    tools: Vec<Tool>,
) -> anyhow::Result<Response> {
    let (provider_key, model_name) = Client::parse_model(&expand_model_label(model))?;
    let start = Instant::now();

    // 构建尝试链：主 provider + fallback 链
    let try_chain: Vec<String> = {
        let fallback_mgr = state.fallback.lock().await;
        let mut chain = vec![provider_key.clone()];
        chain.extend(fallback_mgr.get_chain(&provider_key).iter().cloned());
        chain
    };

    let mut last_error: Option<String> = None;

    for pk in &try_chain {
        let config = {
            let ks = state.key_store.lock().await;
            get_config_for(pk, &ks)
        };
        let provider = match ProviderFactory::create_provider(pk, config) {
            Ok(p) => p,
            Err(e) => {
                last_error = Some(format!("create_provider({}): {}", pk, e));
                continue;
            }
        };

        match provider
            .chat_completions_create(
                &model_name,
                &messages,
                &tools,
                temperature,
                max_tokens,
                None,
            )
            .await
        {
            Ok(response) => {
                // 用量统计
                state
                    .usage
                    .record_success(
                        pk,
                        response.usage.as_ref().and_then(|u| u.prompt_tokens),
                        response.usage.as_ref().and_then(|u| u.completion_tokens),
                    )
                    .await;

                // 审计日志
                state
                    .audit
                    .record(AuditEntry {
                        provider: pk.clone(),
                        model: model.into(),
                        session: Some(session_id.into()),
                        success: true,
                        prompt_tokens: response.usage.as_ref().and_then(|u| u.prompt_tokens),
                        completion_tokens: response
                            .usage
                            .as_ref()
                            .and_then(|u| u.completion_tokens),
                        duration_ms: start.elapsed().as_millis() as u64,
                        ..AuditEntry::new(pk.clone(), model_name.clone())
                    })
                    .await;

                // session 存储
                {
                    let mut sess = state.sessions.lock().await;
                    if let Some(last_user) = messages.iter().rev().find(|m| m.role == "user") {
                        sess.push(
                            session_id,
                            "user",
                            last_user.content.as_deref().unwrap_or(""),
                            Some(pk),
                            Some(model),
                        );
                    }
                    if let Some(choice) = response.choices.first() {
                        sess.push(
                            session_id,
                            "assistant",
                            choice.message.content.as_deref().unwrap_or(""),
                            Some(pk),
                            Some(model),
                        );
                    }
                }

                let resp_json = json!({
                    "id": response.id,
                    "object": "chat.completion",
                    "created": response.created,
                    "model": response.model,
                    "choices": response.choices.iter().map(|c| json!({
                        "index": c.index,
                        "message": {"role": c.message.role, "content": c.message.content},
                        "finish_reason": c.finish_reason,
                    })).collect::<Vec<_>>(),
                    "usage": response.usage,
                    "provider": pk,
                    "fallback_used": *pk != provider_key,
                });

                return Ok(Json(resp_json).into_response());
            }
            Err(e) => {
                let err_msg = e.to_string();
                tracing::warn!("provider {} failed: {} — trying fallback", pk, err_msg);
                state.usage.record_error(pk).await;
                state
                    .audit
                    .record(AuditEntry {
                        provider: pk.clone(),
                        model: model.into(),
                        session: Some(session_id.into()),
                        success: false,
                        error: Some(err_msg.clone()),
                        duration_ms: start.elapsed().as_millis() as u64,
                        ..AuditEntry::new(pk.clone(), model_name.clone())
                    })
                    .await;
                last_error = Some(err_msg);
                continue;
            }
        }
    }

    // 所有 fallback 都失败
    Err(anyhow::anyhow!(
        "all providers failed (tried: {}): {}",
        try_chain.join(" → "),
        last_error.unwrap_or_else(|| "unknown".into())
    ))
}

async fn handle_streaming_chat(
    state: AppState,
    model: &str,
    messages: Vec<ChatMessage>,
    session_id: &str,
    temperature: Option<f64>,
    max_tokens: Option<i32>,
    tools: Vec<Tool>,
) -> anyhow::Result<Response> {
    let (provider_key, model_name) = Client::parse_model(&expand_model_label(model))?;
    let session_id = session_id.to_string();
    let model_owned = model.to_string();

    let config = {
        let ks = state.key_store.lock().await;
        get_config_for(&provider_key, &ks)
    };

    let provider = ProviderFactory::create_provider(&provider_key, config)?;

    // 先保存 user 输入
    {
        let mut sess = state.sessions.lock().await;
        if let Some(last_user) = messages.iter().rev().find(|m| m.role == "user") {
            sess.push(
                &session_id,
                "user",
                last_user.content.as_deref().unwrap_or(""),
                Some(&provider_key),
                Some(&model_owned),
            );
        }
    }

    let stream = provider
        .chat_completions_create_stream(
            &model_name,
            &messages,
            &tools,
            temperature,
            max_tokens,
            None,
        )
        .await?;

    let session_state = state.clone();
    let provider_key_owned = provider_key.clone();

    // 包装流：收集完整内容用于 session 存储，同时透传给客户端
    let full_content = Arc::new(tokio::sync::Mutex::new(String::new()));
    let full_content_clone = full_content.clone();

    let mapped = stream
        .then(move |chunk_result| {
            let full_content = full_content_clone.clone();
            async move {
                match chunk_result {
                    Ok(chunk) => {
                        for choice in &chunk.choices {
                            if let Some(ref content) = choice.delta.content {
                                full_content.lock().await.push_str(content);
                            }
                        }
                        let line = format!(
                            "data: {}\n\n",
                            serde_json::to_string(&chunk).unwrap_or_default()
                        );
                        Ok::<_, std::io::Error>(line)
                    }
                    Err(e) => {
                        let err = json!({"error": e.to_string()});
                        let line = format!(
                            "data: {}\n\n",
                            serde_json::to_string(&err).unwrap_or_default()
                        );
                        Ok(line)
                    }
                }
            }
        })
        .chain(futures::stream::once(async move {
            // 流结束后保存 assistant 响应到 session
            let content = full_content.lock().await.clone();
            let mut sess = session_state.sessions.lock().await;
            sess.push(
                &session_id,
                "assistant",
                &content,
                Some(&provider_key_owned),
                Some(&model_owned),
            );
            drop(sess);
            Ok::<_, std::io::Error>("data: [DONE]\n\n".to_string())
        }));

    let mut resp = Response::new(axum::body::Body::from_stream(mapped));
    resp.headers_mut()
        .insert("content-type", "text/event-stream".parse().unwrap());
    resp.headers_mut()
        .insert("cache-control", "no-cache".parse().unwrap());
    resp.headers_mut()
        .insert("connection", "keep-alive".parse().unwrap());

    Ok(resp)
}

#[derive(Deserialize)]
struct TranscriptionsRequest {
    #[serde(default)]
    model: Option<String>,
    url: String,
}

/// ASR 路由：URL 方式的语音转写（paraformer-v2 等）
async fn handle_v1_transcriptions(
    State(state): State<AppState>,
    Json(req): Json<TranscriptionsRequest>,
) -> Result<Response, (StatusCode, String)> {
    let model = req.model.unwrap_or_else(|| "paraformer-v2".to_string());
    let (provider_key, model_name) = model
        .split_once(':')
        .map(|(p, m)| (p.to_string(), m.to_string()))
        .unwrap_or((model.clone(), model));

    let config = {
        let ks = state.key_store.lock().await;
        get_config_for(&provider_key, &ks)
    };
    let provider = crate::providers::bailian_voice::BailianVoiceProvider::new(config)
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;

    let result = provider
        .transcribe_url(&model_name, &req.url)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    Ok(Json(serde_json::to_value(&result).unwrap_or_default()).into_response())
}

#[derive(Deserialize)]
struct TtsRequest {
    #[serde(default)]
    model: Option<String>,
    text: String,
    #[serde(default)]
    voice: Option<String>,
    #[serde(default)]
    format: Option<String>,
}

/// TTS 路由：语音合成（sambert WebSocket，daemon 内直连）
async fn handle_v1_tts(
    State(state): State<AppState>,
    Json(req): Json<TtsRequest>,
) -> Result<Response, (StatusCode, String)> {
    let model = req.model.unwrap_or_else(|| "sambert-zhide-v1".to_string());
    let (provider_key, model_name) = model
        .split_once(':')
        .map(|(p, m)| (p.to_string(), m.to_string()))
        .unwrap_or((model.clone(), model));

    let config = {
        let ks = state.key_store.lock().await;
        get_config_for(&provider_key, &ks)
    };
    let provider = crate::providers::create_voice_provider(&provider_key, config)
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;

    let result = provider
        .tts_create(
            &model_name,
            &req.text,
            req.voice.as_deref(),
            req.format.as_deref(),
            None,
        )
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;

    // 返回 base64 音频
    let audio_b64 = if let Some(data) = &result.audio_data {
        base64::Engine::encode(&base64::engine::general_purpose::STANDARD, data)
    } else {
        String::new()
    };

    Ok(Json(serde_json::json!({
        "audio": audio_b64,
        "format": req.format.unwrap_or_else(|| "wav".to_string()),
    }))
    .into_response())
}

#[derive(Deserialize)]
struct CaptureQuery {
    url: String,
}

async fn handle_capture(Query(req): Query<CaptureQuery>) -> Json<serde_json::Value> {
    let fetch_url = if req.url.starts_with("http") {
        req.url.clone()
    } else {
        format!("https://{}", req.url)
    };

    match reqwest::get(&fetch_url).await {
        Ok(resp) => {
            let status = resp.status().as_u16();
            let headers: HashMap<String, String> = resp
                .headers()
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").to_string()))
                .collect();
            let content_type = resp
                .headers()
                .get("content-type")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("")
                .to_string();
            Json(json!({
                "ok": true,
                "url": req.url,
                "status": status,
                "content_type": content_type,
                "headers": headers,
            }))
        }
        Err(e) => Json(json!({"ok": false, "error": e.to_string()})),
    }
}

// ==================== P2: 用量统计 / 审计 / Fallback ====================

async fn handle_usage(State(state): State<AppState>) -> Json<serde_json::Value> {
    let stats = state.usage.snapshot().await;
    Json(json!({
        "ok": true,
        "schema": stats.schema,
        "started_at": stats.started_at,
        "providers": stats.providers,
    }))
}

async fn handle_usage_reset(State(state): State<AppState>) -> Json<serde_json::Value> {
    state.usage.reset().await;
    Json(json!({"ok": true}))
}

#[derive(Deserialize)]
struct AuditQuery {
    #[serde(default = "default_audit_limit")]
    limit: usize,
}

fn default_audit_limit() -> usize {
    20
}

async fn handle_audit(
    State(state): State<AppState>,
    Query(q): Query<AuditQuery>,
) -> Json<serde_json::Value> {
    let entries = state.audit.recent(q.limit).await;
    Json(json!({
        "ok": true,
        "count": entries.len(),
        "entries": entries,
    }))
}

async fn handle_fallback_list(State(state): State<AppState>) -> Json<serde_json::Value> {
    let mgr = state.fallback.lock().await;
    let cfg = mgr.config();
    Json(json!({
        "ok": true,
        "schema": cfg.schema,
        "chains": cfg.chains,
    }))
}

#[derive(Deserialize)]
struct SetFallbackRequest {
    provider: String,
    chain: Vec<String>,
}

async fn handle_fallback_set(
    State(state): State<AppState>,
    Json(req): Json<SetFallbackRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    if req.provider.is_empty() {
        return Err((StatusCode::BAD_REQUEST, "provider required".into()));
    }
    let mut mgr = state.fallback.lock().await;
    mgr.set_chain(&req.provider, req.chain.clone());
    drop(mgr);
    Ok(Json(
        json!({"ok": true, "provider": req.provider, "chain": req.chain}),
    ))
}

async fn handle_fallback_delete(
    State(state): State<AppState>,
    Path(provider): Path<String>,
) -> Json<serde_json::Value> {
    let mut mgr = state.fallback.lock().await;
    mgr.remove_chain(&provider);
    drop(mgr);
    Json(json!({"ok": true}))
}
