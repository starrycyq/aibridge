fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 {
        // CLI 模式：有命令行参数，走 CLI 逻辑（stdout 正常输出）
        let rt = tokio::runtime::Runtime::new().expect("tokio runtime");
        rt.block_on(aibridge_lib::run_cli()).expect("cli");
    } else {
        // GUI 模式：无参数，隐藏控制台窗口后打开 Tauri
        #[cfg(windows)]
        {
            type HWND = *mut std::ffi::c_void;
            extern "system" {
                fn ShowWindow(hwnd: HWND, nCmdShow: i32) -> i32;
                fn GetConsoleWindow() -> HWND;
            }
            unsafe {
                const SW_HIDE: i32 = 0;
                let hwnd = GetConsoleWindow();
                if hwnd != std::ptr::null_mut() {
                    ShowWindow(hwnd, SW_HIDE);
                }
            }
        }
        aibridge_ui_lib::run()
    }
}
