// #![windows_subsystem = "windows"]：在 Release 构建下隐藏 Windows 控制台窗口（Debug 构建保留，便于调试）
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;

fn main() -> eframe::Result<()> {
    // 初始化日志：RUST_LOG=trace 时输出渲染后端的详细诊断信息
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([340.0, 460.0])
            .with_min_inner_size([300.0, 400.0]),
        // 强制使用 wgpu（DirectX 12）渲染：OpenGL 在有虚拟显示驱动的机器上会白屏
        renderer: eframe::Renderer::Wgpu,
        ..Default::default()
    };
    eframe::run_native(
        "Rust 计算器",
        options,
        Box::new(|_cc| Ok(Box::new(CalculatorApp::default()))),
    )
}

// ============ 计算器核心逻辑（与 UI 解耦，便于单元测试） ============

/// 四则运算符
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Op {
    Add,
    Sub,
    Mul,
    Div,
}

impl Op {
    /// 执行运算
    fn apply(self, a: f64, b: f64) -> f64 {
        match self {
            Op::Add => a + b,
            Op::Sub => a - b,
            Op::Mul => a * b,
            Op::Div => a / b,
        }
    }

    /// 运算符显示符号
    fn symbol(self) -> &'static str {
        match self {
            Op::Add => "+",
            Op::Sub => "−",
            Op::Mul => "×",
            Op::Div => "÷",
        }
    }
}

/// 计算器状态机
#[derive(Debug, Default)]
struct Calc {
    /// 当前显示的文本（数字串或“错误”）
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

impl Calc {
    /// 从解析错误状态恢复：清除错误并返回空状态
    fn recover_if_err(&mut self) {
        if self.err {
            self.clear();
        }
    }

    /// 输入一个数字字符
    fn digit(&mut self, d: char) {
        debug_assert!(('0'..='9').contains(&d));
        self.recover_if_err();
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
                self.finish(r);
            }
            (Some(lhs), Some(op)) => {
                // 连按 = ：重复上一次运算
                if let Some(rhs) = self.last_rhs {
                    let r = op.apply(lhs, rhs);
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
    }

    /// 全部清空（C）
    fn clear(&mut self) {
        *self = Calc {
            display: "0".to_string(),
            ..Default::default()
        };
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
        }
    }

    /// 顶部小字提示：显示“lhs op”等待结算的表达式
    fn pending_expr(&self) -> Option<String> {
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
}

impl CalculatorApp {
    /// 普通按钮（返回 Response 以便记录布局 rect）
    fn btn(ui: &mut egui::Ui, label: &str, w: f32, h: f32) -> egui::Response {
        ui.add_sized(
            [w, h],
            egui::Button::new(egui::RichText::new(label).size(22.0)),
        )
    }

    /// 功能键按钮（次要样式）
    fn btn_secondary(ui: &mut egui::Ui, label: &str, w: f32, h: f32) -> egui::Response {
        ui.add_sized(
            [w, h],
            egui::Button::new(egui::RichText::new(label).size(22.0)),
        )
    }

    /// 运算符按钮（强调色样式）
    fn btn_accent(ui: &mut egui::Ui, label: &str, w: f32, h: f32) -> egui::Response {
        let accent = ui.visuals().selection.bg_fill;
        let text = ui.visuals().strong_text_color();
        ui.add_sized(
            [w, h],
            egui::Button::new(egui::RichText::new(label).size(22.0).color(text)).fill(accent),
        )
    }
}

impl eframe::App for CalculatorApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.handle_keyboard(ctx);

        egui::CentralPanel::default().show(ctx, |ui| {
            let w = ui.available_width() - 18.0; // 网格间距补偿
            let bh = 52.0; // 按钮高度
            log::debug!("[布局] panel rect={:?} w={:.1}", ui.max_rect(), w);

            // ---- 显示屏 ----
            let screen = egui::Frame::NONE
                .fill(ui.visuals().extreme_bg_color)
                .corner_radius(8.0)
                .inner_margin(egui::Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.set_min_width(w);
                    // 待结算表达式的小字提示
                    if let Some(expr) = self.calc.pending_expr() {
                        ui.label(
                            egui::RichText::new(expr)
                                .small()
                                .weak()
                                .color(ui.visuals().weak_text_color()),
                        );
                    } else {
                        ui.label(egui::RichText::new(" ").small());
                    }
                    // 主显示行（右对齐、大字号）
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::TOP), |ui| {
                        let text = egui::RichText::new(&self.calc.display).size(38.0);
                        let r = ui.label(text);
                        log::debug!("[布局] 显示屏文字 rect={:?} text={:?}", r.rect, &self.calc.display);
                    });
                });
            log::debug!("[布局] 显示屏 Frame 后 cursor_y={:.1}", ui.cursor().min.y);
            ui.add_space(10.0);

