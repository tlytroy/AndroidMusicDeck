# AndroidMusicDeck

在 Windows 上控手机里正在放的音乐 —— **手机不装 App、不给通知读取权限、不用 root**，全部走 ADB。

![播放器](screenshots/screenshot-player.png)

<p align="center">
  <img src="screenshots/screenshot-call.png" width="49%" alt="来电面板">
  <img src="screenshots/screenshot-settings.png" width="49%" alt="设置">
</p>

---

## 它是什么

一只常驻桌面的小卡片：显示手机正在播什么，能切歌、能调手机音量、能给喜欢的歌点爱心、能接电话、能看手机电量和当前输出设备（蓝牙编码 / Wi-Fi 信号）。

- **零手机端安装**：只跑 `adb shell`，读 `dumpsys media_session`，写 `cmd media_session dispatch`
- **不挑播放器**：只要 App 往系统注册了 MediaSession（网易云、QQ 音乐、Spotify、本地播放器…）都能读能控；爱心按钮目前只测试了网易云音乐，其他 App 未测试
- **Rust 核心 + Tauri 2 + React**：约 4 MB 原生程序，目标是"双击即用"，不需要 Python / Node 运行时
- **贴边不碍事**：四边磁吸，鼠标离开自动缩进屏幕，只留一根带把手的边
- **来电能在电脑上接**：手机响铃时卡片秒变来电面板，绿色接听 / 红色拒接；挂断瞬间回到原样
- **颜色跟着封面走**：播放键、进度条、音量条和点亮后的爱心，强调色默认从封面取主色，也能在设置里写死
- **进度随手拖**：拖动底部进度条直接跳转播放位置，拖动时即时预览时间；也支持键盘 ←/→（5 秒）、Shift+←/→（30 秒）、Home/End
- **离线安静待着**：启动没连上手机就把窗口停在设置页，后台不发 adb 请求、不反复扫 mDNS、不闪黑框；手点「发现」或保存地址后才连接，断线后也暂停后台查找

已经不只是"上一首下一首"了：`v0.6.3` 的能力清单在下面。

---

## 能做什么

| 分类 | 能力 |
|---|---|
| 播放控制 | 播放 / 暂停、上一首 / 下一首、手机音量调节（拖滑块或滚轮微调） |
| 喜欢 | 爱心按钮：点一下喜欢 / 再点一下取消，红心状态跟随当前曲目刷新。**目前只测试了网易云音乐**，其他播放器未测试；不支持该动作的播放器不显示爱心 |
| 曲目信息 | 标题、艺人、专辑、所属 App、播放/暂停/缓冲状态 |
| 进度 | 实时播放位置 + 总时长，底部进度条可拖动跳转（点击/拖动，指针跟手；桥接程序调用 `seekTo`，网易云音乐已实测） |
| 封面 | 播放器带专辑封面，同时作为卡片背景虚化铺底 |
| 来电 | 来电弹出的接听 / 拒接面板、可选自动接听（带倒计时）、可选通话勿扰、来电时窗口跳中央 |
| 设备状态 | 手机电量百分比、是否充电（有线 / 无线）、电池温度电压、机型 |
| 音频路由 | 当前输出设备（蓝牙名 / 手机外放）、蓝牙编码（LDAC / AAC / SBC…）、采样率位深、声道 |
| 网络 | Wi-Fi 信号强度、频段、协商速率、协议（ax / ac） |
| 窗口 | 无边框卡片、四边吸附、贴边自动隐藏（留把手）、置顶、记忆位置 |
| 系统 | 托盘菜单（显示/隐藏、上一首、播放暂停、下一首、设置、重新连接、退出）、单实例、开机自启 |
| 连接 | 无线调试地址手填、手动点「发现」枚举 mDNS/adb 设备、多设备下拉切换；启动未连上停在设置页，后台不自动扫描/重连 |
| 外观 | 中文 / English 跟随系统或手动指定、主题色跟封面或自定义 |

---

## 做不到什么（以及为什么）

这些是 ADB 层面的硬限制，不是没写完：

