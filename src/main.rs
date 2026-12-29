// #![windows_subsystem = "windows"]：在 Release 构建下隐藏 Windows 控制台窗口（Debug 构建保留，便于调试）
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

/// Segoe MDL2 Assets 图标字体是否加载成功（决定退格按钮用 Fluent 字形还是文本回退）
static MDL2_LOADED: AtomicBool = AtomicBool::new(false);

fn main() -> eframe::Result<()> {
    // 初始化日志：RUST_LOG=trace 时输出渲染后端的详细诊断信息
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    // 应用图标（灰色机身 + 青色显示屏 + 蓝色运算键，256x256，运行时嵌入）
    let make_icon = || egui::IconData {
        width: 256,
        height: 256,
        rgba: include_bytes!("../assets/icon.rgba").to_vec(),
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([390.0, 560.0])
            .with_min_inner_size([340.0, 470.0])
            .with_icon(make_icon()),
        // 强制使用 wgpu（DirectX 12）渲染：OpenGL 在有虚拟显示驱动的机器上会白屏
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    eframe::run_native(
        "计算器",
        options,
        Box::new(|cc| {
            load_fonts(&cc.egui_ctx);
            let mut app = CalculatorApp::default();
            app.load_history();
            Ok(Box::new(app))
        }),
    )
}

// ============ Win11 Fluent 风格（深/浅双色板 + 系统字体） ============

/// Win11 Fluent 语义色板
struct Palette {
    text: egui::Color32,       // 主文字
    text_weak: egui::Color32,  // 次要文字（待结算表达式等）
    err_text: egui::Color32,   // 错误文字
    #[allow(dead_code)]
    window: egui::Color32,     // 窗口底色（透明模式下未用）
    panel: egui::Color32,      // 显示屏/侧栏等悬浮层底色
    stroke: egui::Color32,     // 分隔线/描边
    btn: egui::Color32,        // 数字按钮
    btn_hover: egui::Color32,
    btn_active: egui::Color32,
    fn_btn: egui::Color32,     // 功能键（比数字按钮再压一档）
    fn_btn_hover: egui::Color32,
    fn_btn_active: egui::Color32,
    accent: egui::Color32,     // 运算符/等号强调色（Win11 默认蓝 #0078D4）
    accent_hover: egui::Color32,
    accent_active: egui::Color32,
    accent_text: egui::Color32, // 强调色按钮上的文字
}

fn palette(dark: bool) -> Palette {
    if dark {
        // 深色：暖灰木炭底 + 白按钮 + 橙色等号
        Palette {
            text: egui::Color32::from_rgb(0xF2, 0xEC, 0xE6),
            text_weak: egui::Color32::from_rgb(0xA3, 0x9A, 0x90),
            err_text: egui::Color32::from_rgb(0xFF, 0x99, 0xA4),
            window: egui::Color32::from_rgb(0x29, 0x24, 0x21),
            panel: egui::Color32::from_rgb(0x33, 0x2D, 0x29),
            stroke: egui::Color32::from_rgb(0x3E, 0x38, 0x33),
            btn: egui::Color32::from_rgb(0x3A, 0x33, 0x2E),
            btn_hover: egui::Color32::from_rgb(0x45, 0x3D, 0x37),
            btn_active: egui::Color32::from_rgb(0x50, 0x47, 0x40),
            fn_btn: egui::Color32::from_rgb(0x3A, 0x33, 0x2E),
            fn_btn_hover: egui::Color32::from_rgb(0x45, 0x3D, 0x37),
            fn_btn_active: egui::Color32::from_rgb(0x50, 0x47, 0x40),
            accent: egui::Color32::from_rgb(0xE0, 0x82, 0x1F),
            accent_hover: egui::Color32::from_rgb(0xC9, 0x72, 0x17),
            accent_active: egui::Color32::from_rgb(0xB4, 0x64, 0x10),
            accent_text: egui::Color32::WHITE,
        }
    } else {
        // 浅色：Lamina 风格（暖奶油底 + 白色圆角按钮 + 橙色等号）
        Palette {
            text: egui::Color32::from_rgb(0x1F, 0x1B, 0x17),
            text_weak: egui::Color32::from_rgb(0x8B, 0x81, 0x78),
            err_text: egui::Color32::from_rgb(0xC4, 0x2B, 0x1C),
            window: egui::Color32::from_rgb(0xF6, 0xEF, 0xE8),
            panel: egui::Color32::from_rgb(0xFB, 0xF5, 0xEF),
            stroke: egui::Color32::from_rgb(0xEA, 0xE0, 0xD8),
            btn: egui::Color32::from_rgb(0xFF, 0xFF, 0xFF),
            btn_hover: egui::Color32::from_rgb(0xF6, 0xF1, 0xEB),
            btn_active: egui::Color32::from_rgb(0xEF, 0xE8, 0xE0),
            fn_btn: egui::Color32::from_rgb(0xFF, 0xFF, 0xFF),
            fn_btn_hover: egui::Color32::from_rgb(0xF6, 0xF1, 0xEB),
            fn_btn_active: egui::Color32::from_rgb(0xEF, 0xE8, 0xE0),
            accent: egui::Color32::from_rgb(0xD2, 0x76, 0x1A),
            accent_hover: egui::Color32::from_rgb(0xC2, 0x6C, 0x12),
            accent_active: egui::Color32::from_rgb(0xB2, 0x62, 0x0E),
            accent_text: egui::Color32::WHITE,
        }
    }
}

/// 从当前 UI 取深浅色对应的色板
fn current_palette(ui: &egui::Ui) -> Palette {
    palette(ui.ctx().theme() == egui::Theme::Dark)
}

/// Arke/Lamina 风格的环境光磨砂底：多角暖白渐变 + 桃色柔光斑。
/// 纯 egui 自绘，效果 100% 可控、与桌面壁纸无关。
fn paint_frosted_bg(ui: &mut egui::Ui, dark: bool) {
    // 外扩盖住面板默认边距，避免边缘色差
    let rect = ui.max_rect().expand(12.0);
    let (tl, tr, bl, br) = if dark {
        (
            egui::Color32::from_rgb(0x30, 0x2B, 0x27),
            egui::Color32::from_rgb(0x27, 0x23, 0x20),
            egui::Color32::from_rgb(0x29, 0x25, 0x22),
            egui::Color32::from_rgb(0x24, 0x21, 0x1E),
        )
    } else {
        (
            egui::Color32::from_rgb(0xFC, 0xF8, 0xF4),
            egui::Color32::from_rgb(0xF7, 0xEE, 0xE6),
            egui::Color32::from_rgb(0xF4, 0xEB, 0xE4),
            egui::Color32::from_rgb(0xFA, 0xF3, 0xEC),
        )
    };
    // 四角渐变：WHITE_UV 处取样 + 顶点着色
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), tl);
    mesh.colored_vertex(rect.right_top(), tr);
    mesh.colored_vertex(rect.left_bottom(), bl);
    mesh.colored_vertex(rect.right_bottom(), br);
    mesh.add_triangle(0u32, 2, 1);
    mesh.add_triangle(1u32, 2, 3);
    ui.painter().add(egui::Shape::mesh(mesh));

    // 两团柔光斑（同心圆衰减）：右上桃色、左下玫瑰
    let (pr, pg, pb) = if dark { (0x6E, 0x45, 0x2C) } else { (0xF2, 0xC9, 0xA0) };
    let (rr, rg, rb) = if dark { (0x4A, 0x38, 0x33) } else { (0xEA, 0xC9, 0xC0) };
    let blobs = [
        (
            egui::pos2(rect.right() - rect.width() * 0.18, rect.top() + rect.height() * 0.16),
            rect.height() * 0.55,
            pr,
            pg,
            pb,
            if dark { 34 } else { 95 },
        ),
        (
            egui::pos2(rect.left() + rect.width() * 0.15, rect.bottom() - rect.height() * 0.15),
            rect.height() * 0.45,
            rr,
            rg,
            rb,
            if dark { 28 } else { 70 },
        ),
    ];
    for (center, max_r, cr, cg, cb, base_a) in blobs {
        let rings = 5;
        for i in (1..=rings).rev() {
            let t = i as f32 / rings as f32;
            let alpha = (base_a as f32 * (1.0 - t)) as u8;
            let c = egui::Color32::from_rgba_unmultiplied(cr, cg, cb, alpha);
            ui.painter().circle_filled(center, max_r * t, c);
        }
    }
}



