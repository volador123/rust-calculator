# rust-calculator

一个使用 **Rust + egui（eframe）** 编写的简单 GUI 计算器，支持：

- 四则运算（+ − × ÷）、百分比（%）、正负切换（±）
- 连续运算、连按 `=` 重复上一次运算
- 除以零等非法运算的错误提示
- 键盘输入（数字键、`+` `-`、回车、退格、Esc 清空）
- 完整的单元测试（`cargo test`）

界面预览：数字键盘 4×5 网格布局，顶部显示屏带待结算表达式提示。

## 本地构建与运行

需要先安装 [Rust 工具链](https://rustup.rs/)。

```bash
cargo run          # 调试运行
cargo test         # 运行单元测试
cargo build --release
```

Release 构建产物位于 `target/release/rust-calculator.exe`（Windows）。

## 使用 GitHub Actions 自动打包 Windows 程序

本项目内置了 CI workflow：`.github/workflows/build.yml`。

| 触发方式 | 行为 |
|---|---|
| 推送到 `main` 分支 | 编译 Release 版本，构建产物 `rust-calculator-windows-x64` 上传为 Artifact |
| 推送 `v*` 标签（如 `v0.1.0`） | 同上，并额外自动创建 GitHub Release 并附上 exe |
| 手动触发 | 在 Actions 页面点击 `Run workflow` 即可 |

### 下载打包好的 exe

1. 打开仓库的 **Actions** 页签，选择最近一次成功的构建；
2. 在页面底部的 **Artifacts** 区域下载 `rust-calculator-windows-x64`；
3. 解压后直接运行 `rust-calculator.exe`（无需安装任何运行时）。

或者发布版本后直接到 **Releases** 页签下载。

### 发布新版本

```bash
git tag v0.1.0
git push origin v0.1.0
```

推送标签后，Actions 会自动打包并创建带 exe 附件的 Release。

## 技术栈

- [eframe](https://crates.io/crates/eframe) / [egui](https://crates.io/crates/egui)：纯 Rust 即时模式 GUI 框架
- GitHub Actions：`windows-latest` 上使用 `cargo build --release` 打包

## 许可证

MIT