| 需求 | 现状 | 原因 |
|---|---|---|
| 读播放列表 / 队列 / 搜索 | ❌ | MediaSession 的 queue 需要 `MEDIA_CONTENT_CONTROL` 之外的额外权限，且各家 App 大量不填 |
| 来电人姓名 | ❌ | 通讯录查询要 `READ_CONTACTS`；`telephony.registry` 只给号码 |
| 单独调某个 App 的音量 | ❌ | shell 只有流级音量（`input keyevent 24/25`），没有 per-app 通道 |
| 蓝牙耳机电量（左/右/仓） | ❌ | `dumpsys battery` 只有手机电池；耳机数据走厂商私有广播（需要装 App 或用小米/华为自家服务） |
| 锁屏状态下精确控制 | ⚠️ | 走 `input keyevent` 可以，但部分 ROM 会拦 |

想推翻其中某条的，欢迎开 issue 带着 `dumpsys` 输出。

---

## 为什么不是 KDE Connect / MacroDroid

那类方案的思路是"两端都装 App"，能力当然更强，代价是：手机上要装东西、要授予通知读取 / 无障碍 / 电池白名单，还要在后台常驻一个服务。

这个项目的取舍是反过来的：**手机上不留任何东西**，能力边界换"开箱即用"。如果你需要双向传文件、剪贴板同步、通知镜像，那还是 KDE Connect 更合适。

---

## 快速开始

### 1. 手机准备（一次性）

设置 → 关于手机 → 连点"版本号" 7 次 → 开发者选项 → **无线调试** 打开。

> 有线也行：USB 连上后 `adb devices` 里出现设备即可，程序会自动选第一个在线设备。

### 2. 电脑上

