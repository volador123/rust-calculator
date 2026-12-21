# rust-calculator Win11 完善 & 美化方案

> 2026-12-20 起草 · 基于 v0.1.0(已发布)现状 · egui 0.33 + eframe + wgpu

---

## 一、当前进度盘点

### ✅ 已完成(v0.1.0,均已上远端 + CI 验证)

| 模块 | 内容 |
|---|---|
| 计算引擎 | 四则运算状态机(lhs/op/fresh/last_rhs),连按 = 重复运算,错误态自动恢复,浮点尾噪清理 `fmt_num` |
| 显示屏 | 待结算表达式小字(如 `12 +`)+ 38px 主显示右对齐 |
| 按钮区 | 4 列 × 5 行逐行手排(C/±/%/÷ + 789× + 456− + 123+ + 0.=),0 按钮双列宽 |
| 键盘输入 | 双路径(Key + Text)处理、小键盘支持、全角符号(＋－×÷＝)兼容、同帧 HashSet 去重 |
| 渲染后端 | 强制 wgpu(DirectX 12),解决虚拟显示驱动(OrayIdd)下 OpenGL 白屏 |
| 单元测试 | 7 个测试:加减乘除、连续运算、除零、连按等号、浮点格式、±/% |
| CI/CD | GitHub Actions windows-latest + GNU 工具链,build → test → Release(`permissions: contents: write` 已内置) |
| 发布 | **v0.1.0 已发布**:https://github.com/volador123/rust-calculator/releases/tag/v0.1.0 |

### ⚠️ 待办(小尾巴)

- [ ] `docs/工作流程.md` 本地有、远端无(Contents API 补推即可)
- [ ] git 本地历史与远端不同源(内容已一致,可 `git fetch && git reset --hard origin/main` 归零假脏状态)

---

## 二、差距分析:对比 Win11 原版计算器

| 维度 | Win11 原版 | 当前 v0.1.0 |
|---|---|---|
| 主题 | 深浅色跟随系统,实时切换 | 固定默认主题 |
| 字体 | Segoe UI Variable / 微软雅黑 | egui 内置字体(拉丁风格不符) |
| 按钮 | Fluent 圆角 4px、悬停叠加层、按下反馈 | 默认 egui 平面样式 |
| 强调色 | 运算符列跟随系统强调色 | egui selection 色 |
| 键位 | 5 列:% CE C ⌫ ÷ / 789×√ / 456−x² / 123+1/x / ±0.= | 4 列精简版 |
| 一元运算 | √、x²、1/x | 无 |
| 显示 | 长数字自动缩字号、千位分隔、科学计数 | 38px 固定字号,超长会溢出 |
| 历史记录 | 右侧可折叠面板,Ctrl+H,可点选回填 | 无 |
| 背景材质 | Mica 云母 | 无(纯色) |
| exe 资源 | 图标 + 版本信息 | 默认 egui 图标,无版本信息 |

---

## 三、美化方案(按优先级分三批)

### P1 视觉焕新 —— Win11 Fluent 观感(改动全在 `update()`/`new()`,零新依赖)

1. **深浅色跟随系统**
   - eframe 启动时已跟随系统主题;补运行时监听 `egui::Event::ThemeChanged` 实时切换
   - 为 Dark / Light 各写一套 `Visuals`(Win11 语义色板见下)
2. **Fluent 色板与控件样式**(对齐 WinUI 3 规范)
   - 底色:Dark `#202020` 面板 / Light `#F3F3F3`;悬浮层 `#2D2D2D` / `#FFFFFF`
   - 按钮:`corner_radius(4.0)`,hover 加 8% 白/黑叠加层,active 再加一档,点击波感简化为透明度变化
   - 运算符按钮强调色:默认 Win11 蓝 `#0078D4`(后续 P3 可读系统强调色)
   - 分隔线、weak 文字色按 Win11 灰阶(60% / 40% 不透明度)
3. **字体对齐 Win11**(仅运行时加载系统字体,不打包)
   - 启动时按优先级加载:`C:/Windows/Fonts/segoeui.ttf`(拉丁)→ `msyh.ttc`(中文)→ egui 默认字体兜底
   - 读不到文件(非 Win11 环境)自动回退内置字体,不影响 CI