            // ---- 按钮网格（4 列 × 5 行）----
            let _ = screen;
            egui::Grid::new("keypad")
                .min_col_width(w / 4.0)
                .spacing([8.0, 8.0])
                .show(ui, |ui| {
                    // 第 1 行：C  ±  %  ÷
                    if Self::btn_secondary(ui, "C", w / 4.0, bh).clicked() {
                        self.calc.clear();
                    }
                    if Self::btn_secondary(ui, "±", w / 4.0, bh).clicked() {
                        self.calc.negate();
                    }
                    if Self::btn_secondary(ui, "%", w / 4.0, bh).clicked() {
                        self.calc.percent();
                    }
                    if Self::btn_accent(ui, "÷", w / 4.0, bh).clicked() {
                        self.calc.set_op(Op::Div);
                    }
                    ui.end_row();

                    // 第 2 行：7 8 9 ×（fn 指针数组让闭包类型统一）
                    let keys: [(&str, fn(&mut Calc)); 3] = [
                        ("7", |c| c.digit('7')),
                        ("8", |c| c.digit('8')),
                        ("9", |c| c.digit('9')),
                    ];
                    for (label, action) in keys {
                        if Self::btn(ui, label, w / 4.0, bh).clicked() {
                            action(&mut self.calc);
                        }
                    }
                    if Self::btn_accent(ui, "×", w / 4.0, bh).clicked() {
                        self.calc.set_op(Op::Mul);
                    }
                    ui.end_row();

                    // 第 3 行：4 5 6 −
                    let keys: [(&str, fn(&mut Calc)); 3] = [
                        ("4", |c| c.digit('4')),
                        ("5", |c| c.digit('5')),
                        ("6", |c| c.digit('6')),
                    ];
                    for (label, action) in keys {
                        if Self::btn(ui, label, w / 4.0, bh).clicked() {
                            action(&mut self.calc);
                        }
                    }
                    if Self::btn_accent(ui, "−", w / 4.0, bh).clicked() {
                        self.calc.set_op(Op::Sub);
                    }
                    ui.end_row();

                    // 第 4 行：1 2 3 +
                    let keys: [(&str, fn(&mut Calc)); 3] = [
                        ("1", |c| c.digit('1')),
                        ("2", |c| c.digit('2')),
                        ("3", |c| c.digit('3')),
                    ];
                    for (label, action) in keys {
                        if Self::btn(ui, label, w / 4.0, bh).clicked() {
                            action(&mut self.calc);
                        }
                    }
                    if Self::btn_accent(ui, "+", w / 4.0, bh).clicked() {
                        self.calc.set_op(Op::Add);
                    }
                    ui.end_row();

                    // 第 5 行：0（占两列）  .  =
                    let zero_r = ui.add_sized(
                        [w / 2.0, bh],
                        egui::Button::new(egui::RichText::new("0").size(22.0)),
                    );
                    log::debug!("[布局] 0 按钮 rect={:?}", zero_r.rect);
                    if zero_r.clicked() {
                        self.calc.digit('0');
                    }
                    ui.label(""); // 占位，让 0 按钮视觉上跨两列
                    if Self::btn(ui, ".", w / 4.0, bh).clicked() {
                        self.calc.dot();
                    }
                    if Self::btn_accent(ui, "=", w / 4.0, bh).clicked() {
                        self.calc.equals();
                    }
                    ui.end_row();
                });
            log::debug!("[布局] Grid 后 cursor_y={:.1}", ui.cursor().min.y);
        });
    }
}

impl CalculatorApp {
    /// 键盘输入支持：数字、运算符、回车（=）、退格、Esc（清空）
    fn handle_keyboard(&mut self, ctx: &egui::Context) {
        let keys: Vec<egui::Key> = ctx.input(|i| {
            i.events
                .iter()
                .filter_map(|e| match e {
                    egui::Event::Key {
                        key,
                        pressed: true,
                        repeat: false,
                        ..
                    } => Some(*key),
                    _ => None,
                })
                .collect()
        });

        for key in keys {
            match key {
                egui::Key::Num0 | egui::Key::Insert => self.calc.digit('0'),
                egui::Key::Num1 => self.calc.digit('1'),
                egui::Key::Num2 => self.calc.digit('2'),
                egui::Key::Num3 => self.calc.digit('3'),
                egui::Key::Num4 => self.calc.digit('4'),
                egui::Key::Num5 => self.calc.digit('5'),
                egui::Key::Num6 => self.calc.digit('6'),
                egui::Key::Num7 => self.calc.digit('7'),
                egui::Key::Num8 => self.calc.digit('8'),
                egui::Key::Num9 => self.calc.digit('9'),
                egui::Key::Plus => self.calc.set_op(Op::Add),
                egui::Key::Minus => self.calc.set_op(Op::Sub),
                // 文档：egui 无专门的乘除键，用 X 与 / 不适合 key 枚举，这里省略
                egui::Key::Enter => self.calc.equals(),
                egui::Key::Backspace => self.calc.backspace(),
                egui::Key::Escape => self.calc.clear(),
                egui::Key::Period => self.calc.dot(),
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
}