/// 应用 Win11 Fluent 风格（深/浅两套）；主题切换时由 update() 重新调用
fn apply_fluent_style(ctx: &egui::Context) {
    let p = palette(ctx.theme() == egui::Theme::Dark);
    let mut style = (*ctx.style()).clone();
    {
        let v = &mut style.visuals;
        v.override_text_color = Some(p.text);
        v.hyperlink_color = p.accent;
        // 面板全透明：环境光磨砂渐变由背景层 paint_frosted_bg 统一绘制
        v.window_fill = egui::Color32::TRANSPARENT;
        v.panel_fill = egui::Color32::TRANSPARENT;
        v.extreme_bg_color = egui::Color32::TRANSPARENT;
        v.faint_bg_color = egui::Color32::TRANSPARENT;
        v.window_stroke = egui::Stroke::new(1.0_f32, p.stroke);
        v.window_corner_radius = egui::CornerRadius::same(8);
        v.menu_corner_radius = egui::CornerRadius::same(8);
        v.selection.bg_fill = p.accent;
        v.selection.stroke = egui::Stroke::new(1.0_f32, p.accent_text);

        let ni = &mut v.widgets.noninteractive;
        ni.bg_fill = p.panel;
        ni.weak_bg_fill = p.panel;
        ni.bg_stroke = egui::Stroke::new(1.0_f32, p.stroke);
        ni.fg_stroke = egui::Stroke::new(1.0_f32, p.text);
        ni.corner_radius = egui::CornerRadius::same(6);

        // 三态（常态/悬停/按下）统一 4px 圆角，模拟 Fluent 按钮叠加层
        v.widgets.inactive.bg_fill = p.btn;
        v.widgets.inactive.weak_bg_fill = p.btn;
        v.widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, p.text);
        v.widgets.inactive.corner_radius = egui::CornerRadius::same(6);
        v.widgets.hovered.bg_fill = p.btn_hover;
        v.widgets.hovered.weak_bg_fill = p.btn_hover;
        v.widgets.hovered.fg_stroke = egui::Stroke::new(1.0_f32, p.text);
        v.widgets.hovered.corner_radius = egui::CornerRadius::same(6);
        v.widgets.active.bg_fill = p.btn_active;
        v.widgets.active.weak_bg_fill = p.btn_active;
        v.widgets.active.fg_stroke = egui::Stroke::new(1.0_f32, p.text);
        v.widgets.active.corner_radius = egui::CornerRadius::same(6);
    }
    style.spacing.button_padding = egui::vec2(10.0, 8.0);
    style.spacing.item_spacing = egui::vec2(6.0, 6.0);
    ctx.set_style(style);
}

