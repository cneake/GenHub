// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
  // Windows 中文系统控制台默认代码页是 GBK(936)，而 Rust 日志按 UTF-8 输出，
  // 直接打印中文会显示乱码（如公告标题）。启动时把控制台输出切到 UTF-8(65001)。
  // release(GUI 子系统) 下没有控制台，该调用无害失败，不影响运行。
  #[cfg(windows)]
  {
    let _ = unsafe {
      windows::Win32::System::Console::SetConsoleOutputCP(65001)
    };
  }
  app_lib::run();
}
