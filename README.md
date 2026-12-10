# AndroidMusicDeck · Android 音乐遥控器

> 手机负责播放，电脑负责显示和控制。Windows 桌面上的一个小卡片，遥控 Android 手机里正在放的音乐。
>
> **手机不装任何 App**，靠 Android 自带的无线调试（Wireless ADB）说话。

![AndroidMusicDeck](screenshots/hero.png)

<p align="center">
  <img alt="platform" src="https://img.shields.io/badge/platform-Windows%2010%2F11-2b2b33">
  <img alt="android" src="https://img.shields.io/badge/Android-9%2B%20(wireless%20ADB)-3ddc84">
  <img alt="rust" src="https://img.shields.io/badge/Rust-Tauri%202-dea584">
  <img alt="license" src="https://img.shields.io/badge/license-MIT-blue">
</p>

> 截图来自真机：HyperOS + 网易云音乐，无线 ADB 连接，界面无一处演示数据。

---

## 它是什么

一个常驻 Windows 桌面的迷你播放器：显示当前歌曲、切歌、调音量，全部作用在**手机**上，不是电脑本机播放器。

- **零手机端安装**：只用 `adb shell` 读 `dumpsys media_session`，不装服务、不 Root、不申请通知权限
- **不挑播放器**：只要播放器向系统暴露了 MediaSession（网易云、QQ 音乐、Spotify、本地播放器…）都能被读到和控制
- **Rust 核心 + Tauri 2 + React**：约 4 MB 的 native 程序，无 Python / Node 运行时依赖

KDE Connect 那类方案要在手机上装 App 并给一堆权限；这个不用。

## 能力的边界（先说清楚，别期待错）

| 能力 | 状态 | 说明 |
|---|---|---|
| 读当前歌曲 / 歌手 / 专辑 / 播放状态 | ✅ | `dumpsys media_session` 的 metadata |
| 上一首 / 暂停 / 下一首 | ✅ | `cmd media_session dispatch` |
| 手机媒体音量 读 / 写 | ✅ | 读用 `volume --get`，**写必须走 `input keyevent 24/25`**（详见下文） |
| 播放进度 | ⚠️ 不可靠 | 网易云长期把 `PlaybackState.position` 报成 0，`updated` 时间戳也不刷新 |
| 拖动进度条跳转 | ❌ 无系统接口 | `cmd media_session` 只提供 dispatch / volume / list-sessions / monitor，没有 seek |
| 专辑封面 | ✅ 用户自选 | 把图片拖进窗口（自动裁方）或设置页选图，存成 exe 同目录 `cover.png`；不接任何外部图源 |
| 手机电量 / 充电状态 | ✅ | `dumpsys battery`，60 s 轮询，主窗口角标；温度/电压在诊断页 |
| 声音实际输出设备 | ✅ | `dumpsys audio` 的 `STREAM_MUSIC.Devices` + `bluetooth_manager` 的 `Active:` 补名字；主界面第二行「应用 · 耳机名」 |
| 蓝牙编码 / 采样率 / 位深 | ✅ | `bluetooth_manager` 里**当前激活**那台设备的 `mCodecConfig`；主界面音量条左侧「LDAC 96k/32b」 |
| Wi-Fi 诊断（SSID/RSSI/频率/速率/标准） | ✅ | `cmd wifi status`，30 s 轮询，只在诊断页 |
| 蓝牙耳机电量 | ❌ 读不到 | 手机知道（设置页有 25%），但值只在厂商栈内存；`Profile: BatteryService` 为空、无 shell 命令、`/data/misc/bluedroid` 不可读，见 `docs/poc-earbud-battery.md` |

### 两个踩过的坑（写下来省得后人再踩）

1. **`cmd media_session volume --stream 3 --set N` 会假装成功**
   它打印 `will set volume to index=N` 并返回 0，但 `--get` 读回来还是旧值（AudioService 拒绝 shell 直接设值）。
   可用路径是 `input keyevent 24 / 25`：一次按键 = 一个音量档。档位大小因机型而异（实测某 HyperOS 机器是 **10/档，范围 0..150**），
   所以 core 里先读当前值、算差值、批量按键，再用实测差值反推档位宽度。

2. **Tauri v2 的同步命令跑在主线程**
   一次 `adb.exe` 往返 150~600ms，同步命令期间 UI 线程被占死 → 点一下卡一下、拖动直接失效。
   全部命令改成 `async` + `spawn_blocking`，并把 adb 句柄拆成「控制」和「轮询」两把锁，问题消失。

## 设置面板

点卡片右上角的齿轮，整块切成设置页，改完点「保存」立刻生效并写回 `config.ini`：

- **手机地址**：`ip:端口`，点「发现」会列出 `adb devices` 在线设备 + mDNS 广播到的地址，点一下就填进去
- **adb 路径**：留空自动探测（exe 同目录 `adb\adb.exe` → PATH）
- **mDNS / 置顶**：自动发现开关、窗口是否总是置顶
- 保存后提示「已保存，连上了 / 已保存，暂时没连上」，不用重启

自动连接的优先级：**ini 里记录的地址 → 第一个在线设备 → mDNS 逐个尝试**。
连成功一次就会把地址记进 ini，之后启动直接命中，不需要手填。

## 配置（便携模式）

配置文件是 exe 同目录的 `config.ini`，跟着程序走，不写注册表、不写 AppData。首次启动自动生成带注释的模板（见 `config.ini.example`）。

```ini
[adb]
path =              ; adb 路径，留空自动探测（exe 同目录 adb\adb.exe → PATH）
serial =            ; 无线调试地址 ip:port，留空自动选第一个在线设备
discover = true     ; 掉线时用 mDNS 自动找无线调试端口
poll_ms = 500       ; 状态轮询间隔

[window]
always_on_top = true
```