/// 优先加载 Win11 系统字体（Segoe UI 拉丁 + 微软雅黑中文），读不到则回退内置字体
fn load_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let mut loaded = 0usize;
    for (path, name) in [
        ("C:\\Windows\\Fonts\\segoeui.ttf", "segoeui"),
        ("C:\\Windows\\Fonts\\msyh.ttc", "msyh"),
        ("C:\\Windows\\Fonts\\seguisym.ttf", "seguisym"),
    ] {
        if let Ok(data) = std::fs::read(path) {
            fonts
                .font_data
                .insert(name.to_owned(), egui::FontData::from_owned(data).into());
            let fam = fonts
                .families
                .get_mut(&egui::FontFamily::Proportional)
                .expect("内置 Proportional 字体族必然存在");
            // 第 0 个排最前（拉丁数字优先用 Segoe UI），后续的紧随其后补中文缺字
            let pos = loaded;
            fam.insert(pos, name.to_owned());
            loaded += 1;
        }
    }
    // Win11 Fluent 图标字体（退格等符号专用族）；缺失时按钮自动回退文本字形
    if let Ok(data) = std::fs::read("C:\\Windows\\Fonts\\segmdl2.ttf") {
        fonts
            .font_data
            .insert("mdl2".to_owned(), egui::FontData::from_owned(data).into());
        fonts
            .families
            .insert(egui::FontFamily::Name("winline_icons".into()), vec!["mdl2".to_owned()]);
        MDL2_LOADED.store(true, Ordering::Relaxed);
    }
    if loaded > 0 {
        ctx.set_fonts(fonts);
    }
}

/// 千位分隔（仅显示层；整数部分每 3 位插一个逗号，小数部分不动）
fn group_digits(s: &str) -> String {
    if s == "错误" || s.is_empty() {
        return s.to_string();
    }
    let (sign, rest) = match s.strip_prefix('-') {
        Some(r) => ("-", r),
        None => ("", s),
    };
    let (int_part, frac) = match rest.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (rest, None),
    };
    let mut out = String::with_capacity(s.len() + int_part.len() / 3);
    out.push_str(sign);
    let n = int_part.chars().count();
    for (idx, ch) in int_part.chars().enumerate() {
        if idx > 0 && (n - idx) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    if let Some(f) = frac {
        out.push('.');
        out.push_str(f);
    }
    out
}

/// 显示字号自适应：长数字自动缩小，避免溢出
fn display_font_size(s: &str) -> f32 {
    let n = s.chars().count();
    if n <= 9 {
        48.0
    } else if n <= 12 {
        38.0
    } else if n <= 15 {
        30.0
    } else {
        24.0
    }
}

// ============ 计算器核心逻辑（与 UI 解耦，便于单元测试） ============

/// 四则运算符
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
}

impl Op {
    /// 执行运算
    fn apply(self, a: f64, b: f64) -> f64 {
        match self {
            Op::Add => a + b,
            Op::Sub => a - b,
            Op::Mul => a * b,
            Op::Div => a / b,
            Op::Pow => a.powf(b),
        }
    }

    /// 运算符显示符号
    fn symbol(self) -> &'static str {
        match self {
            Op::Add => "+",
            Op::Sub => "−",
            Op::Mul => "×",
            Op::Div => "÷",
            Op::Pow => "^",
        }
    }
}

/// 把浮点数格式化为干净的字符串（去掉多余的 0 与浮点尾噪）
fn fmt_num(x: f64) -> String {
    if !x.is_finite() {
        return "错误".to_string();
    }
    // 保留 10 位小数足够精度，再裁掉尾部的 0 和小数点
    let s = format!("{:.10}", x);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" {
        "0".to_string()
    } else {
        s.to_string()
    }
}

/// 一条历史记录
#[derive(Debug, Clone, PartialEq)]
struct HistoryEntry {
    /// 完整算式，如 "12 + 3"
    expr: String,
    /// 结果文本，如 "15"
    result: String,
}

impl HistoryEntry {
    /// 显示为 "expr = result"
    fn line(&self) -> String {
        format!("{} = {}", self.expr, self.result)
    }
}

/// 历史持久化路径：%APPDATA%/rust-calculator/history.txt
fn history_file() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|base| {
        PathBuf::from(base)
            .join("rust-calculator")
            .join("history.txt")
    })
}

/// 计算器状态机
#[derive(Debug)]
struct Calc {
    /// 当前显示的文本（数字串或"错误"）
    display: String,
    /// 左操作数
    lhs: Option<f64>,
    /// 待执行的运算符
    op: Option<Op>,
    /// 下一次输入数字是否重新开始（按过运算符或等号后为 true）
    fresh: bool,
    /// 连按 = 时重复执行的右操作数
    last_rhs: Option<f64>,
    /// 是否处于错误状态（如除以零）
    err: bool,
    /// 刚完成一次等号结算（等号后输入新数字应开启新算式）
    settled: bool,
    /// 最近一次成功结算的算式（如 "12 + 3"），供历史记录读取，读取后清空
    last_settled: Option<String>,
}

impl Default for Calc {
    /// 初始显示屏显示 "0"
    fn default() -> Self {
        Self {
            display: "0".to_string(),
            lhs: None,
            op: None,
            fresh: false,
            last_rhs: None,
            err: false,
            settled: false,
            last_settled: None,
        }
    }
}

impl Calc {
    /// 从解析错误状态恢复：清除错误并返回空状态
    fn recover_if_err(&mut self) {
        if self.err {
            self.clear();
        }
    }

    /// 等号结算后输入新数字：保留显示值开启全新算式（对齐 Win11 语义）
    fn start_new_if_settled(&mut self) {
        if self.settled {
            let display = std::mem::take(&mut self.display);
            *self = Calc {
                display,
                ..Default::default()
            };
            self.fresh = true;
        }
    }

    /// 输入一个数字字符
    fn digit(&mut self, d: char) {
        debug_assert!(('0'..='9').contains(&d));
        self.recover_if_err();
        self.start_new_if_settled();
        if self.fresh {
            self.display = d.to_string();
            self.fresh = false;
        } else if self.display == "0" {
            // 避免出现 007 这种前导零
            self.display = d.to_string();
        } else {
            self.display.push(d);
        }
    }

