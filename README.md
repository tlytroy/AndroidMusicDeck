# AndroidMusicDeck

**在 Windows 桌面上，掌控手机里正在播放的声音。**

一只常驻桌面的小卡片：手机不用装 App、不用 root、不用给通知读取权限，只靠 ADB 就能切歌、调音量、拖进度条、点红心、接电话，还能顺手看手机电量、蓝牙编码和 Wi-Fi 信号。

![AndroidMusicDeck 播放器](screenshots/screenshot-player.png)

<p align="center">
  <img src="screenshots/screenshot-call.png" width="49%" alt="来电接听面板">
  <img src="screenshots/screenshot-settings.png" width="49%" alt="设置与设备状态">
</p>

> ## 🎉 v0.6.3 新进展：进度条可以拖了！
>
> 以前它只能“看”播放到哪；现在可以**直接拖动底部进度条**跳到任意位置：拖的时候时间实时预览、圆点跟手，松手后手机端立即跳转并继续播放。也可以用键盘 `←` / `→`（5 秒）、`Shift + ←/→`（30 秒）、`Home` / `End`。
>
> 这不是换了一个普通播放器，而是继续坚持 **手机端零安装**：由随包的小桥接程序在 shell 会话里调用媒体会话的 `seekTo`。目前已在 **Xiaomi 15（HyperOS 2 / Android 15）+ 网易云音乐**真机验证通过；更多 App 的适配见下方[路线图](#接下来的开发路线)。

**当前版本：`v0.6.3`** · [下载最新版](https://github.com/tlytroy/AndroidMusicDeck/releases) · [GPL-3.0](LICENSE)

---

## 目录

- [它是什么](#它是什么)
- [现在能做什么](#现在能做什么)
- [高光时刻：进度条终于能拖了](#高光时刻进度条终于能拖了)
- [开发历程](#开发历程)
- [快速开始](#快速开始)
- [工作原理](#工作原理)
- [配置](#配置)
- [构建](#构建)
- [踩过的坑](#踩过的坑)
- [接下来的开发路线](#接下来的开发路线)

---

## 它是什么

起点很简单：我想在电脑上有一个顺眼的小控制器，能控制手机正在放的音乐，不想为了“上一首 / 下一首”在手机里再装一个要求一堆权限的 App。

于是有了 AndroidMusicDeck —— **Rust 核心 + Tauri 2 + React + 原生 WebView2** 的 Windows 桌面小组件，大约 4 MB 的原生程序，绿色便携，不需要 Python / Node 运行时。

几个最特别的地方：

- **手机端零安装、零 root**：日常控制只跑 `adb shell`；需要时长 / 封面 / 红心 / 跳转进度时，也只是把随包带的一个约 15 KB 的 `classes.dex` 临时推到手机、以 `app_process` 跑完即退，不装 APK、不留常驻进程
- **不是“电脑音乐播放器”**：它接管的是手机正在播放的音频，声音只从手机出来，电脑只是那个好看的遥控器
- **从“能用”卷到“顺眼”**：圆角同心、无边框透明卡片、四边磁吸、离开自动收进屏幕边、鼠标贴边又滑回来、电量 / 关闭靠右上、强调色跟着专辑封面走
- **离线也安静**：没连手机时停在设置页，后台不反复调用 adb、不狂扫 mDNS、不闪黑框；点「发现」或保存地址后才连接
- **来电也不慌**：手机响铃时卡片秒变来电面板，绿色接听 / 红色拒接；挂断后回到原来的界面

---

## 现在能做什么

| 分类 | 能力 | 状态 |
|---|---|---|
| 播放控制 | 播放 / 暂停、上一首 / 下一首、媒体滑块音量 / 滚轮微调 | ✅ 真机常用 |
| **进度跳转** | **点击 / 拖动底部进度条任意跳转，拖动时即时预览；键盘微调** | ✅ **v0.6.3，小米 15 + 网易云实测** |
| 曲目信息 | 标题、艺人、专辑、所属 App、播放 / 暂停 / 缓冲状态 | ✅ 真机常用 |
| 歌曲喜欢 | 爱心按钮：点亮喜欢、再点取消；红心状态跟随曲目刷新 | ✅ 仅网易云音乐专门适配 |
| 封面 | 锁屏同源专辑封面；封面虚化铺底；强调色默认跟随封面主色 | ✅ |
| 来电 | 来电弹出接听 / 拒接面板；可选自动接听倒计时、通话勿扰、来电时跳到屏幕中央 | ✅ 真机验证 |
| 设备状态 | 手机电量百分比、充电状态 / 充电方式、电池温度 / 电压、机型 | ✅ |
| 音频路由 | 当前输出设备（蓝牙名 / 外放）、LDAC / AAC / SBC 编码、采样率 / 位深、声道 | ✅ |
| 网络 | Wi-Fi 信号强度 / 频段 / 协商速率 / 协议 | ✅ |
| 窗口 | 无边框卡片、四边吸附、贴边隐藏留把手、置顶、记忆位置 | ✅ |
| 系统 | 托盘菜单（显示 / 隐藏、上一首、播放暂停、下一首、设置、重新连接、退出）、单实例、开机自启 | ✅ |
| 连接 | 手填无线调试地址、手动点「发现」、多设备下拉；离线不自动扫描 | ✅ |
| 外观 | 中文 / English 跟随系统或手选；主题色跟随封面或自定义 | ✅ |

> **适配范围说明（实话实说）**：基础的媒体会话读取和控制按 Android 标准协议实现；但目前完整实测主要在 **Xiaomi 15**（历史版本主要在 HyperOS 2 / Android 15 验证，2026-12-18 的路由只读探针在 HyperOS 4.0 / Android 17 上）。**喜欢取消、拖动跳转**目前只对 **网易云音乐**完成了真机验证；其它 App 可能需要单独适配，清单见[路线图](#接下来的开发路线)。

### 还没做的能力（只记录当前实测范围，不替别的播放器下结论）

下面这些在 **v0.6.3 + 网易云音乐**上没有接通，**仅代表这一次实测的 App / 版本 / 机型**，不是 Android 或 MediaSession 的普遍上限，也没有写死成“永远不做”。换一个播放器，它完全可能把这些信息放进自己的 `MediaMetadata`、`PlaybackState`、队列或 `custom actions` 里 —— 以后接入时逐个播放器实测，再按结果适配：

| 能力 | 当前实现 | 网易云音乐上观察到的现象 | 其它播放器 |
|---|---|---|---|
| 歌词正文 | ⬜ 未实现 | 当前会话的 `MediaMetadata` 没有歌词正文；自定义动作里的 `lyric` 只是一个打开歌词页的入口，不是文本内容 | 未测；不排除某些播放器会在 metadata / extras / 通知 / 自有接口里提供 |
| 歌单 / 播放队列 | ⬜ 未实现 | 之前的 `QueueProbe` 查 `MediaSession.getQueue()` 对网易云返回空队列，没有可用的下一首列表 | 未测；不少本地播放器可能把 queue 填进会话，值得以后逐一探测 |
| 播放顺序 / 循环模式 | ⬜ 未实现 | 只看到名为 `播放模式` 的自定义动作，`mExtras` 内容没解析、当前模式（顺序 / 随机 / 单曲循环）没验证、也没有切换入口 | 未测；有的播放器可能在 extras 或自定义动作里暴露，以后按 App 适配 |
| 收藏（加入歌单 / 收藏夹） | ⬜ 未实现 | 会话里能看到 `收藏` 自定义动作名，但未解析、未接通 | 未测；和「红心喜欢」是两个不同动作，不能混为一谈 |

> 记录这些是为了**不误导用户、也不误导以后的自己**：例如“网易云没把歌词放进媒体会话”应该写成“网易云在 v某 / 本次测试中没有返回”，而不是“ADB 读不到歌词”。将来每换一个播放器，都单独测、单独记，能做的就做。

---

## 高光时刻：进度条终于能拖了

这是整个项目里最值得记下来的一段。

最开始我以为“拖进度条”是最基本的功能，结果查完 ADB 文档发现：`cmd media_session` 只提供了 `dispatch`（播放 / 暂停 / 上一首 / 下一首…），**根本没有 `seek <毫秒>` 子命令**。我们在 README 里甚至一度把它写进了“做不到什么”。

但进度条明明显示在手机锁屏上，说明系统里一定有这个能力，只是普通的 `adb shell` 没把它露出来。继续往下挖：

1. `dumpsys media_session` 只给标题 / 艺人 / 播放状态和 `position` / `updated`，拿不到总时长、封面、喜欢状态；这些字段都在 `MediaMetadata` 里，shell 默认没权限读；
2. 于是写了一个**只依赖 Android 系统 API 的单文件 Java 小桥接**（`bridge/Bridge.java`），通过 `app_process` 在手机 shell 身份下运行、反射拿到当前活跃的 `ISessionController`；
3. 先打通了 `DURATION`、`ALBUM_ART`、`USER_RATING` —— 封面和时长回来了，爱心也能点亮 / 取消了；
4. 最后试着从控制器里调用 `seekTo(position)`：**成功了！** 现在拖动时界面先本地实时预览，松手才发一次命令；随后用“乐观显示 + 回读校验”等手机端的真实位置跟上，不会每移动一个像素就骚扰一次手机；
5. 手感也补全了：点击进度条任意位置、拖动圆点跟手、键盘微调、无障碍 `role="slider"` / `aria-valuenow`。

> 从“README 明确写着做不到”到“鼠标一拖，歌就从那里继续放”，这是这个项目最像魔法的一刻，也是“坚持手机端零安装”没有妥协的结果。

---

## 开发历程

完整细节和踩坑记录见 [docs/DEVLOG.md](docs/DEVLOG.md)。这里放一条主线：

| 时间 | 版本 / 阶段 | 发生了什么 |
|---|---|---|
| 12-10 | 原型 → **v0.1.0** | 先用 Python 验证思路 → 改用 Rust + Tauri 2 + React 重写，命名为 **AndroidMusicDeck**；打通 `dumpsys media_session` 播放控制、`input keyevent` 音量（发现 `--set` 是静默无效的坑）；加上便携 `config.ini`、设置面板、托盘、单实例、mDNS、便携包；确定项目边界并写了首批 ADB 能力探测报告 |
| 12-10 | **v0.2.0** | UI 集中打磨：透明无边框、四边磁吸、贴边隐藏与拉手、无关闭框 bug 修复为右上角 `×` + 托盘隐藏、开机自启、`--hidden` 静默启动、圆角 / 按钮 / 图标居中；同时补齐电量、音频路由、Wi-Fi 等 M2 设备状态 |
| 12-10 | **v0.3.0** | 来电功能上线：`telephony.registry` 读来电状态与号码，卡片秒变接听 / 拒接面板；可选自动接听倒计时、通话勿扰、来电强制弹出并跳到中央；修复切换动画的残留问题 |
| 12-11 | **v0.4 / v0.5.0** | **关键突破：`app_process` 桥接**。从 ADB 拿不到的总时长、专辑封面、`USER_RATING` 全部读到了；UI 重排：封面 + 虚化背景、进度行、圆角同心、电量 / 关闭靠右上，音量条缩短到 75%；**主题色跟随封面主色**、设置页重写、首次运行屏幕居中、多设备下拉、中英双语 |
| 12-16 | **v0.6.0** | 爱心喜欢功能：发现真正要发的是动作值 `com.netease.cloudmusic.STAR` 而不是显示名 `like`；真机上空心 ↔ 红心、`USER_RATING` 与图标同步变化；顺带修复来电面板被后写 CSS 覆盖的回归 |
| 12-16 | **v0.6.1** | 修一个很隐蔽的状态问题：设置页保存后主轮询还拿着旧 `Config`，导致来电开关不立即生效；改成 `Mutex<Config>` 统一读最新值，真机来电复测通过 |
| 12-17 | **v0.6.2** | 用户在后台没连手机时发现疯狂扫设备、弹黑框 → 改成离线 = Idle：后台不跑 adb、不自动 mDNS / 重连，启动没连上停在设置页，只有手点「发现」或保存地址才手动连接 |
| 12-18 | **v0.6.3** | **可拖动进度条**！桥接新增 `--seek <ms>` → `ISessionController$Stub$Proxy.seekTo`；真机拖到 25% 位置，手机端从 87 秒跳到约 65 秒并继续播放；README / 发布包 / 截图文案全部同步 |

### 一路学到的事

1. **`cmd media_session volume --set` 打印“will set volume”却静默无效**，真正能改音量的是 `input keyevent 24 / 25`（实测每档 ±10）。
2. **`dumpsys media_session` 是多段 block**，要找 `Media button session` / `active=true` 的那段，而且状态必须在同一 block 里配对。
3. **`PlaybackState.position` 是“上报那一刻”的位置**：要用 `/proc/uptime` 和 `updated` 外推；暂停时不能继续外推。
4. **`app_process` 输出必须是干净 JSON**：任何 stderr / 日志混入都会毁掉解析；要按行找最后一个 JSON。
5. **Tauri 命令返回的是手写 `CfgView`**：新增配置字段只加到 `Config` 不够，忘记加进 `CfgView` 就会出现“保存了但界面永远读不到”。
6. **透明无边框窗口的坑**：大 `box-shadow` 在窗体边缘会被切出一圈直角黑边；贴边隐藏漏出太窄只见圆角；动态窗口记得检查 `IsWindowVisible`，否则隐藏后还会被自己弹回来。
7. **真机体验比“代码能编过”重要**：按钮被 flex 压扁、电量 / 关闭不放右上、背景虚化盖住文字、按钮颜色没跟封面……这些都不是单元测试能发现的，是一个个截图盯出来的。

---

## 快速开始

### 1. 手机准备（一次性）

设置 → 关于手机 → 连点「版本号」7 次 → 开发者选项 → **无线调试** 打开，记下 IP 和端口。

> 有线也可以：USB 连上并在手机确认调试授权即可。
>
> 程序不需要在手机安装任何 APK；桥接程序 `bridge/Bridge.java` 只是随 Windows 包附带的可执行数据，运行时通过系统自带的 `app_process` 临时调用。

### 2. 电脑上

1. 到 [Releases](https://github.com/tlytroy/AndroidMusicDeck/releases) 下载最新的 `AndroidMusicDeck-v*-win64.zip`，解压到任意目录（绿色版，不写注册表）
2. 双击 `androidmusicdeck.exe`
3. 启动时没连上手机，窗口会直接停在设置页：点「发现」抓无线调试地址（或手填 `192.168.x.x:端口`）→ 保存。已经连上时，点右上角齿轮可以进设置
4. 在手机上放一首歌，卡片就跟上了

包内已经包含 `adb/`、`bridge/classes.dex` 和 `WebView2Loader.dll`，不需要另外安装。

---

## 工作原理

整个程序围绕 ADB 分三层：

### 1. 读状态（约每 500 ms 一次 `adb shell`）

```
dumpsys media_session      → 当前 MediaSession、播放状态、position/uptime、标题/艺人
cmd media_session volume   → 媒体流音量
dumpsys battery            → 电量、充电方式、温度、电压
dumpsys bluetooth_manager  → 当前 A2DP 设备、编码、采样率
cmd wifi status            → 信号、频段、速率
dumpsys telephony.registry → mCallState / mCallIncomingNumber
```

把多条命令用分隔符拼在一次 shell 调用里，省下多次进程启动的开销。

### 2. 控制

```
cmd media_session dispatch play|pause|next|previous
input keyevent 24 / 25       → 音量加减
input keyevent 79 / 6        → 接听 / 挂断
cmd notification set_dnd on|off → 通话勿扰
```

### 3. 桥接补数（可选）

`dumpsys` 不给总时长、封面和喜欢状态；这些系统自己拿得到（锁屏媒体控件上有）。`bridge/Bridge.java` 会被编译成约 15 KB 的 `classes.dex`，推送到 `/data/local/tmp/deckbridge.dex`，通过 `app_process` 以 shell 身份运行一次，直接读 `MediaMetadata`，并支持发喜欢动作与 `seekTo`：

```bash
adb shell CLASSPATH=/data/local/tmp/deckbridge.dex app_process /system/bin com.deck.Bridge --json        # 时长 / 封面 / 喜欢状态
adb shell CLASSPATH=/data/local/tmp/deckbridge.dex app_process /system/bin com.deck.Bridge --like        # 切换当前曲目的喜欢（已测：网易云）
adb shell CLASSPATH=/data/local/tmp/deckbridge.dex app_process /system/bin com.deck.Bridge --seek 60000  # 跳到 60 秒（毫秒，已测：网易云）
```

跑完就退出，不留进程、不装包、不授予常驻权限。桥接不可用时，界面自动退回“占位封面、无进度时长、无爱心、进度条不可拖”，播放 / 音量 / 切歌不受影响。

---

## 配置

配置就在 exe 同目录的 `config.ini`；界面里的设置面板写的是同一份文件（设置保存后立即生效）。

```ini
[adb]
path =            ; 留空 = 先找 exe 同目录 adb\adb.exe，再找 PATH
serial =          ; 无线调试地址；留空 = 不自动乱找，启动停在设置页
discover = true   ; 点「发现」时是否用 mDNS 找无线调试端口（后台绝不自动扫）
poll_ms = 500     ; 轮询间隔

[window]
always_on_top = true
snap = true       ; 拖到边缘 18px 内吸附
autohide = true   ; 吸附后鼠标离开自动缩进屏幕，只露一条边
lang = auto       ; auto / zh / en
accent = cover    ; cover = 跟封面主色；也可以写 #ff375f

[app]
autostart = false

[call]
enabled = true        ; 来电时弹接听 / 拒接
auto_answer = false   ; 自动接听
answer_delay = 3      ; 自动接听前等待秒数
quiet = true          ; 通话期间勿扰，挂断还原
pop_center = false    ; 来电时窗口跳到屏幕中央偏下
```

---

## 构建

需要：Rust（`x86_64-pc-windows-gnu` target）、Node 18+、pnpm、LLVM-MinGW（`dlltool` / `windres`）、JDK + Android build-tools（仅重新编译 `bridge/Bridge.java` 时需要）。

```bash
# 前端
pnpm install && pnpm exec vite build

# 后端（debug）
cargo build --target x86_64-pc-windows-gnu -p androidmusicdeck

# 发布 + 便携包（exe + WebView2Loader + adb + bridge）
cargo build --release --target x86_64-pc-windows-gnu -p androidmusicdeck
bash tools/package.sh
```

修改桥接 Java 后重新生成 dex：

```bash
javac --release 11 -encoding UTF-8 -d bridge/out bridge/Bridge.java
d8 --lib $ANDROID_HOME/platforms/android-34/android.jar --output bridge/out bridge/out/com/deck/Bridge.class
```

---

## 踩过的坑

更多见 [docs/DEVLOG.md](docs/DEVLOG.md)。

1. **`cmd media_session volume --set` 静默无效** → 只能 `input keyevent 24/25`。
2. **`dumpsys media_session` 首段常常不是活跃会话** → 必须找 `Media button session` / `active=true` 并在同 block 内匹配。
3. **`metadata: description=歌名, 艺人, null` 只是摘要** → 时长 / 封面 / `USER_RATING` 要从桥接读。
4. **进度条拖动**：一开始以为 `cmd media_session` 没有 seek 就永远做不了 → 通过桥接反射 `ISessionController$Stub$Proxy.seekTo` 打通；抓 Binder 时要注意 `seekTo(long)` 与 `seekTo(String,long)` 两个重载。
5. **`position` 是上报时刻位置** → 需要 `updated` + `/proc/uptime` 外推；暂停不要外推。
6. **Tauri `CfgView` 容易漏字段** → 新配置记得手动同步返回结构体。
7. **离线不能狂探**：后台反复 `adb connect` / mDNS 会弹 cmd 黑框、耗电又吓人 → 离线时只睡觉，连接完全交给用户手动触发。
8. **圆角要同心**：外圆角 20、内边距 12，封面圆角 10；按钮加 `flex: 0 0 auto` 才不会被压扁；透明窗体别用大范围 `box-shadow`。

---

## 接下来的开发路线

> 以下是**计划中 / 探索中**的方向，不是已经完成的功能。具体顺序会随实测结果调整。更细的技术拆解见 [docs/ROADMAP.md](docs/ROADMAP.md)。

### 🔜 下一步（尚未开发，仅完成只读可行性探测）：切换手机播放输出

目标：在电脑卡片上直接切换手机的系统媒体输出，例如 **手机扬声器 ↔ 已连接的蓝牙耳机**，不用每次下拉手机控制中心。它属于系统音频路由（`MediaRouter2 / MediaRouterService`），不是普通播放控制。

当前进度（**只改文档 / 写探针，App 还是 v0.6.3，界面没有切换按钮**）：

- 这**不是小米独有的功能**：AOSP / 各家 ROM 的系统媒体控件或控制中心里普遍有音频输出切换；只是 OEM 的界面和入口各不相同
- 在 Xiaomi 15（HyperOS 4.0 / Android 17，SDK 37）上，`dumpsys media_router` 已确认存在 `SYSTEM_SESSION`：当前选中 `REDMI Clip Neo`（`BLUETOOTH_A2DP`），可转移目标为 `手机`（`BUILTIN_SPEAKER`）
- 只读探针已验证：`com.android.shell` 持有 `MEDIA_ROUTING_CONTROL` / `MODIFY_AUDIO_ROUTING` / `BLUETOOTH_PRIVILEGED` 等权限；通过 `app_process` 反射直接调用 `IMediaRouterService$Stub$Proxy`，以 `com.android.shell` 为包名成功执行 `getSystemRoutes` 与 `getSystemSessionInfo`，读到了上面两条路由及选中 / 可转移关系
- 服务还暴露了 `transferToRouteWithRouter2`、`selectRouteWithManager` 等实际切换接口；但需要注册 `IMediaRouter2` / `IMediaRouter2Manager` 回调，**具体切换尚未验证**。另外公开的 `MediaRouter2.getInstance(Context)` 路径遇到调用包名 / uid 不匹配，还没解决
- 以后正式做时：先在真机验证“切到手机扬声器 → 再切回蓝牙耳机”双向安全，再在界面加入输出设备切换入口；不同 ROM / Android 版本需分别测试，能力不足就隐藏入口。**现在先留作下一步，不急着开发**

### 🥈 之后：适配更多音乐 App

现在的底层是标准 `MediaSession + ADB`，但「喜欢」「拖动进度条」「读封面 / 时长」这些最好用的功能目前只在 **网易云音乐**上完成了真机验证。接下来想做成一个真正的多播放器控制器：

- **首批目标**：QQ 音乐、酷狗音乐、酷我音乐、Spotify、Apple Music（若 Android 端会话可读）、小米音乐 / 本地播放器
- 做一张 **App × 能力矩阵**：能读标题 / 封面 / 时长？能 seek？能喜欢？能调倍速？不支持时自动隐藏对应按钮，而不是报错
- 把播放器差异收进 **适配层**：标准动作优先，App 私有动作作为可选适配器；针对不同 ROM / 播放器提供回退
- 欢迎带着「手机型号 + ROM + App 版本 + 现象 + `dumpsys media_session` 输出」来开 issue，这比盲猜协议快十倍

### 🎧 听书场景

有声书、播客、相声、课程跟音乐不一样：**一集可能几小时、按章节走、经常需要倍速和定时停止**。接下来会专门考虑听书软件（如喜马拉雅、番茄畅听、微信读书等，具体以实际会话能力为准）：

- 超长音频的进度 / 时长格式化与拖动，避免 UI 被大数字撑坏
- 按章节目录 / 上一章 / 下一章（若 App 暴露了对应动作）
- 记忆播放位置、续播反馈
- 考虑睡眠定时 / 播完停止这类听书友好功能（探索中）

### ⏩ 倍速选项

听书和播客的刚需，也适合音乐/长音频：

- 在卡片上加简洁的倍速入口，可选 `0.75× / 1.0× / 1.25× / 1.5× / 2.0×`（先做预设，再考虑细粒度滑杆）
- 先探查各播放器的 `PlaybackState` 速度字段与可用控制接口，再决定用系统标准接口还是 App 专属动作
- 优先保证：**能读到当前倍速、可切换、切歌/换 App 后状态正确回落**；不支持的 App 自动隐藏该入口

### 其它想法池

- 歌词 / 歌单队列 / 播放模式 / 收藏：目前只在网易云音乐上未接通，未来按播放器逐个探测，结果可能因 App 而异（见上方“还没做的能力”）
- 蓝牙耳机左右 / 充电仓电量（取决于厂商是否公开广播协议）
- 更安静省资源的状态检测、依赖注入式测试与更完整的跨播放器测试矩阵
- 也欢迎大家直接提 issue 投需求 —— 好用、做得到，就排进路线图

---

## 状态

- ✅ 媒体控制、**进度条拖动 seek**、喜欢 / 取消喜欢、封面 / 时长、设备状态、来电、贴边隐藏、托盘、多设备、中英双语 —— 已在 Xiaomi 15（历史版本主要在 HyperOS 2 / Android 15）上真机验证
- 🟡 其它播放器 / 其它 ROM：核心协议通用，但喜欢的私有动作、seek、LDAC 名称、勿扰开关、`app_process` 的 SELinux 策略可能不同；正在推进适配（见上）
- ⬜ **下一步计划：切换手机音频输出**（只读可行性已通过，实际切换与应用集成尚未开发）
- ⬜ 歌词 / 歌单队列 / 播放顺序 / 收藏：当前在网易云音乐上未实现，仅记录该实测范围；换播放器后重新探测，可行就再适配
- ⬜ 听书场景增强、倍速控制、更多音乐 App 适配 —— Roadmap 后续重点

## License

[GPL-3.0](LICENSE)

---

<p align="center"><sub>如果这只小卡片让你的桌面顺手了一点，欢迎点个 Star ⭐；也欢迎来 issue 里说说你用的手机、ROM 和音乐 App。</sub></p>
