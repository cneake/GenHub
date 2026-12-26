fn main() {
  // 编译时生成构建时间戳，每次 recompile 都会变化
  // 用于 setup() 中自动检测"重新编译"并清理 WebView2 缓存
  let timestamp = std::time::SystemTime::now()
      .duration_since(std::time::UNIX_EPOCH)
      .map(|d| d.as_secs())
      .unwrap_or(0);
  println!("cargo:rustc-env=BUILD_TIMESTAMP={}", timestamp);
  println!("cargo:rerun-if-changed=build.rs");

  tauri_build::build()
}