1. 下载 [Releases](https://github.com/tlytroy/AndroidMusicDeck/releases) 里的 `AndroidMusicDeck-v*-win64.zip`，解压到任意目录（绿色版，不写注册表）
2. 双击 `AndroidMusicDeck.exe`
3. 启动时没连上手机，窗口会直接停在设置页 → 点「发现」抓无线调试地址（或手填 `192.168.x.x:端口`）→ 保存；已连上时点右上角齿轮可再进设置
4. 手机上先放一首歌，卡片就会跟上了

包内已带 `adb/`（platform-tools 三件套）和 `bridge/`（读时长和封面用），不需要另外装。

---

## 工作原理

三层，全部围绕 ADB：

**1. 读状态**（每 500ms 一次 `adb shell`）

```
dumpsys media_session      → 当前 MediaSession、播放状态、position/uptime、metadata 标题艺人
cmd media_session volume   → 媒体流音量
dumpsys battery            → 电量、充电方式、温度、电压
dumpsys bluetooth_manager  → 当前 A2DP 设备、编码、采样率（需要先切到该设备的 block）
cmd wifi status            → 信号、频段、速率
dumpsys telephony.registry → mCallState / mCallIncomingNumber
```

一次 shell 里用分隔符把几段拼起来跑，省进程启动开销。

**2. 控制**

```
cmd media_session dispatch play|pause|next|previous
input keyevent 24 / 25        → 音量加减（cmd media_session volume --set 是静默无效的坑）
input keyevent 79 / 6         → 接听 / 挂断
cmd notification set_dnd on|off → 通话勿扰
```

**3. 桥接补数（可选）**

`dumpsys` 不给总时长、封面和喜欢状态，但系统自己拿得到（锁屏媒体控件上有）。做法是把一个约 11 KB 的 `classes.dex` push 到手机，用 `app_process` 在 **shell UID** 下跑一次，直接读 `MediaMetadata` 的 `DURATION`、`ALBUM_ART` 和 `USER_RATING`，输出一段 JSON + PNG 到 stdout；点了爱心时，同一个桥接程序会给当前曲目发送「喜欢 / 取消喜欢」动作（目前只实测了网易云音乐的 `com.netease.cloudmusic.STAR`）；拖动进度条时也由它调用当前会话的 `seekTo(position)`（网易云音乐已实测，拖动后播放位置会跟着目标走）：

```bash
adb shell CLASSPATH=/data/local/tmp/deckbridge.dex app_process /system/bin com.deck.Bridge --json   # 时长 / 封面 / 喜欢状态
adb shell CLASSPATH=/data/local/tmp/deckbridge.dex app_process /system/bin com.deck.Bridge --like   # 切换当前曲目的喜欢
adb shell CLASSPATH=/data/local/tmp/deckbridge.dex app_process /system/bin com.deck.Bridge --seek 60000   # 跳到 60 秒（目标以毫秒计，范围由 App 的时长决定）
```

跑完就退出，不留进程、不装包、不给权限。桥接起不来时会自动退回"无封面、无进度条、无爱心"，不影响播放控制。

---

## 配置（便携模式）

配置就在 exe 同目录的 `config.ini`，改完重启生效；界面里的设置面板改的是同一份文件。

```ini
[adb]
path =            ; 留空 = 先找 exe 同目录 adb\adb.exe，再找 PATH
serial =          ; 无线调试地址；留空 = 自动选第一个在线设备
discover = true   ; 点「发现」时是否用 mDNS 找无线调试端口（后台绝不自动扫）
poll_ms = 500     ; 轮询间隔

[window]
always_on_top = true
snap = true       ; 拖到边缘 18px 内吸附
autohide = true   ; 吸附后鼠标离开自动缩进去，只露一条边
lang = auto       ; auto / zh / en
accent = cover    ; cover = 跟封面主色；也可以写 #ff375f

[app]
autostart = false

[call]
enabled = true        ; 来电时弹接听/拒接
auto_answer = false   ; 自动接听
answer_delay = 3      ; 自动接听前等几秒
quiet = true          ; 通话期间勿扰，挂断还原
pop_center = false    ; 来电时窗口跳到屏幕中央偏下
```

---

## 构建

需要：Rust（`x86_64-pc-windows-gnu` target）、Node 18+、pnpm、LLVM-MinGW（提供 `dlltool`/`windres`）、JDK + Android build-tools（只在重新编译 `bridge/Bridge.java` 时需要）。

```bash
# 前端
pnpm install && pnpm exec vite build

# 后端（debug）
cargo build --target x86_64-pc-windows-gnu -p androidmusicdeck

# 便携包（exe + WebView2Loader + adb + bridge）
bash tools/package.sh
```

桥接程序（改了 Java 才需要重跑）：

```bash
javac -source 8 -target 8 -d bridge/out bridge/Bridge.java
d8 --lib $ANDROID_HOME/platforms/android-34/android.jar --output bridge/out bridge/out/Bridge.class
```

---

## 踩过的坑（挑几条最容易复现的）

1. **`cmd media_session volume --set` 是静默无效的**：打印 `will set volume to index=90`、返回 0，但 `--get` 还是原值。只能用 `input keyevent 24/25`，实测每档 ±10。
2. **`dumpsys media_session` 里有多段 `MediaSession` 记录**，第一个 block 常常没有状态甚至属于别的 App；要取 `Media button session` / `active=true` 那段，且 `state=PlaybackState` 必须限定在同一 block 里搜。
3. **`metadata: size=11, description=歌名, 艺人, null`** —— 这是各家把三元组塞进 description 的常见形态，`size` 表示再有几个 key-value 行，但 shell 没有权限读那些 key。想拿 `DURATION` / `ALBUM_ART` / `USER_RATING` 只能走桥接。
4. **透明无边框窗口 + 大 box-shadow = 白底上一圈直角黑边**：窗口尺寸等于卡片尺寸时，外发光会被窗体边缘切出硬边。只留 1px 描边 + 极淡投影。
5. **`position` 是"上报时刻"的位置**，要靠 `/proc/uptime` 和 `updated` 换算成"现在播到哪"；暂停时不能继续外推，否则会算出 `3:53 / 3:53`。
6. **`app_process` 的首行必须是纯 JSON**：`System.out.println` 之外任何 stderr 噪声都会污染解析，落库时按"第一行能 `JSON.parse` 的就用它"。
7. **Tauri 命令返回的是手写 view 结构体**：新增配置项只加进 `Config` 不够，不同步加进 `CfgView` 就会出现"改了配置但界面永远读不到"。
8. **`adb shell` 里多条命令用 `;` 拼**，输出用 `echo @@VOL@@` 这类分隔符切开，比开三次进程快 3 倍。

更多细节见 [`docs/`](docs/)：`PRD.md`（设计取舍）、`ARCHITECTURE.md`（模块与数据流）、`FEATURES.md`（功能清单与验收）、`poc-media-bridge.md`（桥接可行性验证）。

---

## 状态

- ✅ 媒体控制、进度条拖动 seek、喜欢/取消喜欢、设备状态、来电、贴边隐藏、托盘、多设备、中英双语 —— 已在 Xiaomi 15 (HyperOS 2 / Android 15) 上实测（seek 与喜欢目前只测了网易云音乐）
- 🟡 其它 ROM：协议层一样，但蓝牙编码名、勿扰开关、`app_process` 的 SELinux 策略各家不同，欢迎贴日志
- ⬜ 播放列表 / 队列、耳机电量 —— 见上文"做不到什么"

## License

GPL-3.0
