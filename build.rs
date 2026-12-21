fn main() {
    // 仅在 Windows 目标下嵌入资源（图标 + 版本信息）
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        let ver = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
        res.set("FileDescription", format!("计算器 v{}", ver).as_str());
        res.set("ProductName", "计算器");
        res.set("OriginalFilename", "计算器.exe");
        res.set("LegalCopyright", "MIT License");
        // 嵌入失败（如环境缺 rc.exe/windres）不阻断构建，仅警告
        if let Err(e) = res.compile() {
            eprintln!("cargo:warning=嵌入图标资源失败: {}", e);
        }
    }
}
