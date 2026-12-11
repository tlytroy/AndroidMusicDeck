# AndroidMusicDeck · 用 ADB 遥控手机音乐

> 手机负责播放，电脑负责显示和控制。Windows 桌面上一张 424×148 的小卡片，遥控 Android 手机里正在放的音乐。
>
> **手机不装任何 App、不 Root、不给任何权限**，只用 Android 自带的无线调试（Wireless ADB）。

<p align="center">
  <img alt="platform" src="https://img.shields.io/badge/platform-Windows%2010%2F11-2b2b33">
  <img alt="android" src="https://img.shields.io/badge/Android-9%2B%20(wireless%20ADB)-3ddc84">
  <img alt="rust" src="https://img.shields.io/badge/Rust-Tauri%202-dea584">
  <img alt="license" src="https://img.shields.io/badge/license-MIT-blue">
</p>

![播放卡片](screenshots/player.png)

![设置页](screenshots/settings-zh.png)

> 截图都是真机实拍：Xiaomi 15 / HyperOS + 网易云音乐，无线 ADB，没有一处演示数据。

---

## 它是什么

- **零手机端安装**：只跑 `adb shell`，读 `dumpsys media_session`，写 `cmd media_session dispatch`
- **不挑播放器**：只要 App 往系统注册了 MediaSession（网易云、QQ 音乐、Spotify、本地播放器…）都能读能控
- **Rust 核心 + Tauri 2 + React**：约 4 MB 原生程序，不需要 Python / Node 运行时
- **贴边不碍事**：四边磁吸，鼠标离开自动缩进屏幕，只留一根把手
- **来电能在电脑上接**：手机响铃时卡片秒变来电面板，绿色接听 / 红色拒接；挂断瞬间回到原样

KDE Connect 那类方案要在手机上装 App、给通知读取权限；这个不用，代价是功能边界更窄（见下）。

---

## 有件事先说清楚：没有进度条，也没有专辑封面

不是没做，是**纯 ADB 拿不到数据**。三条都试穿了：位置拿得到但时长拿不到、封面只在 App 进程里、通知里的 bitmap shell 读不出来。