    /// 输入小数点
    fn dot(&mut self) {
        self.recover_if_err();
        self.start_new_if_settled();
        if self.fresh {
            self.display = "0.".to_string();
            self.fresh = false;
        } else if !self.display.contains('.') {
            self.display.push('.');
        }
    }

    /// 设置运算符（若已有未完成的运算则先结算中间结果）
    fn set_op(&mut self, op: Op) {
        self.recover_if_err();
        match (self.lhs, self.op) {
            (Some(lhs), Some(prev)) if !self.fresh => {
                // 连续运算：先算出中间结果
                let rhs: f64 = self.display.parse().unwrap_or(0.0);
                let r = prev.apply(lhs, rhs);
                if r.is_finite() {
                    self.display = fmt_num(r);
                    self.lhs = Some(r);
                } else {
                    self.enter_err();
                    return;
                }
            }
            (Some(lhs), _) => {
                // 已有左操作数，仅切换运算符
                self.lhs = Some(lhs);
            }
            (None, _) => {
                // 开头直接按运算符：把当前显示值作为左操作数
                self.lhs = self.display.parse().ok();
                if self.lhs.is_none() {
                    return;
                }
            }
        }
        self.op = Some(op);
        self.fresh = true;
        self.settled = false;
    }

    /// 按下等号
    fn equals(&mut self) {
        self.recover_if_err();
        match (self.lhs, self.op) {
            (Some(lhs), Some(op)) if !self.fresh => {
                // 常规结算：lhs op rhs
                let rhs: f64 = self.display.parse().unwrap_or(0.0);
                let r = op.apply(lhs, rhs);
                self.last_rhs = Some(rhs);
                self.last_settled =
                    Some(format!("{} {} {}", fmt_num(lhs), op.symbol(), fmt_num(rhs)));
                self.finish(r);
            }
            (Some(lhs), Some(op)) => {
                // 连按 = ：重复上一次运算
                if let Some(rhs) = self.last_rhs {
                    let r = op.apply(lhs, rhs);
                    self.last_settled =
                        Some(format!("{} {} {}", fmt_num(lhs), op.symbol(), fmt_num(rhs)));
                    self.finish(r);
                }
            }
            _ => {}
        }
    }

    /// 结算完成后的状态整理
    fn finish(&mut self, r: f64) {
        if r.is_finite() {
            self.display = fmt_num(r);
            // 保留 lhs 与 op，用于连按 = 重复运算
            self.lhs = Some(r);
            self.fresh = true;
            self.settled = true;
        } else {
            self.enter_err();
        }
    }

    /// 进入错误状态
    fn enter_err(&mut self) {
        self.display = "错误".to_string();
        self.err = true;
        self.lhs = None;
        self.op = None;
        self.last_rhs = None;
        self.fresh = true;
        self.settled = true;
        self.last_settled = None;
    }
}

impl Calc {
    /// 全部清空（C）
    fn clear(&mut self) {
        *self = Calc {
            display: "0".to_string(),
            ..Default::default()
        };
    }

    /// CE：清空当前输入，保留待结算表达式
    fn clear_entry(&mut self) {
        self.recover_if_err();
        self.display = "0".to_string();
        self.fresh = true;
    }

    /// 正负号切换（±）
    fn negate(&mut self) {
        self.recover_if_err();
        if let Ok(v) = self.display.parse::<f64>() {
            self.display = fmt_num(-v);
        }
    }

    /// 百分比（%）：当前值除以 100
    fn percent(&mut self) {
        self.recover_if_err();
        if let Ok(v) = self.display.parse::<f64>() {
            self.display = fmt_num(v / 100.0);
        }
    }

    /// 退格（⌫）
    fn backspace(&mut self) {
        self.recover_if_err();
        if !self.fresh && self.display.len() > 1 {
            self.display.pop();
            if self.display == "-" {
                self.display = "0".to_string();
            }
        } else {
            self.display = "0".to_string();
            self.fresh = true;
            self.settled = false;
        }
    }

    /// 一元即时运算（x²、√、1/x）：
    /// - 无待结算表达式：直接变换当前值；
    /// - 运算符等待输入中（如 "5 +" 按 x²）：变换显示值并记为待结算右操作数；
    /// - 已输入右操作数（如 "12 + 9" 按 √）：先变换再结算未完成表达式。
    fn apply_unary(&mut self, f: impl Fn(f64) -> f64) {
        self.recover_if_err();
        let Some(v) = self.display.parse::<f64>().ok() else {
            return;
        };
        let r = f(v);
        if !r.is_finite() {
            self.enter_err();
            return;
        }
        if let (Some(lhs), Some(op), false) = (self.lhs, self.op, self.fresh) {
            // 右操作数已输入：一元变换后立即结算
            let r2 = op.apply(lhs, r);
            self.last_rhs = Some(r);
            self.last_settled =
                Some(format!("{} {} {}", fmt_num(lhs), op.symbol(), fmt_num(r)));
            self.finish(r2);
        } else if let (Some(_), Some(_), true) = (self.lhs, self.op, self.fresh) {
            // 运算符等待输入：只变换显示值，等待下一个操作数或等号
            self.display = fmt_num(r);
            self.last_rhs = Some(r);
        } else {
            // 普通状态：直接变换当前值
            self.display = fmt_num(r);
        }
    }

    /// 从历史回填：把结果设为当前显示值，开启新算式
    fn recall_result(&mut self, s: &str) {
        if s.parse::<f64>().is_ok() {
            *self = Calc {
                display: s.to_string(),
                ..Default::default()
            };
        }
    }

    /// 顶部小字提示：显示"lhs op"等待结算的表达式（刚结算完成时不显示）
    fn pending_expr(&self) -> Option<String> {
        if self.settled || self.err {
            return None;
        }
        match (self.lhs, self.op) {
            (Some(lhs), Some(op)) => Some(format!("{} {}", fmt_num(lhs), op.symbol())),
            _ => None,
        }
    }
}

