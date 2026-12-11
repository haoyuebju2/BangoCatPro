# BangoCatPro

基于 [ayangweb/BongoCat](https://github.com/ayangweb/BongoCat)（v2.4.1，纯 Rust + GPUI 原生桌面端）二次开发的个人功能增强版，重点补齐了**实时按键对话气泡**、**实时 KPS/CPM 手速统计**、**本地按键统计面板**以及 **Windows 远程桌面 / UAC 管理员启动体验**。

---

## 新增与增强功能

### 1. 桌宠右侧实时按键对话气泡（双样式 · 可开关）
- 在 **设置 → 模型窗口** 中可随时开启或关闭 **实时按键气泡**，关闭或空闲时不产生额外渲染开销。
- 直接合成在桌宠 HUD 右侧的漫画风对话气泡（带左侧指向小尖角，无需额外窗口，自适应高 DPI 与深浅桌面背景，停留约 1.5 秒后平滑淡出）。
- 支持两种显示样式自由切换：
  - **当前按键**：单条显示当前按下的按键或组合键（如 `Ctrl + S`，自动合并修饰键）。
  - **最近按键**：横向保留最近 5 个按键胶囊（如 `Ctrl + C`、`Ctrl + V`、`Enter`），最新按键高亮显示。

### 2. 实时输入手速统计（KPS / CPM 与峰值）
- 基于单调时钟滑动窗口实时计算：
  - **当前 KPS**（最近 1 秒按键数）
  - **当前 CPM**（最近 60 秒按键数）
  - **今日最高 KPS** 与 **历史最高 KPS**（自动持久化）
- 在设置窗口的 **按键统计** 页面顶部以 4 张卡片实时展示。
- 可在 **设置 → 模型窗口** 中独立开启 **实时输入手速** 开关，在桌宠窗口右下角显示实时手速角标（`KPS · CPM · Max`），停止输入后自动归零休眠。

### 3. 多维度与单键输入统计（「按键统计」页面）
- 设置窗口新增 **按键统计** 页面，支持 **今日 / 24 小时 / 近 7 天 / 近 30 天 / 全部累计** 五档时间范围：
  - **今日 / 24 小时**：按小时键鼠堆叠柱状图（24 小时视图支持跨零点滚动拼接），支持单击单小时或 `Shift + 点击` 连续时段下钻。
  - **近 7 天 / 近 30 天**：按天键鼠堆叠柱状图，支持单击或 `Shift + 点击` 连续日期下钻。
  - **全部累计**：最近 53 周日历活动热力图（超 53 周可按段展开并共用同一色阶对比，支持悬停明细与 `Shift + 点击` 连续日期区间筛选）。
- 内置标准 ANSI 键盘热力图、鼠标各键分布、Top 10 高频按键排行，以及带二次确认的数据重置功能。
- 统计数据仅以按天/按小时聚合计数形式保存在本地环境隔离的 `input-stats.json` 中，**不记录任何真实按键序列、剪贴板或输入文本**。

### 4. Windows 远程桌面（RDP / Remote Desktop Manager）键盘捕获修复
- 保持 Raw Input 为主输入路径，同时在 Windows 端补充只读低级键盘钩子（`WH_KEYBOARD_LL`），并与 Raw Input 精确去重。
- 监控前景窗口与子焦点（`GetGUIThreadInfo`）变化，切换到 `mstsc` 或 Remote Desktop Manager 内嵌 ActiveX 远程桌面（`MsTscAx`）会话时自动重挂钩子，解决远程桌面窗口内不触发桌宠动作与按键统计的问题。

### 5. Windows 双击默认尝试管理员启动（UAC）
- Windows 下普通双击运行应用时，会在创建窗口前自动通过 UAC（`ShellExecuteW("runas")`）尝试以管理员身份启动，确保全局键鼠、提权窗口及远程桌面捕获开箱生效。
- 在 UAC 提示中点击「否」会自动以普通权限继续运行，不死循环；命令行也可传入 `--no-elevate` 跳过自动提权。

### 6. 多语言同步与配置向后兼容
- 所有新增界面开关、标签与统计文案已同步全部 9 种内置语言（`zh-CN`、`zh-TW`、`en-US`、`ar-SA`、`fr-FR`、`ko-KR`、`pt-BR`、`ru-RU`、`vi-VN`）。
- 新增配置项均提供默认值（`#[serde(default)]`）并已同步更新 JSON Schema，可直接平滑读取旧版 `config.json`。

---

## 功能入口速查

| 功能 | 入口位置 |
| --- | --- |
| 实时按键对话气泡（开关 + 当前按键 / 最近按键样式） | 设置 → **模型窗口** → 实时按键气泡 |
| 桌宠右下角实时手速角标（开关） | 设置 → **模型窗口** → 实时按键气泡 → 实时输入手速 |
| 实时 KPS / CPM、按小时与 24h 柱状图、53 周热力图、键盘热力图、Top 10 排行 | 设置 → **按键统计** |

---

## 本地构建与打包（Windows x64）

```powershell
# 构建独立 Release 可执行文件（输出到 target/release/bongocat-app.exe）
cargo build --locked -p bongocat-app --release

# 生成本地 NSIS 安装包（输出到 target/package/）
cargo run --locked -p bongocat-packaging -- --environment development --formats nsis
```

---

## 致谢与许可

- 上游项目：[ayangweb/BongoCat](https://github.com/ayangweb/BongoCat)
- 模型与行为参考：[MMmmmoko/Bongo-Cat-Mver](https://github.com/MMmmmoko/Bongo-Cat-Mver)
- 本仓库自有代码遵循 [Apache-2.0](LICENSE) 协议；内置 Live2D Cubism Core 及预置模型素材受 Live2D 官方许可约束，请勿在未取得相应授权的情况下公开发布含受限二进制的安装包。