两条自愈规则：字段缺失 → 该项用默认值启动；整份文件解析失败 → 原文件备份成 `config.ini.bak`，写回模板后继续启动，不会卡在启动黑屏。

## 托盘与单实例

- 托盘菜单：显示播放器 / 上一首 / 播放暂停 / 下一首 / 重新连接手机 / 退出
- 左键单击托盘图标：显示或隐藏播放器
- 点窗口的 X：收进托盘（进程继续跑，轮询不中断）；真退出走托盘菜单的「退出」
- 单实例：再次双击 exe 不会开第二个窗口，而是把已有窗口唤到前台（靠 127.0.0.1:47654 的本地信号，不依赖额外插件）

## 自动重连

掉线后依次尝试：`config.ini` 里的 serial → `adb devices` 第一个在线设备 → `adb mdns services` 里 `_adb-tls-connect._tcp` 广播的地址。

最后一步依赖手机真的在广播 mDNS：部分 ROM（含部分 HyperOS 版本）只在「无线调试」设置页打开时才广播，此时列表为空，前两步仍然有效。也可以手动调 `reconnect` 命令或托盘菜单里的「重新连接手机」。

## 架构

```
Android 手机 ──Wireless ADB──► crates/media-core（Rust，可独立跑 CLI）
                                 │  dumpsys media_session → 解析
                                 │  cmd media_session dispatch / volume
                                 ▼
                            src-tauri（Tauri 2 外壳）
                                 │  500ms 轮询线程 → emit("snapshot")
                                 │  commands: dispatch / set_volume / artwork
                                 ▼
                            React + TS 界面（透明卡片窗口）
```

`crates/media-core` 不依赖 Tauri，可以单独编译当命令行工具用，方便在真机上直接验证协议。

## 踩过的坑（透明窗体的坑，写下来免得重踩）

**1. 卡片外发光在透明窗体里会被硬切成一圈黑框**

`box-shadow` 的大半径模糊一旦超出窗口边界，超出部分被 `overflow` 裁掉，剩下的在浅色桌面上就是一条硬边。表现是"白底上一圈直角黑框"。修法：**别在贴边窗口上用大半径外发光**，只留 1px 描边 + 极淡投影（`0 1px 3px`）立轮廓。

**2. 动态内容重复渲染污染页面**

用 html2canvas 之类做截图/导出时，挂在 `body` 上的 iframe 若不清理，会把渲染结果永久堆在页面里，刷新才消失。用完必须 `iframe.remove()`。

**3. `decorations: false` 就没有系统关闭键**

必须自己补：卡片右上角 ×（`invoke("hide_window")`）+ 托盘「隐藏到托盘」。另外窗口被用户隐藏后，几何轮询要跳过它（`if !win.is_visible() { continue; }`），否则鼠标位置会把它 `show()` 回来。

**4. 合成点击的坐标不能按 CSS 推算**

按盒子尺寸算出按钮中心，实际点击经常打空（按钮内 padding / DPI 缩放 / 内容偏移都会差十几个像素）。正确做法：截图 → 裁剪放大定位真实像素中心 → `SetCursorPos` + `mouse_event`。

## 构建

前置：Windows x64 + [rustup](https://rustup.rs) + pnpm + Rust target `x86_64-pc-windows-gnullvm`（配合 LLVM-MinGW，避免 MSVC 安装）。

```bash
# 1. 前端
pnpm install
pnpm exec vite build

# 2. 桌面程序（界面已打进 exe，不需要 dev server）
cargo build --release --target x86_64-pc-windows-gnullvm -p androidmusicdeck
# 产物：target/x86_64-pc-windows-gnullvm/release/androidmusicdeck.exe
```

## 连接手机

```bash
# 手机：开发者选项 → 无线调试 → 配对
adb pair 192.168.x.x:PAIRING_PORT      # 输入配对码
adb connect 192.168.x.x:PORT
adb devices                            # 看到 <ip>:<port> device 即可
```

程序启动时会从 `adb devices` 里自动挑第一个在线设备；也可以写进配置文件指定。

## 目录

```
crates/media-core/     Rust 核心：ADB 调用、dumpsys 解析、音量档位适配
src-tauri/             Tauri 外壳：窗口、轮询线程、命令
src/                   React 界面：卡片、封面、进度、音量、控制按钮
```

## 状态

M1 已完成：媒体会话读写、音量、封面自选、设置面板、托盘、单实例、便携配置、自动重连（`v0.1.0`）。
M2 已完成：把「手机本机状态」纳入正式范围——电量（主窗口）+ 声音输出路由（主窗口）+ Wi-Fi/编码/温压（诊断页），由同一个 Rust 调度器统一轮询、命令合并、变化才推。

计划与验收都在仓库里：

| 文档 | 内容 |
|---|---|
| [`docs/PRD.md`](docs/PRD.md) | v0.1 产品需求（范围、排除项、非功能指标、里程碑） |
| [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) | 技术设计（解析层 / 调度层 / 事件契约 / 风险） |
| [`docs/FEATURES.md`](docs/FEATURES.md) | 功能清单（已完成 / 待做 / 明确排除，逐项带证据） |
| [`docs/ACCEPTANCE.md`](docs/ACCEPTANCE.md) | 验收标准（每条都有命令与期望值） |
| [`docs/poc-media-bridge.md`](docs/poc-media-bridge.md) | 媒体侧能力实测（会话、进度、音量、封面的边界） |
| [`docs/poc-system-info.md`](docs/poc-system-info.md) | 系统信息实测（音频路由、电量、网络、体积与时延） |
| [`docs/poc-earbud-battery.md`](docs/poc-earbud-battery.md) | 耳机电量为什么读不到（手机知道，但不给 shell） |

## License

MIT