// ============ GUI 部分 ============

#[derive(Default)]
struct CalculatorApp {
    calc: Calc,
    /// 历史记录（新的在前，最多 100 条）
    history: Vec<HistoryEntry>,
    /// 历史面板是否展开
    show_history: bool,
    /// 上次应用 Fluent 样式时的主题（None = 尚未应用），变化时重刷样式
    styled_dark: Option<bool>,
}

impl CalculatorApp {
    /// 数字/普通按钮（通过临时覆盖控件三态底色实现悬停/按下反馈）
    fn btn(ui: &mut egui::Ui, label: &str, w: f32, h: f32) -> egui::Response {
        let p = current_palette(ui);
        let saved = ui.style().visuals.clone();
        {
            let v = &mut ui.style_mut().visuals;
            v.widgets.inactive.bg_fill = p.btn;
            v.widgets.inactive.weak_bg_fill = p.btn;
            v.widgets.hovered.bg_fill = p.btn_hover;
            v.widgets.hovered.weak_bg_fill = p.btn_hover;
            v.widgets.active.bg_fill = p.btn_active;
            v.widgets.active.weak_bg_fill = p.btn_active;
        }
        let text = egui::RichText::new(label).size(22.0).color(p.text);
        let r = ui.add_sized([w, h], egui::Button::new(text));
        ui.style_mut().visuals = saved;
        r
    }


    /// 运算符按钮（强调色样式）
    fn btn_accent(ui: &mut egui::Ui, label: &str, w: f32, h: f32) -> egui::Response {
        let p = current_palette(ui);
        let saved = ui.style().visuals.clone();
        {
            let v = &mut ui.style_mut().visuals;
            v.widgets.inactive.bg_fill = p.accent;
            v.widgets.inactive.weak_bg_fill = p.accent;
            v.widgets.hovered.bg_fill = p.accent_hover;
            v.widgets.hovered.weak_bg_fill = p.accent_hover;
            v.widgets.active.bg_fill = p.accent_active;
            v.widgets.active.weak_bg_fill = p.accent_active;
        }
        let text = egui::RichText::new(label).size(22.0).color(p.accent_text);
        let r = ui.add_sized([w, h], egui::Button::new(text));
        ui.style_mut().visuals = saved;
        r
    }

    /// 退格按钮：优先用 Segoe MDL2 Assets 的 Fluent 退格字形（对齐 Win11 原版观感）
    fn btn_backspace(ui: &mut egui::Ui, w: f32, h: f32) -> egui::Response {
        let p = current_palette(ui);
        let saved = ui.style().visuals.clone();
        {
            let v = &mut ui.style_mut().visuals;
            v.widgets.inactive.bg_fill = p.fn_btn;
            v.widgets.inactive.weak_bg_fill = p.fn_btn;
            v.widgets.hovered.bg_fill = p.fn_btn_hover;
            v.widgets.hovered.weak_bg_fill = p.fn_btn_hover;
            v.widgets.active.bg_fill = p.fn_btn_active;
            v.widgets.active.weak_bg_fill = p.fn_btn_active;
        }
        let text = if MDL2_LOADED.load(Ordering::Relaxed) {
            egui::RichText::new("")
                .size(20.0)
                .color(p.text)
                .family(egui::FontFamily::Name("winline_icons".into()))
        } else {
            egui::RichText::new("⌫").size(18.0).color(p.text)
        };
        let r = ui.add_sized([w, h], egui::Button::new(text));
        ui.style_mut().visuals = saved;
        r
    }

    /// 按下等号：结算并把成功产生的算式记入历史
    fn do_equals(&mut self) {
        self.calc.equals();
        if let Some(expr) = self.calc.last_settled.take() {
            self.push_history(expr);
        }
    }

    /// 新增一条历史（新的在前），超长裁剪并持久化
    fn push_history(&mut self, expr: String) {
        let result = self.calc.display.clone();
        let entry = HistoryEntry { expr, result };
        if self.history.first() == Some(&entry) {
            return;
        }
        self.history.insert(0, entry);
        if self.history.len() > 100 {
            self.history.truncate(100);
        }
        self.save_history();
    }

    /// 历史持久化：%APPDATA%/rust-calculator/history.txt（一行一条，新的在前）
    fn save_history(&self) {
        let Some(path) = history_file() else {
            return;
        };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let mut body = String::new();
        for e in &self.history {
            body.push_str(&e.line());
            body.push('\n');
        }
        let _ = std::fs::write(&path, body);
    }

    /// 启动时从磁盘恢复历史
    fn load_history(&mut self) {
        let Some(path) = history_file() else {
            return;
        };
        let Ok(body) = std::fs::read_to_string(&path) else {
            return;
        };
        for line in body.lines().rev() {
            if let Some((expr, result)) = line.split_once(" = ") {
                self.history.push(HistoryEntry {
                    expr: expr.to_string(),
                    result: result.to_string(),
                });
            }
        }
    }
}

