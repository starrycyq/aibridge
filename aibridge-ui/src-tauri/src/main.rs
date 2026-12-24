#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 {
        // CLI 模式：分配控制台（AllocConsole 后 println! 自动写入新控制台）
        #[cfg(windows)]
        {
            use windows_sys::Win32::System::Console::AllocConsole;
            unsafe {
                AllocConsole();
            }
        }
        let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
        rt.block_on(aibridge::cli::run_cli()).expect("cli");
    } else {
        // GUI 模式：无参数，打开 Tauri 窗口（不分配控制台）
        aibridge_ui_lib::run()
    }
}
