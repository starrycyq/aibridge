#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 {
        // CLI 模式：有命令行参数，走 CLI 逻辑
        let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
        rt.block_on(aibridge_lib::run_cli()).expect("cli");
    } else {
        // GUI 模式：无参数，打开 Tauri 窗口
        aibridge_ui_lib::run()
    }
}