4. **显示屏升级**
   - 长数字自适应字号:>12 字符从 38px 线性降至 24px,防溢出
   - 数字千位分隔(仅显示层插入,内部解析不变)
   - 表达式小字与主数字间距、右对齐细节对齐 Win11

### P2 功能对齐 —— 键位与交互补齐

1. **5 列布局对齐 Win11 原版**(逐行手排结构不变,只改列数与 fn 表)
   ```
   %   CE  C   ⌫  ÷
   7   8   9   ×  √
   4   5   6   −  x²
   1   2   3   +  1/x
   ±   0   .   =
   ```
   - 第 5 列 √ / x² / 1/x 为一元即时运算(`Calc::apply_unary`)
   - CE(清当前输入)与 C(全清)区分:`Calc::clear_entry()`
   - 窗口默认宽度调至 ~460px 适配 5 列
2. **历史记录面板**
   - `egui::SidePanel::right`,Ctrl+H 切换,结算成功即记录 `expr = result`
   - 点选历史条目回填结果;持久化到 `%APPDATA%/rust-calculator/history.txt`(每行一条纯文本,零新依赖)
3. **键盘映射补齐**:Delete→CE、R→1/x、Q→x²、@→√(对齐 Win11 计算器快捷键)

### P3 锦上添花 —— 系统级融合(实验性,每项独立开关可回退)

1. **Mica 云母背景**:`windows-sys` 调 `DwmSetWindowAttribute(hwnd, 38, &DWMSBT_MAINWINDOW(=2), 4)`,
   配合 `with_transparent(true)` + CentralPanel 透明填充;winit 0.30 下透明与 backdrop 兼容性以 CI 实测为准
2. **系统强调色**:`windows` crate 的 WinRT `UISettings.GetColorValue(UIColorType::Accent)` 读真实强调色,替换固定 `#0078D4`
3. **exe 资源(图标 + 版本信息)**:`assets/icon.ico` + `winresource` + build.rs(GNU 工具链走 windres,CI 若缺 windres 在 build.yml 补一步)
4. **README 成品化**:Win11 风格截图 + 特性表 + 快捷键表

### 明确不做(收益低 / 风险高)

- 自绘标题栏:会失去 Snap Layout(Win11 悬停最大化按钮的布局选择)与原生拖拽细节,得不偿失
- 科学计算/程序员模式:方向偏移,标准计算器先把质感做足

---

## 四、技术要点与风险

| 项 | 要点 |
|---|---|
| API 兼容 | egui 0.33 用 `corner_radius`(非旧版 `rounding`);`FontData::from_owned` 读 ttc 只取第一个 face(msyh.ttc 第一个 face 即常规体,可行);所有 API 细节以 CI 编译结果为准,`cargo check` 本地过一遍再推 |
| 字体加载失败 | 文件不存在 → 保留 egui 默认字体,不 panic |
| Mica 失败场景 | DwmSetWindowAttribute 返回非 0 直接忽略并回退纯色;不影响其余功能 |
| CI 流程 | 沿用《新项目流程模板》:改依赖必 `cargo fetch` 更新 Cargo.lock 一并推送 → gh api Contents PUT 逐文件(5 次重试,显式 `-X PUT`)→ 按 run_id 精确下载 artifact 本地试跑 |
| 发布 | 里程碑打 tag v0.2.0 / v0.3.0,复用 v0.1.0 验证过的 Release 流程(POST git/tags → git/refs) |

---

## 五、实施路线

| 里程碑 | 内容 | 预估(按"改→check→推→CI→试跑"轮次) |
|---|---|---|
| 收尾 | 补推 `docs/`,本地 git 对齐远端 | 1 轮 |
| **v0.2.0** | P1 全部 + P2 的 5 列布局/CE/一元运算 | 2~3 轮 |
| **v0.2.1** | 历史面板 + 持久化 + 快捷键补齐 | 2 轮 |
| **v0.3.0** | Mica / 系统强调色 / exe 图标(按需选做) | 每项 1~2 轮 |

---

## 六、待确认决策点

1. 布局:升级为 Win11 原版 5 列,还是保持当前 4 列精简(仅加 CE/一元运算到现有键位)?
2. P3 项中 Mica、系统强调色、exe 图标,哪些纳入 v0.3?
3. 历史记录是否需要"点选回填"之外的删除单条/清空操作?