impl eframe::App for CalculatorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // 深浅色实时跟随系统：主题变化时重刷 Fluent 样式
        let dark = ctx.theme() == egui::Theme::Dark;
        if self.styled_dark != Some(dark) {
            apply_fluent_style(ctx);
            self.styled_dark = Some(dark);
        }

        self.handle_keyboard(ctx);

        // ---- 历史侧栏（Ctrl+H 或按钮切换）----
        if self.show_history {
            self.show_history_panel(ctx);
        }

        egui::CentralPanel::default().show(ctx, |ui| {
            // 环境光磨砂背景：面板图层内的第一条命令，必然垫底
            paint_frosted_bg(ui, dark);
            let p = current_palette(ui);

            // 顶栏：历史面板开关
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                    let label = if self.show_history { "› 键区" } else { "☰ 历史" };
                    if ui.small_button(label).clicked() {
                        self.show_history = !self.show_history;
                    }
                });
            });
            ui.add_space(6.0);

            ui.add_space(12.0);

            // ---- 显示区（无面板，数字直接落在背景上，对齐 Lamina 风格）----
            // 待结算表达式（右对齐、小一号）
            if let Some(expr) = self.calc.pending_expr() {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                    ui.label(egui::RichText::new(expr).size(17.0).color(p.text_weak));
                });
            } else {
                ui.label(egui::RichText::new(" ").size(17.0));
            }
            // 主显示行（右对齐；千位分隔；长数字自动缩字号；错误态红色）
            let shown = group_digits(&self.calc.display);
            let fsize = display_font_size(&self.calc.display);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                let mut text = egui::RichText::new(shown).size(fsize);
                text = if self.calc.err {
                    text.color(p.err_text)
                } else {
                    text.color(p.text)
                };
                ui.label(text);
            });
            ui.add_space(14.0);

            self.show_keypad(ui);
        });
    }
}

impl CalculatorApp {
    /// 键区：5 列 × 5 行，对齐 Win11 标准型布局——
    /// 左列一元函数（x²/√/1/x）、中间 3 列数字、右列四则运算符；0 按钮双宽。
    /// 沿用逐行手排（egui Grid 不支持跨列，0 按钮会把整列撑宽）。
    fn show_keypad(&mut self, ui: &mut egui::Ui) {
        let item_sp = ui.spacing().item_spacing.x;
        // 4 列 × 6 行（对齐 Lamina 键位）
        let bw = ((ui.available_width() - 3.0 * item_sp) / 4.0).max(40.0);
        // 按钮高度自适应：填满键区剩余高度，消除底部空白
        let gaps_y = 5.0 * ui.spacing().item_spacing.y;
        let bh = ((ui.available_height() - gaps_y) / 6.0).clamp(36.0, 76.0);

        // 第 1 行：%  CE  C  ⌫
        ui.horizontal(|ui| {
            if Self::btn(ui, "%", bw, bh).clicked() {
                self.calc.percent();
            }
            if Self::btn(ui, "CE", bw, bh).clicked() {
                self.calc.clear_entry();
            }
            if Self::btn(ui, "C", bw, bh).clicked() {
                self.calc.clear();
            }
            if Self::btn_backspace(ui, bw, bh).clicked() {
                self.calc.backspace();
            }
        });

        // 第 2 行：x²  ∛x  √x  ÷
        ui.horizontal(|ui| {
            if Self::btn(ui, "x²", bw, bh).clicked() {
                self.calc.apply_unary(|v| v * v);
            }
            if Self::btn(ui, "∛x", bw, bh).clicked() {
                self.calc.apply_unary(f64::cbrt);
            }
            if Self::btn(ui, "√x", bw, bh).clicked() {
                self.calc.apply_unary(f64::sqrt);
            }
            if Self::btn(ui, "÷", bw, bh).clicked() {
                self.calc.set_op(Op::Div);
            }
        });

        // 第 3 行：7  8  9  ×
        ui.horizontal(|ui| {
            if Self::btn(ui, "7", bw, bh).clicked() {
                self.calc.digit('7');
            }
            if Self::btn(ui, "8", bw, bh).clicked() {
                self.calc.digit('8');
            }
            if Self::btn(ui, "9", bw, bh).clicked() {
                self.calc.digit('9');
            }
            if Self::btn(ui, "×", bw, bh).clicked() {
                self.calc.set_op(Op::Mul);
            }
        });

        // 第 4 行：4  5  6  −
        ui.horizontal(|ui| {
            if Self::btn(ui, "4", bw, bh).clicked() {
                self.calc.digit('4');
            }
            if Self::btn(ui, "5", bw, bh).clicked() {
                self.calc.digit('5');
            }
            if Self::btn(ui, "6", bw, bh).clicked() {
                self.calc.digit('6');
            }
            if Self::btn(ui, "−", bw, bh).clicked() {
                self.calc.set_op(Op::Sub);
            }
        });

        // 第 5 行：1  2  3  +
        ui.horizontal(|ui| {
            if Self::btn(ui, "1", bw, bh).clicked() {
                self.calc.digit('1');
            }
            if Self::btn(ui, "2", bw, bh).clicked() {
                self.calc.digit('2');
            }
            if Self::btn(ui, "3", bw, bh).clicked() {
                self.calc.digit('3');
            }
            if Self::btn(ui, "+", bw, bh).clicked() {
                self.calc.set_op(Op::Add);
            }
        });

        // 第 6 行：x^y  0  .  =
        ui.horizontal(|ui| {
            if Self::btn(ui, "x^y", bw, bh).clicked() {
                self.calc.set_op(Op::Pow);
            }
            if Self::btn(ui, "0", bw, bh).clicked() {
                self.calc.digit('0');
            }
            if Self::btn(ui, ".", bw, bh).clicked() {
                self.calc.dot();
            }
            if Self::btn_accent(ui, "=", bw, bh).clicked() {
                self.do_equals();
            }
        });
    }
}

impl CalculatorApp {
    /// 历史侧栏：点选条目把结果回填为当前值
    fn show_history_panel(&mut self, ctx: &egui::Context) {
        // 侧栏自绘实色暖白底：渐变只画在 CentralPanel 区域，透明填充会露出黑色清屏色
        let p = palette(ctx.theme() == egui::Theme::Dark);
        egui::SidePanel::right("history_panel")
            .frame(egui::Frame::NONE.fill(p.panel).inner_margin(egui::Margin::same(10)))
            .resizable(true)
            .default_width(190.0)
            .width_range(150.0..=260.0)
            .show(ctx, |ui| {
                let p = current_palette(ui);
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("历史记录").heading());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                        if ui.small_button("清空").clicked() {
                            self.history.clear();
                            self.save_history();
                        }
                    });
                });
                ui.separator();
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if self.history.is_empty() {
                            ui.add_space(8.0);
                            ui.label(egui::RichText::new("暂无记录").color(p.text_weak));
                        }
                        for e in &self.history {
                            let resp = ui.add(
                                egui::Button::new(
                                    egui::RichText::new(e.line()).size(13.0).color(p.text),
                                )
                                .fill(egui::Color32::TRANSPARENT),
                            );
                            if resp.clicked() {
                                self.calc.recall_result(&e.result);
                            }
                        }
                    });
            });
    }
}

