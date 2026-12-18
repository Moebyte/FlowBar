# FlowBar — Windows 任务栏系统与网络监控（Rust 精简版）

基于 **Rust + Tauri v2 + 原生 Win32 API** 构建的 Windows 10 / 11 任务栏嵌入式系统与网络监控工具，灵感源自 TrafficMonitor，采用**单文件双进程架构**，兼顾极低常驻占用与现代 Fluent 控制面板。

## 核心特性

> 仅支持 **Windows 10 (1809+) / Windows 11 (x64)** · 未来规划详见 [ROADMAP.md](ROADMAP.md)

- **单文件双进程架构**：
  - 默认运行纯 Win32 常驻守护进程（零 Tauri / 零 WebView2，后台仅 7 线程、~29 MB 私有内存、CPU < 0.1%）；
  - 双击任务栏条、点击托盘或右键打开控制面板时按需拉起 `--ui` 子进程渲染高颜值控制面板；**关闭窗口即彻底退出 `--ui`，100% 释放全部 WebView2 内存**。
- **原生 Win32 任务栏嵌入**：直接挂载至 `Shell_TrayWnd`，动态采样任务栏底色（自适应深色、浅色及彩色强调色任务栏），高 DPI 锐利渲染，Explorer 重启自动重连，右键任务栏条即可弹出快捷菜单。
- **浅色 / 深色 / 跟随系统主题**：控制面板与 Windows 原生标题栏自动同步深浅色，含双色渐变面积网速图与环形硬件仪表盘。
- **双模式发行（安装版 & 绿色便携版）**：
  - **NSIS 安装版**：免管理员安装，中英双语向导，自动兼容老版 Win10 WebView2 运行时引导，配置存储在 `%APPDATA%\FlowBar`。
  - **绿色便携版（Portable）**：解压即用，只要程序同目录存在 `portable.txt`（或 `.portable` / `config.toml`），配置与历史流量将自动保存在同目录。
- **一键迁移原版 TrafficMonitor 配置**：在「通用设置」中直接选择原版 `config.ini`，自动迁移任务栏字体、字号、粗体、显示项、布局与纯色/多色风格。
- **免驱动、免管理员指标采集**：
  - 网速（`GetIfTable2`，自动聚合活跃物理网卡或指定单张物理/虚拟网卡）
  - CPU & 物理内存（`GetSystemTimes` / `GlobalMemoryStatusEx`）
  - 磁盘读写速率与活动时间（PDH `PhysicalDisk`）
  - GPU 占用率与温度（NVIDIA 动态加载 `nvml.dll`、AMD 动态加载 `atiadlxx.dll` 均可免管理员直读温度与占用，Intel/其他显卡自动降级至 PDH `GPU Engine`）
  - **低配电脑按需减负**：重型采集器（PDH / GPU 库）按需懒加载并在不需要时自动释放，启动后自动修剪常驻工作集内存
  - 可选对接外部 `LibreHardwareMonitor` HTTP JSON 接口读取 CPU 封装温度
- **历史流量统计**：按日自动持久化记录，支持今日 / 本月 / 近 30 天柱状图与明细统计。

## 本地开发与发行打包

```powershell
# 安装前端依赖
npm install

# 运行后端单元测试
cd src-tauri
cargo test --lib

# 构建正式 NSIS 安装包 + Release 可执行文件
cd ..
npx tauri build --bundles nsis
```

## GitHub 自动发布

仓库已内置 [.github/workflows/release.yml](.github/workflows/release.yml)（使用内置 `GITHUB_TOKEN`，无需手动配置 PAT）。推送版本标签后会自动在 `windows-latest` 构建并发布 **NSIS 安装包**、**Portable 绿色压缩包** 与 **SHA256SUMS.txt** 校验文件：

```powershell
git tag v0.1.0
git push origin v0.1.0
```
