# AndroidMusicDeck · Android 音乐遥控器

> 手机负责播放，电脑负责显示和控制。Windows 桌面上的一个小卡片，遥控 Android 手机里正在放的音乐。
>
> **手机不装任何 App**，靠 Android 自带的无线调试（Wireless ADB）说话。

![AndroidMusicDeck](screenshots/live.png)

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
| 专辑封面 / 动态配色 | 🚧 规划中 | 需要接网易云 / iTunes 搜索接口 |

### 两个踩过的坑（写下来省得后人再踩）

1. **`cmd media_session volume --stream 3 --set N` 会假装成功**
   它打印 `will set volume to index=N` 并返回 0，但 `--get` 读回来还是旧值（AudioService 拒绝 shell 直接设值）。
   可用路径是 `input keyevent 24 / 25`：一次按键 = 一个音量档。档位大小因机型而异（实测某 HyperOS 机器是 **10/档，范围 0..150**），
   所以 core 里先读当前值、算差值、批量按键，再用实测差值反推档位宽度。

2. **Tauri v2 的同步命令跑在主线程**
   一次 `adb.exe` 往返 150~600ms，同步命令期间 UI 线程被占死 → 点一下卡一下、拖动直接失效。
   全部命令改成 `async` + `spawn_blocking`，并把 adb 句柄拆成「控制」和「轮询」两把锁，问题消失。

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

早期版本，功能可用但界面还在做。进度条、封面、动态配色、靠边吸附、托盘都还没上。

## License

MIT