impl CalculatorApp {
    /// 键盘输入支持：数字、运算符（主键盘与小键盘）、回车（=）、退格、Esc（清空）、
    /// Delete（CE）、Q（x²）、R（1/x）、@（√）、Ctrl+H（历史面板）。
    ///
    /// 同时处理按键事件与文本事件：
    /// - 乘号在 egui 的按键枚举里没有对应项，只能通过文本事件到达；
    /// - 小键盘运算符会产生按键事件，同时也会附带相同内容的文本事件；
    /// - 中文输入法可能把符号转成全角（＋－×÷＝）。
    /// 因此用集合去重，保证同一动作一帧内只执行一次。
    fn handle_keyboard(&mut self, ctx: &egui::Context) {
        use std::collections::HashSet;

        /// 一个逻辑动作（去重单位）
        #[derive(PartialEq, Eq, Hash, Clone, Copy)]
        enum Act {
            Digit(char),
            Add,
            Sub,
            Mul,
            Div,
            Equals,
            Dot,
            Backspace,
            Clear,
            ClearEntry,
            Negate,
            Percent,
            Sqrt,
            Square,
            Inv,
        }

        // Ctrl+H 切换历史面板
        let ctrl_h = ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::H));
        if ctrl_h {
            self.show_history = !self.show_history;
        }

        let events: Vec<egui::Event> = ctx.input(|i| i.events.clone());
        let mut done: HashSet<Act> = HashSet::new();

        // 同帧内去重执行
        let mut run = |act: Act, app: &mut CalculatorApp| {
            if done.insert(act) {
                match act {
                    Act::Digit(d) => app.calc.digit(d),
                    Act::Add => app.calc.set_op(Op::Add),
                    Act::Sub => app.calc.set_op(Op::Sub),
                    Act::Mul => app.calc.set_op(Op::Mul),
                    Act::Div => app.calc.set_op(Op::Div),
                    Act::Equals => app.do_equals(),
                    Act::Dot => app.calc.dot(),
                    Act::Backspace => app.calc.backspace(),
                    Act::Clear => app.calc.clear(),
                    Act::ClearEntry => app.calc.clear_entry(),
                    Act::Negate => app.calc.negate(),
                    Act::Percent => app.calc.percent(),
                    Act::Sqrt => app.calc.apply_unary(f64::sqrt),
                    Act::Square => app.calc.apply_unary(|v| v * v),
                    Act::Inv => app.calc.apply_unary(|v| 1.0 / v),
                }
            }
        };

        for ev in events {
            match ev {
                egui::Event::Key {
                    key,
                    pressed: true,
                    repeat: false,
                    ..
                } => match key {
                    egui::Key::Num0 => run(Act::Digit('0'), self),
                    egui::Key::Num1 => run(Act::Digit('1'), self),
                    egui::Key::Num2 => run(Act::Digit('2'), self),
                    egui::Key::Num3 => run(Act::Digit('3'), self),
                    egui::Key::Num4 => run(Act::Digit('4'), self),
                    egui::Key::Num5 => run(Act::Digit('5'), self),
                    egui::Key::Num6 => run(Act::Digit('6'), self),
                    egui::Key::Num7 => run(Act::Digit('7'), self),
                    egui::Key::Num8 => run(Act::Digit('8'), self),
                    egui::Key::Num9 => run(Act::Digit('9'), self),
                    egui::Key::Plus => run(Act::Add, self),
                    egui::Key::Minus => run(Act::Sub, self),
                    egui::Key::Slash => run(Act::Div, self),
                    egui::Key::Equals => run(Act::Equals, self),
                    egui::Key::Period => run(Act::Dot, self),
                    egui::Key::Enter => run(Act::Equals, self),
                    egui::Key::Backspace => run(Act::Backspace, self),
                    egui::Key::Escape => run(Act::Clear, self),
                    egui::Key::Delete => run(Act::ClearEntry, self),
                    egui::Key::F9 => run(Act::Negate, self),
                    _ => {}
                },
                egui::Event::Text(t) => {
                    // 全角符号（中文输入法可能转换）
                    match t.as_str() {
                        "＋" => run(Act::Add, self),
                        "－" => run(Act::Sub, self),
                        _ => {}
                    }
                    // 半角与单字符符号；数字由按键事件处理，避免重复输入
                    if t.chars().count() == 1 {
                        match t.chars().next().unwrap() {
                            '+' => run(Act::Add, self),
                            '-' => run(Act::Sub, self),
                            '*' | '×' => run(Act::Mul, self),
                            '/' | '÷' => run(Act::Div, self),
                            '=' | '＝' => run(Act::Equals, self),
                            '.' | '。' | '．' => run(Act::Dot, self),
                            '%' => run(Act::Percent, self),
                            '@' => run(Act::Sqrt, self),
                            'q' | 'Q' => run(Act::Square, self),
                            'r' | 'R' => run(Act::Inv, self),
                            '0'..='9' => {} // 由按键事件处理
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

// ============ 单元测试 ============

#[cfg(test)]
mod tests {
    use super::*;

    fn calc() -> Calc {
        Calc {
            display: "0".to_string(),
            ..Default::default()
        }
    }

    #[test]
    fn test_addition() {
        let mut c = calc();
        c.digit('1');
        c.digit('2');
        c.set_op(Op::Add);
        c.digit('3');
        c.equals();
        assert_eq!(c.display, "15");
    }

    #[test]
    fn test_chained_ops() {
        let mut c = calc();
        c.digit('2');
        c.set_op(Op::Mul);
        c.digit('3');
        c.set_op(Op::Add); // 中间结算 2×3=6
        c.digit('4');
        c.equals();
        assert_eq!(c.display, "10");
    }

    #[test]
    fn test_divide_by_zero_is_error() {
        let mut c = calc();
        c.digit('5');
        c.set_op(Op::Div);
        c.digit('0');
        c.equals();
        assert_eq!(c.display, "错误");
        assert!(c.err);
        // 错误后输入数字应恢复
        c.digit('7');
        assert_eq!(c.display, "7");
        assert!(!c.err);
    }

    #[test]
    fn test_repeated_equals() {
        let mut c = calc();
        c.digit('5');
        c.set_op(Op::Add);
        c.digit('3');
        c.equals(); // 8
        c.equals(); // 连按 =：11
        assert_eq!(c.display, "11");
    }

    #[test]
    fn test_float_formatting() {
        let mut c = calc();
        c.digit('1');
        c.dot();
        c.digit('5');
        c.set_op(Op::Div);
        c.digit('3');
        c.equals(); // 0.5
        assert_eq!(c.display, "0.5");
    }

    #[test]
    fn test_fmt_num() {
        assert_eq!(fmt_num(0.1 + 0.2), "0.3"); // 浮点尾噪清理
        assert_eq!(fmt_num(-0.0), "0");
        assert_eq!(fmt_num(f64::NAN), "错误");
    }

    #[test]
    fn test_negate_and_percent() {
        let mut c = calc();
        c.digit('5');
        c.negate();
        assert_eq!(c.display, "-5");
        c.percent();
        assert_eq!(c.display, "-0.05");
    }

    #[test]
    fn test_clear_entry() {
        let mut c = calc();
        c.digit('1');
        c.set_op(Op::Add);
        c.digit('2');
        c.clear_entry(); // CE 只清当前输入
        assert_eq!(c.display, "0");
        assert_eq!(c.pending_expr(), Some("1 +".to_string()));
        c.digit('5');
        c.equals();
        assert_eq!(c.display, "6");
    }

    #[test]
    fn test_new_calc_after_equals() {
        let mut c = calc();
        c.digit('1');
        c.set_op(Op::Add);
        c.digit('2');
        c.equals(); // 3
        c.digit('7'); // 等号后输入新数字 → 全新算式
        c.equals(); // 单独 7 = 仍为 7
        assert_eq!(c.display, "7");
        assert!(c.last_settled.is_none());
    }

    #[test]
    fn test_unary_square_and_sqrt() {
        let mut c = calc();
        c.digit('5');
        c.apply_unary(|v| v * v);
        assert_eq!(c.display, "25");
        c.apply_unary(f64::sqrt);
        assert_eq!(c.display, "5");
        // 负数开方 → 错误
        c.negate();
        c.apply_unary(f64::sqrt);
        assert!(c.err);
    }

    #[test]
    fn test_unary_with_typed_rhs() {
        let mut c = calc();
        c.digit('1');
        c.digit('2');
        c.set_op(Op::Add);
        c.digit('9');
        c.apply_unary(f64::sqrt); // 12 + 9 按 √ → 12 + 3 = 15
        assert_eq!(c.display, "15");
    }

    #[test]
    fn test_unary_fresh_pending_then_equals() {
        let mut c = calc();
        c.digit('5');
        c.set_op(Op::Add);
        c.apply_unary(|v| v * v); // "5 +" 状态按 x²：显示值 5 → 25
        assert_eq!(c.display, "25");
        c.equals(); // 5 + 25 = 30
        assert_eq!(c.display, "30");
    }

    #[test]
    fn test_unary_inverse_error() {
        let mut c = calc();
        c.digit('0');
        c.apply_unary(|v| 1.0 / v);
        assert_eq!(c.display, "错误");
        assert!(c.err);
    }

    #[test]
    fn test_pending_expr_hidden_after_settle() {
        let mut c = calc();
        c.digit('1');
        c.set_op(Op::Add);
        assert_eq!(c.pending_expr(), Some("1 +".to_string()));
        c.digit('2');
        c.equals();
        assert_eq!(c.pending_expr(), None); // 结算后不再显示待结算提示
    }

    #[test]
    fn test_last_settled_expr() {
        let mut c = calc();
        c.digit('1');
        c.digit('2');
        c.set_op(Op::Add);
        c.digit('3');
        c.equals();
        assert_eq!(c.last_settled, Some("12 + 3".to_string()));
    }

    #[test]
    fn test_group_digits() {
        assert_eq!(group_digits("1234567"), "1,234,567");
        assert_eq!(group_digits("123"), "123");
        assert_eq!(group_digits("1234.5678"), "1,234.5678");
        assert_eq!(group_digits("-0.5"), "-0.5");
        assert_eq!(group_digits("错误"), "错误");
    }

    #[test]
    fn test_display_font_size() {
        assert_eq!(display_font_size("123456789"), 48.0);
        assert_eq!(display_font_size("123456789012"), 38.0);
        assert_eq!(display_font_size("123456789012345"), 30.0);
        assert_eq!(display_font_size("1234567890123456789"), 24.0);
    }

    #[test]
    fn test_pow() {
        let mut c = calc();
        c.digit('2');
        c.set_op(Op::Pow);
        c.digit('8');
        c.equals();
        assert_eq!(c.display, "256");
    }

    #[test]
    fn test_cbrt() {
        let mut c = calc();
        c.digit('2');
        c.digit('7');
        c.apply_unary(f64::cbrt);
        assert_eq!(c.display, "3");
    }
}