完整证据链和还没试通的路子写在 [进度条和封面，为什么做不出来](#进度条和封面为什么做不出来)，想看"到底还能不能救"直接跳过去；想帮忙验一条新路子，看 [需要你帮忙](#需要你帮忙adb-还能挖出什么)。

界面上目前是占位图标 + 播放呼吸光，不再搞"外部图源猜封面"那套（猜错了比空着更难看）。

---

## ADB 到底能干什么

这张表是这个项目最有价值的部分——**每条都是在真机上验证过的结论**。

| 想做的事 | 结论 | 依据 |
|---|---|---|
| 读歌名 / 歌手 / 专辑 / 播放状态 | ✅ | `dumpsys media_session` 的 `metadata:` 与 `state=PlaybackState {...}` |
| 上一首 / 暂停 / 下一首 | ✅ | `cmd media_session dispatch next / play-pause / previous` |
| 读媒体音量 | ✅ | `cmd media_session volume --stream 3 --get` |
| 写媒体音量 | ⚠️ 要绕 | `--set N` 会**假成功**（见坑 4），实际得按 `input keyevent 24/25` |
| 拖动进度条 seek | ❌ | `cmd media_session` 只有 `dispatch / volume / list-sessions / monitor`，没有 seek；`MediaController.seekTo` 是 binder，shell 没权限 |
| 播放位置 / 时长 | ⚠️ 位置勉强、时长没有 | `PlaybackState` 没 duration 字段；position 网易云常报 0。详见[下节](#进度条和封面为什么做不出来) |
| 选择播放设备（扬声器/耳机） | ❌ | 需要 `MODIFY_AUDIO_ROUTING`（signature 级）或由播放 App 自己 `AudioTrack.setPreferredDevice`；`cmd audio` / `cmd media_audio` 在 HyperOS 上根本不存在 |
| 连/断某台蓝牙耳机 | ❌ | `cmd bluetooth_manager` 只有 `enable / disable / enableBle / disableBle / factoryReset / wait-for-state`，没有按设备 connect |
| 蓝牙编码 / 采样率 / 位深 | ✅ | `dumpsys bluetooth_manager` 里 `Active:` 那台设备的 `mCodecConfig` |
| 声音当前输出设备 | ✅ | `dumpsys audio` 的 `STREAM_MUSIC.Devices`，再拿 `bluetooth_manager` 的 `Active:` 补名字 |
| 手机电量 / 充电 / 温度 / 电压 | ✅ | `dumpsys battery` 的 `level / plugged / temperature / voltage` |
| Wi-Fi SSID / RSSI / 频率 / 速率 | ✅ | `cmd wifi status` |
| 蓝牙耳机电量 | ❌ | 手机知道（设置里显示 25%），但这个值只在厂商蓝牙栈内存里：`Profile: BatteryService` 是空的、没有 shell 命令、`/data/misc/bluedroid` 不可读。详见 `docs/poc-earbud-battery.md` |
| 来电号码 / 通话状态 | ✅ | `dumpsys telephony.registry` 的 `mCallState`（0 空闲 / 1 响铃 / 2 通话中）与 `mCallIncomingNumber` |
| 接听 / 拒接 | ✅ | `input keyevent 79`（HEADSETHOOK，和耳机线控同一通道）、`input keyevent 6`（ENDCALL）。`cmd telecom` 在 HyperOS 上没有 accept/end 子命令，这条路不存在 |
| 来电人姓名 | ❌ | 联系人库对 shell 不可读，只能显示号码 |
| 读通知内容 / 通知里的封面 | ❌ | shell 不在通知 listener 白名单里，`dumpsys notification` 也不含 bitmap |

---

## 来电接听 / 拒接（0.3）

设置里有一个开关「显示接听/拒接」，**默认关闭**——不接电话的时候界面跟平时一模一样。

打开后：

- 来电时整张卡片换成来电面板：左边 `来电` + 号码，右边绿色接听、红色拒接
- 通话中只留一个红色挂断
- 可选：`自动接听` + `等待 N 秒`（默认 3 秒，倒计时会显示在号码下面）
- 可选：`通话时勿扰`，接通后开 `cmd notification set_dnd on`，挂断还原。注意 `settings put global zen_mode` 是假的，只有 `cmd notification set_dnd` 有效

**边界，别指望太多**：

1. 只对运营商原生通话有效，微信/QQ 那种应用内语音不走这条路
2. 只能显示号码，显示不了来电人姓名（联系人库 shell 读不到）
3. `keyevent 79` 能否在你这个 ROM 上真正接通，得用一通真实来电验证——这也是我唯一没能在你机器上验证的一环
4. 自动接听跑在轮询线程里，靠 `mCallState` 从 0 变 1 触发；如果手机在深睡，可能晚一两秒

---

## 进度条和封面，为什么做不出来

这两件事最容易被人问，也最容易被误以为是"没做"，其实是**纯 ADB 拿不到数据**。这一节把试过的东西都写清楚，省得后面每个提 issue 的人再试一遍。

### 进度条：卡在没有"时长"

要画进度条，需要两个数：**当前位置** 和 **总时长**。

- **当前位置**：勉强有。`dumpsys media_session` 里 `PlaybackState` 有 `position=` 和 `updated=`（开机毫秒），加上 `/proc/uptime` 能做 `pos + (uptime - updated) * speed` 的换算。实测网易云会给值，但**经常是 0 或不刷新**（暂停、切歌瞬间尤其明显）。
- **总时长**：**没有**。`PlaybackState` 结构体里根本没有 duration 字段；`dumpsys` 也不打 `MediaMetadata` 的 `METADATA_KEY_DURATION`（只打 description/artist/album 那几项）。

试过但拿不到时长的路子：

| 尝试 | 结果 |
|---|---|
| `dumpsys media_session` 全文找 duration / `METADATA_KEY_DURATION` | 没有任何输出 |
| `cmd media_session list-sessions` / `monitor` | 只有会话名、包名、状态，没有元数据全量 |
| `dumpsys media.audio_flinger` / `media.audio_policy` | 只有音频流参数，不含曲目信息 |
| `dumpsys notification --noredact` | 通知里有进度条（`android.progress`），但那是通知模板的快照，**播放器不一定同步**，而且 shell 读不到 bitmap 之外的 extras 全量 |
| 请求 MediaSession 的 `MediaMetadata` | shell **有** `MEDIA_CONTENT_CONTROL`（`cmd media_session` 就是它的壳），但没有命令行入口打印全量 metadata；要自编 dex 走 `app_process` |

所以现在的做法是：**不画进度条**。宁可没有，也不做一个"走到一半乱跳"的假进度条。

### 0 安装探测（2026-12-11 复核 · Xiaomi 15 / HyperOS / Android 16）

上面那张表是"命令行看不到"，下面这张是"到底卡在哪"。全部在不装 JDK、不编 dex、不装 APK 的前提下跑出来的：

| 判据 | 命令 | 实测结果 | 结论 |
|---|---|---|---|
| `app_process` 能不能用 | `ls /system/bin/app_process*` | `app_process64` 在，shell(uid=2000) 可执行 | 机制在；**自编代码要 dex**，本机没有 JDK/d8，卡在编译链 |
| 通知里有没有时长 | `dumpsys notification --noredact` | 网易云媒体通知 extras 只有 `title / text / template=MediaStyle / progress=0 / progressMax=0` | 通知**不带**进度，这条路可以彻底放弃 |
| 系统 UI 的时长和封面哪来的 | 锁屏媒体卡 | 显示 `03:10 / 04:15` + 封面 | 能被 SystemUI 渲染出来，就说明数据在 `MediaMetadata` 的 `METADATA_KEY_DURATION` / `ALBUM_ART` 里 |
| shell 有没有读会话的权限 | `cmd media_session list-sessions` / `monitor` | 正常返回会话与状态 | shell **已持有** `MEDIA_CONTENT_CONTROL`；缺的不是权限，是"能跑 Java 去读 MediaMetadata" |
| 耳机电量 | `dumpsys bluetooth_manager` | 能看到 `HeadsetDeviceState[... batteryCharge=3]`（HFP 上报，0–9 档）；但当前 ROSE EarFeel i7 的 `Profile: BatteryService` 段为空、`Active: NULL` | **看协议**：走 HFP 上报的耳机能读，走 LE Audio / 私有协议的读不到 |

**结论修正：进度条和封面是"编译链门槛"，不是"权限门槛"。** 只要能在手机上跑一段自编 Java（dex 推到 `/data/local/tmp`，跑完删掉，依然不装 App），`MediaSessionManager.getActiveSessions()` 返回的 `MediaMetadata` 里大概率就有 `DURATION` 和 `ALBUM_ART`。这条至今没验通，唯一原因是本机没有 `javac`/`d8`。

### 封面：原件只在 App 进程里

- `MediaMetadata` 里 `METADATA_KEY_ALBUM_ART` / `ALBUM_ART_URI` 都不在 `dumpsys` 输出里；
- 通知的大图标（`largeIcon`）确实是封面，但 shell 不在 notification listener 白名单，`dumpsys notification` 只给尺寸不给像素；
- `content://media/external/audio/albumart/...` 只对**本地音乐**有效，流媒体（网易云/QQ 音乐）没有这张表；
- 截图锁屏媒体卡片能抠出 160×160 的封面（`screencap` + 裁切），但要求屏幕亮着、锁屏/通知栏当时正好在显示——不可靠，也难看。

结论：不接第三方封面 API 的前提下，ADB 拿不到封面。这也是本项目的取舍——**不联网查封面、不上传歌名**，所以界面上是占位图标 + 播放呼吸光。

---

## 需要你帮忙：ADB 还能挖出什么？

这个项目的天花板就是 `adb shell` 能看见什么。下面这些是我试过但没打通的，**如果你有新思路，欢迎开 issue 带命令和输出**：

1. **曲目时长**：有没有哪个 ROM / 播放器会把 duration 打进 `dumpsys media_session`、`dumpsys audio` 或 logcat（`adb logcat -b all | grep -i duration`）？不同厂商差异很大，样本越多越好。
2. **封面字节**：`dumpsys notification` 在某些 ROM 上会不会带 `largeIcon` 的 bitmap？或者 `cmd notification` 有没有未公开的子命令能导出通知的 extras？
3. **`app_process` 路线**：Android 自带 `app_process`，理论上可以 `app_process /system/bin com.example.Probe` 跑一个自己编译的 dex，直接调 `MediaSessionManager.getActiveSessions()` 拿全量 `MediaMetadata`（含 duration 和 album art）。这条路**不需要在手机上装应用**（dex 推过去、跑完删掉），但需要 JDK + Android build-tools 编 dex。我这边没验证，因为不想为了 PoC 往系统里塞 JDK/SDK；**如果你环境齐全，这条最有可能一举解决进度条 + 封面**。
4. **免安装的通知监听**：`cmd notification allow_listener` 能不能给一个临时的 shell 侧组件授权？（试过 `allow_listener` 需要组件已安装，纯 shell 不行。）
5. **其他 ROM 的隐藏开关**：HyperOS 上 `cmd media_session` 只有 4 个子命令，AOSP / 三星 / Pixel 上是不是更多？跑一下 `adb shell cmd media_session` 把 usage 贴出来就很有用。

**提交格式建议**：

```bash
adb shell getprop ro.product.model
adb shell getprop ro.build.version.release
adb shell dumpsys media_session | head -80
# 你要证明的那条命令 + 输出
```

> 目标一直没变：**手机上不装任何东西、电脑上只用 adb**。任何需要 root、需要装 APK、需要给通知读取权限的方案，都不在这个项目的范围内（那种事 KDE Connect 已经做了）。

---

## 踩过的坑

### ADB 侧

1. **`dumpsys media_session` 里有多个会话块，必须挑对那个**
   优先取 `Media button session is <pkg>/...` 后面那一块。早期按"第一个 `active=true`"取，结果抓到 telecom 的空会话，UI 直接空白。
2. **状态要解析枚举名，不要解析数字**
   `state=PlaybackState {state=PLAYING(3), ...}`：数字在不同 Android 版本上含义会漂，`PLAYING` 这个字面量稳定。
3. **中文/日文标题会乱码**
   adb 输出是 UTF-8，但 Windows 管道常按本地代码页（GBK）解。core 里 `smart_decode` 先试 UTF-8，失败再回退 GBK。
4. **`volume --set` 会静默失败**
   ```
   $ adb shell cmd media_session volume --stream 3 --set 90
   will set volume to index=90        # 返回 0，看起来成功了
   $ adb shell ... --get
   volume is 38                       # 实际没变
   ```
   可用路径只有 `input keyevent 24/25`。**一次按键 = 一个档**，实测这台机器 **10/档、范围 0..150**（不是所有机型都这样）。所以实现是：读当前值 → 算差值 → 批量按键 → 再读回校验、用实测差值反推档位宽度（最多 3 轮收敛）。
5. **`position` 恒为 0**
   顺带发现 `updated`（elapsedRealtime）也不刷新，所以"用 uptime 换算实时进度"只在部分播放器上成立；v0.2 干脆不画进度线，不显示假进度。
6. **蓝牙编码会读错设备**
   `dumpsys bluetooth_manager` 里有多台已配对设备的 block。必须先用 `Active: XX:...: REDMI Clip Neo` 拿到当前那台的 MAC，再去它的 block 里取 `CodecConfig`。早期直接取第一个 `CodecConfig`，把已断开耳机的 LDAC 显示成了当前编码（实际是 AAC）。
7. **`adb mdns services` 在 HyperOS 上返回空**
   只能拿 `adb devices -l` 兜底；无线调试端口每次重启都会变，所以"发现"是每次现扫，不缓存。
8. **无线调试要 `adb pair`**
   首次必须 `adb pair IP:PORT` + 六位配对码，之后 `adb connect`。程序里没做配对 UI（配对码交互成本高），首次请用命令行。
9. **每条命令都要 `-s <serial>`**
   同时插 USB 又连着无线时，不带 `-s` 一律 `more than one device`。
10. **`adb.exe` 不在 PATH**
    便携包里自带 `adb/` 三件套（`adb.exe` + `AdbWinApi.dll` + `AdbWinUsbApi.dll`），启动时按「exe 同目录 → PATH」顺序探测。

12. **`cmd telecom` 没有接听/挂断**：HyperOS 上 `cmd telecom help` 只有 `set-phone-account-*`、`cleanup-stuck-calls` 之类，没有 `accept-ringing-call` / `end-call`（新一些的 AOSP 才有）。接听只能走 `input keyevent`。
13. **`cmd notification set_dnd` 才是真的**：`settings put global zen_mode 1` 读回来还是 0，看着成功其实没生效。
14. **无线调试端口会变**：`192.168.33.244:42609` 过一夜变成 `:37071`，配置里写死就掉线。好在 `adb mdns services` 这次能列出 `_adb-tls-connect._tcp` 的新端口，程序里的自动发现就是干这个的。

### 透明窗体侧（Windows）

11. **大半径外发光会被窗口边界切成直角黑框**
    `box-shadow: 0 10px 28px` 超出窗口的部分被裁掉，剩下的在浅色桌面上就是一圈硬边。改成 1px 描边 + `0 1px 3px` 的极淡投影。
12. **`decorations: false` 就没有系统关闭键**
    必须自己补：卡片右上角 ×（`hide_window`）+ 托盘「隐藏到托盘」。而且窗口被隐藏后，几何轮询要跳过它（`if !is_visible() { continue; }`），否则鼠标位置会把它 `show()` 回来。
13. **Tauri v2 的同步命令跑在主线程**
    一次 `adb.exe` 往返 150~600ms，同步命令期间 UI 线程被占死 → 点一下卡一下、拖动直接失效。全部改 `async` + `spawn_blocking`，并把 adb 句柄拆成"控制"和"轮询"两把锁。
14. **合成点击的坐标不能按 CSS 算**
    按钮内 padding、DPI 缩放、内容偏移叠起来能差十几个像素。自测时先截图放大定位真实中心，再 `SetCursorPos + mouse_event`，否则点了没反应会误判成"功能坏了"。

---

## 架构

```
crates/media-core/          # 纯 Rust，无 UI 依赖，可单测
  parse.rs                  # dumpsys 文本 → Snapshot / 电量 / 路由 / Wi-Fi
  adb.rs                    # adb 进程封装（每条命令带 -s）
src-tauri/                  # Tauri 2 外壳
  lib.rs                    # 命令、托盘、单实例、调度器
  geometry.rs               # 贴边吸附 / 滑出隐藏 / 位置持久化
  config.rs                 # 便携 config.ini（exe 同目录）
src/                        # React 前端
  components/Player.tsx     # 主卡片
  components/Settings.tsx   # 设置页（点保存自动退回）
  components/DeviceDiag.tsx # 设备诊断（只在设置页）
  i18n.ts                   # zh / en 两套字典，跟随系统
```

数据流：`调度线程` 每 500 ms 跑 `dumpsys media_session` 等命令 → 解析成 `Snapshot` → `emit("snapshot")` → 前端 `setState`。控制命令从 UI 走 `invoke` → `spawn_blocking` → adb。

---

## 构建

需要：Node 20+、pnpm、Rust（Windows 上推荐 `x86_64-pc-windows-gnu` + LLVM-MinGW，免装 MSVC 链接器）。

```bash
pnpm install
pnpm exec vite build                       # 前端 → dist/
cargo build --release --target x86_64-pc-windows-gnu -p androidmusicdeck
bash tools/package.sh                      # 组装 dist/AndroidMusicDeck-v*-win64.zip
```

`tools/package.sh` 会把 exe、`WebView2Loader.dll`、`adb/` 三件套、配置样例和使用说明一起打成一个 zip。

> ⚠️ Windows 上 `WebView2Loader.dll` 必须和 exe 放一起，否则启动直接报找不到 DLL。

---

## 配置（便携模式）

配置写在 **exe 同目录的 `config.ini`**，删掉即恢复默认：

```ini
[adb]
path =                 ; 留空 = 自动探测
serial = 192.168.1.5:41234
discover = true        ; 没有在线设备时用 mDNS 扫无线调试端口

[window]
always_on_top = true
snap = true            ; 拖到屏幕边缘 16px 内自动吸附
autohide = false       ; 贴边后鼠标离开就缩进屏幕
lang = auto            ; auto / zh / en
```

---

## 连接手机

1. 手机：设置 → 开发者选项 → **无线调试**（打开，保持屏幕解锁）
2. 首次配对（命令行做一次就够）：
   ```bash
   adb pair 192.168.1.5:37123     # 手机「使用配对码配对设备」里给的端口和六位码
   adb connect 192.168.1.5:41234  # 无线调试主端口
   ```
3. 电脑端打开 exe → 设置页 → 点「发现」→ 下拉里选设备 → 保存

## 托盘与单实例

- 关窗口（×）只是收进托盘，ADB 轮询不中断
- 托盘左键 = 显示/隐藏；右键菜单：显示 / 隐藏 / 上一首 / 播放暂停 / 下一首 / 设置… / 重新连接手机 / 退出
- 再启动一次 exe 会通过单实例端口（47654）唤起已有窗口，不会开出第二个

## 状态

| 里程碑 | 内容 | 状态 |
|---|---|---|
| M1 | 播放控制、音量、连接管理、托盘、单实例、设置页 | ✅ 0.1 |
| M2 | 电量/温度/电压、输出设备与编码、Wi-Fi 诊断、四边磁吸、开机自启、中英双语 | ✅ 0.2 |
| M3 | 来电接听/拒接面板、来电直出直回、勿扰、多设备下拉 | ✅ 0.3 |
| M4 | 进度条 / 专辑封面（卡在 ADB 能力边界，见下） | ❓ 需要社区一起找路 |

对应版本：[v0.1.0](https://github.com/tlytroy/AndroidMusicDeck/releases/tag/v0.1.0) ·
[v0.2.0](https://github.com/tlytroy/AndroidMusicDeck/releases/tag/v0.2.0) ·
[v0.3.0](https://github.com/tlytroy/AndroidMusicDeck/releases/tag/v0.3.0)

## License

MIT
