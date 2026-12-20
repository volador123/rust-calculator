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
#[derive(Debug)]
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

impl Default for Calc {
    /// 初始显示屏显示 “0”
    fn default() -> Self {
        Self {
            display: "0".to_string(),
            lhs: None,
            op: None,
            fresh: false,
            last_rhs: None,
            err: false,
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
            let w = ui.available_width() - 24.0; // 显示屏内边距补偿
            let bh = 52.0; // 按钮高度

            // ---- 显示屏 ----
            egui::Frame::NONE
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
                        ui.label(egui::RichText::new(&self.calc.display).size(38.0));
                    });
                });
            ui.add_space(10.0);

            // ---- 按钮区（逐行手排，4 列 × 5 行；egui Grid 不支持跨列，
            // 0 按钮会把整列撑宽，故改用 horizontal 行布局）----
            let item_sp = ui.spacing().item_spacing.x;
            let bw = ((ui.available_width() - 3.0 * item_sp) / 4.0).max(40.0);

            // 第 1 行：C  ±  %  ÷
            ui.horizontal(|ui| {
                if Self::btn_secondary(ui, "C", bw, bh).clicked() {
                    self.calc.clear();
                }
                if Self::btn_secondary(ui, "±", bw, bh).clicked() {
                    self.calc.negate();
                }
                if Self::btn_secondary(ui, "%", bw, bh).clicked() {
                    self.calc.percent();
                }
                if Self::btn_accent(ui, "÷", bw, bh).clicked() {
                    self.calc.set_op(Op::Div);
                }
            });

            // 第 2 行：7 8 9 ×（fn 指针数组让闭包类型统一）
            let keys: [(&str, fn(&mut Calc)); 3] = [
                ("7", |c| c.digit('7')),
                ("8", |c| c.digit('8')),
                ("9", |c| c.digit('9')),
            ];
            ui.horizontal(|ui| {
                for (label, action) in keys {
                    if Self::btn(ui, label, bw, bh).clicked() {
                        action(&mut self.calc);
                    }
                }
                if Self::btn_accent(ui, "×", bw, bh).clicked() {
                    self.calc.set_op(Op::Mul);
                }
            });

            // 第 3 行：4 5 6 −
            let keys: [(&str, fn(&mut Calc)); 3] = [
                ("4", |c| c.digit('4')),
                ("5", |c| c.digit('5')),
                ("6", |c| c.digit('6')),
            ];
            ui.horizontal(|ui| {
                for (label, action) in keys {
                    if Self::btn(ui, label, bw, bh).clicked() {
                        action(&mut self.calc);
                    }
                }
                if Self::btn_accent(ui, "−", bw, bh).clicked() {
                    self.calc.set_op(Op::Sub);
                }
            });

            // 第 4 行：1 2 3 +
            let keys: [(&str, fn(&mut Calc)); 3] = [
                ("1", |c| c.digit('1')),
                ("2", |c| c.digit('2')),
                ("3", |c| c.digit('3')),
            ];
            ui.horizontal(|ui| {
                for (label, action) in keys {
                    if Self::btn(ui, label, bw, bh).clicked() {
                        action(&mut self.calc);
                    }
                }
                if Self::btn_accent(ui, "+", bw, bh).clicked() {
                    self.calc.set_op(Op::Add);
                }
            });

            // 第 5 行：0（占两列宽）  .  =
            ui.horizontal(|ui| {
                if ui
                    .add_sized(
                        [bw * 2.0 + item_sp, bh],
                        egui::Button::new(egui::RichText::new("0").size(22.0)),
                    )
                    .clicked()
                {
                    self.calc.digit('0');
                }
                if Self::btn(ui, ".", bw, bh).clicked() {
                    self.calc.dot();
                }
                if Self::btn_accent(ui, "=", bw, bh).clicked() {
                    self.calc.equals();
                }
            });
        });
    }
}

impl CalculatorApp {
    /// 键盘输入支持：数字、运算符（主键盘与小键盘）、回车（=）、退格、Esc（清空）。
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
            Percent,
        }

        let events: Vec<egui::Event> = ctx.input(|i| i.events.clone());
        let mut done: HashSet<Act> = HashSet::new();

        // 同帧内去重执行
        let mut run = |act: Act, calc: &mut Calc| {
            if done.insert(act) {
                match act {
                    Act::Digit(d) => calc.digit(d),
                    Act::Add => calc.set_op(Op::Add),
                    Act::Sub => calc.set_op(Op::Sub),
                    Act::Mul => calc.set_op(Op::Mul),
                    Act::Div => calc.set_op(Op::Div),
                    Act::Equals => calc.equals(),
                    Act::Dot => calc.dot(),
                    Act::Backspace => calc.backspace(),
                    Act::Clear => calc.clear(),
                    Act::Percent => calc.percent(),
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
                    egui::Key::Num0 => run(Act::Digit('0'), &mut self.calc),
                    egui::Key::Num1 => run(Act::Digit('1'), &mut self.calc),
                    egui::Key::Num2 => run(Act::Digit('2'), &mut self.calc),
                    egui::Key::Num3 => run(Act::Digit('3'), &mut self.calc),
                    egui::Key::Num4 => run(Act::Digit('4'), &mut self.calc),
                    egui::Key::Num5 => run(Act::Digit('5'), &mut self.calc),
                    egui::Key::Num6 => run(Act::Digit('6'), &mut self.calc),
                    egui::Key::Num7 => run(Act::Digit('7'), &mut self.calc),
                    egui::Key::Num8 => run(Act::Digit('8'), &mut self.calc),
                    egui::Key::Num9 => run(Act::Digit('9'), &mut self.calc),
                    egui::Key::Plus => run(Act::Add, &mut self.calc),
                    egui::Key::Minus => run(Act::Sub, &mut self.calc),
                    egui::Key::Slash => run(Act::Div, &mut self.calc),
                    egui::Key::Equals => run(Act::Equals, &mut self.calc),
                    egui::Key::Period => run(Act::Dot, &mut self.calc),
                    egui::Key::Enter => run(Act::Equals, &mut self.calc),
                    egui::Key::Backspace => run(Act::Backspace, &mut self.calc),
                    egui::Key::Escape => run(Act::Clear, &mut self.calc),
                    _ => {}
                },
                egui::Event::Text(t) => {
                    // 全角符号（中文输入法可能转换）
                    match t.as_str() {
                        "＋" => run(Act::Add, &mut self.calc),
                        "－" => run(Act::Sub, &mut self.calc),
                        _ => {}
                    }
                    // 半角与单字符符号；数字由按键事件处理，避免重复输入
                    if t.chars().count() == 1 {
                        match t.chars().next().unwrap() {
                            '+' => run(Act::Add, &mut self.calc),
                            '-' => run(Act::Sub, &mut self.calc),
                            '*' | '×' => run(Act::Mul, &mut self.calc),
                            '/' | '÷' => run(Act::Div, &mut self.calc),
                            '=' | '＝' => run(Act::Equals, &mut self.calc),
                            '.' | '。' | '．' => run(Act::Dot, &mut self.calc),
                            '%' => run(Act::Percent, &mut self.calc),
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
}
