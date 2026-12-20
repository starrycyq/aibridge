//! 验证 SDK Client 在 daemon 模式下的工作流
//!
//! 运行：cargo run -p aibridge-core --example daemon_demo

use aibridge_core::{Client, ClientMode};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // 走 daemon 模式，禁用系统代理避免本地请求被劫持
    let no_proxy = reqwest::Client::builder().no_proxy().build()?;

    // 方式 1: 显式指定 daemon URL，禁用系统代理（本地 daemon 不该走代理）
    let client = Client::builder()
        .daemon_url("http://127.0.0.1:18923")
        .no_proxy()
        .build();

    println!("=== SDK Client daemon 模式验证 ===");
    println!("mode: {:?}", client.mode());

    // 健康检查通过 HTTP 直接调
    let resp = no_proxy.get("http://127.0.0.1:18923/health").send().await?;
    println!("\n[health] {}", resp.text().await?);

    // 列出 models
    let resp = no_proxy
        .get("http://127.0.0.1:18923/v1/models")
        .send()
        .await?;
    let body: serde_json::Value = serde_json::from_str(&resp.text().await?)?;
    println!(
        "\n[models] count = {}",
        body["data"].as_array().unwrap().len()
    );

    // 用 SDK Client 发 chat 请求（会走 daemon → provider）
    // 这里 key 是 sk-test 假的，所以预期会拿到 provider error
    println!("\n[chat] 发送 chat 请求（预期会拿到 provider 错误，因为 key 是假的）...");
    let result = client
        .chat_completions_create(
            "openai:gpt-4o",
            vec![aibridge_core::ChatMessage::user("hello")],
            None,
            None,
            None,
            None,
        )
        .await;

    match result {
        Ok(resp) => println!("[chat] 成功：{}", resp.id),
        Err(e) => println!("[chat] 预期错误（证明链路通）：{}", e),
    }

    // 验证流式接口能拿到响应（即使是错误响应也是通过流回来的）
    println!("\n[stream] 发送流式 chat 请求...");
    let stream_result = client
        .chat_completions_create_stream(
            "openai:gpt-4o",
            vec![aibridge_core::ChatMessage::user("hi")],
            None,
            None,
            None,
            None,
        )
        .await;

    match stream_result {
        Ok(mut stream) => {
            use futures::StreamExt;
            let mut count = 0;
            while let Some(chunk) = stream.next().await {
                count += 1;
                match chunk {
                    Ok(c) => println!("[stream] chunk {}: id={}", count, c.id),
                    Err(e) => {
                        println!("[stream] chunk {} 错误（预期）：{}", count, e);
                        break;
                    }
                }
                if count >= 3 {
                    println!("[stream] 已收到 {} 个 chunk，证明流链路通畅", count);
                    break;
                }
            }
        }
        Err(e) => println!("[stream] 建流失败：{}", e),
    }

    // 验证 ClientMode 切换
    println!("\n=== Builder 模式切换验证 ===");
    let direct_client = Client::builder().direct().build();
    assert!(matches!(direct_client.mode(), ClientMode::Direct));
    println!("[direct] OK");

    std::env::set_var("AIBRIDGE_DAEMON", "http://127.0.0.1:18923");
    let auto_client = Client::builder().auto_daemon().build();
    match auto_client.mode() {
        ClientMode::Daemon { base_url } => {
            println!("[auto_daemon] 发现 daemon: {}", base_url);
            assert_eq!(base_url, "http://127.0.0.1:18923");
        }
        _ => panic!("auto_daemon 应该发现 daemon"),
    }
    std::env::remove_var("AIBRIDGE_DAEMON");

    println!("\n=== 所有验证通过 ===");
    Ok(())
}
