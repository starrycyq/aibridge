#[tokio::main]
async fn main() -> anyhow::Result<()> {
    aibridge_lib::run_cli().await
}
