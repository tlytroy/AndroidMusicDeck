# PoC：无线 ADB 能否直接拿到系统媒体控件里的封面与精确进度

> **历史探测记录（2026-12-10，v0.1 阶段；只描述当时这条路是否可行）**：当时“`dumpsys` / 普通 shell 看不到元数据”促成了后来的 `app_process` 桥接；封面、时长、`USER_RATING` 和 `seekTo` 已在 v0.6.x 打通。文中的限制不等于所有播放器都如此，也不要把它当成 Android 的能力上限；最新状态见 [README](../README.md) 与 [ROADMAP](ROADMAP.md)。
>
> 目的：只做可行性验证，不改播放器代码。
> 约束：不装 APK、不 Root、不在手机常驻服务、只允许往 `/data/local/tmp` 推临时文件。
>
> **关键区分**：「系统有封面」≠「Shell 能读到封面」。本报告只认后者。

## 0. 环境

| 项 | 值 |
|---|---|
| 设备 | HyperOS / Android 16，无线调试 `192.168.33.244:42609` |
| 被控 App | `com.netease.cloudmusic`（网易云音乐），`MediaSession/25` |
| PC | Windows 11，`adb` 走 `D:\platform-tools\adb.exe` |
| 工具链 | 本机**没有** JDK、没有 Android SDK（`javac`/`d8`/`build-tools` 全部缺失） |

## 1. P1 系统媒体会话：能读到什么

```bash
adb shell dumpsys media_session
adb shell cmd media_session list-sessions
```

实际输出（节选，`com.netease.cloudmusic/MediaSession/25`）：

```
ownerPid=11280, ownerUid=10304, userId=0
package=com.netease.cloudmusic
active=true
controllers: 11
state=PlaybackState {state=PLAYING(3), position=0, buffered position=0, speed=1.0,
                     updated=28293938, actions=822, ...}
metadata: size=11, description=Lemon (日剧《非自然死亡》主题曲), 米津玄師, null
```

结论：

- 会话、包名、`PlaybackState`、`metadata` 的**文本部分**都能读，这与播放器当前能力一致。
- `metadata: size=11` 说明 App 塞了 11 个 key，但 `dumpsys` 只打印人类可读的 `description`。
  **看不到 key 列表，也看不到 `METADATA_KEY_ART` / `ART_URI` 是否存在**——文本里有封面不代表没有，文本里没有也不代表没有。
- `actions=822` 解码：`822 = 512(PLAY_PAUSE) + 256(SEEK_TO) + 32(SKIP_TO_PREVIOUS) + 16(FAST_FORWARD) + 4(PLAY) + 2(PAUSE)`。
  **`ACTION_SEEK_TO` 在位**，说明 App 支持精确跳转，问题只在于 Shell 没有调用入口（见 P4）。

```bash
adb shell cmd media_session list-sessions
# Sessions:
#   tag=MediaSession, package=com.netease.cloudmusic
```

`cmd media_session monitor MediaSession` 只回一行提示，不给元数据：

```
V2Monitoring session MediaSession... available commands: play, pause, next, previous
```

## 2. P2 媒体通知里有没有封面

```bash
adb shell dumpsys notification --noredact
```

netease 的 `NotificationRecord`（`id=1`, `category=transport`）里：

```
android.template=String (android.app.Notification$MediaStyle)
android.largeIcon=Icon (Icon(typ=BITMAP size=156x156))
android.mediaSession=Token (android.media.session.MediaSession$Token@76a62ed)
```

结论：

- **封面确实在系统里**：`largeIcon` 是真 Bitmap，**156×156**。
- 通知是 `MediaStyle`，并带 `MediaSession Token`。
- 但 `dumpsys` 只给尺寸，不给字节。

试过从二进制 dump 里抠图，失败：

```bash
adb shell exec-out dumpsys notification --proto > notif.pb   # 158 KB
# 在 158 KB 里搜 JPEG(FFD8FF) / PNG(89504E47) / RIFF：全部 -1
```

**通知的 Bitmap 不会被序列化进 proto**，这条路封死。

## 3. P3 `app_process` 取 MediaController（本轮未测，但权限面是通的）

要跑 `app_process` 必须先把 Java 编成 dex（`javac` + `d8`）。本机两样都没有，
在"不额外装工具"的约束下**没有执行**，因此不把任何 app_process 结果标为"已验证"。

不过决定这条路线生死的那半个问题，已经在设备上查清了：

```bash
adb shell dumpsys package com.android.shell | grep -i media_content_control
#   android.permission.MEDIA_CONTENT_CONTROL
#   android.permission.MEDIA_CONTENT_CONTROL: granted=true
```

- `MediaSessionManager.getActiveSessions()` 的门槛是 `MEDIA_CONTENT_CONTROL`（signature|privileged）。
- **这台 HyperOS 上 shell 已被授予该权限**，所以"Shell 身份能否枚举/持有 MediaController"极可能成立。
- 仍未知的部分：`app_process` 拿到的系统 Context 是否可用、Hidden API 是否拦、SELinux 是否放行、
  App 到底把封面放进 `METADATA_KEY_ART`（Bitmap）还是只放 `ART_URI`。

> 待有 `javac` + `d8` 时的最小验证顺序：
> 1. `MediaSessionManager.getActiveSessions(null)` 能否返回列表；
> 2. 逐个 `getMetadata().getBitmap(METADATA_KEY_ART / ALBUM_ART / DISPLAY_ICON)`；
> 3. 打印 `getString(METADATA_KEY_ART_URI / ALBUM_ART_URI)`，再试 `cat` 该 URI；
> 4. `getPlaybackState().getActions() & ACTION_SEEK_TO` → `getTransportControls().seekTo(60000)`。

## 4. P4 精确 SeekTo

```bash
adb shell cmd media_session dispatch        # 只有 play/pause/play-pause/mute/stop/next/previous/rewind/fast-forward/record
```

- **ADB 没有暴露 seekTo 的子命令**，`input keyevent` 也只有 `MEDIA_FAST_FORWARD`（步进），做不到绝对跳转。
- App 侧能力是有的（`actions` 含 `SEEK_TO`），缺的是"谁能拿着 Token 调它"。
- 结论：**纯 ADB 命令行不可行**；要么 `app_process`（同 P3），要么不做。

## 5. P5 截图兜底

```bash
adb shell input keyevent KEYCODE_WAKEUP          # 亮屏（灭屏时 screencap 全黑，第一次就踩到了）
adb shell screencap -p /sdcard/s2.png
adb pull /sdcard/s2.png
```

锁屏界面确实有完整媒体卡片：封面 + 标题 + 歌手 + `03:10 / 04:15` + 进度条。
按坐标裁封面：`(85, 995) - (245, 1155)` → **160×160**，图案正确，但

- 分辨率只有 160px（放大糊）；
- **带网易云右下角水印**；
- 必须亮屏 + 停在锁屏/通知栏，且坐标随系统版本、DPI、字体大小漂移。

结论：技术上成立，产品质量上不合格，只能当"没有别的来源时的占位"。

## 6. 能力验证表

| 能力 | 测试方式 | 是否成功 | 具体结果 | 限制 |
|---|---|---|---|---|
| 获取 MediaController | `app_process` | **未测** | 本机无 javac/d8，按约束未执行 | 权限面已通：shell 有 `MEDIA_CONTENT_CONTROL` |
| 获取 Bitmap | `MediaMetadata` | **未测** | 同上；`dumpsys` 看不到 key | 需 dex |
| 获取封面 URI | `MediaMetadata` | **未测** | 同上 | 需 dex；URI 可能是 `content://`，Shell 未必能读 |
| 获取通知 largeIcon | `dumpsys notification` | 部分 | `Icon(typ=BITMAP size=156x156)` 确认存在 | 只给尺寸；proto 里无图像字节 |
| 获取播放进度 | `PlaybackState` | **成功** | `position + updated + speed` 可精确到 <1s | 已在播放器使用 |
| 获取歌曲时长 | `MediaMetadata` | 失败（ADB 侧） | `dumpsys` 不输出 `METADATA_KEY_DURATION` | 需 dex 或外部来源 |
| 精确 SeekTo | `TransportControls` | **不可行**（ADB 命令行） | `dispatch` 无 seek 子命令 | 需控制器 Token |
| 截图获取封面 | `screencap` | 成功 | 裁出 160×160 真封面 | 有水印、需亮屏、坐标易漂 |

## 7. 结论

- **可直接使用**：播放/暂停/上下曲、音量（`input keyevent` 步进）、播放进度推算。这些已经在播放器里跑通了。
- **可行但受限**：封面 —— 只能截图裁剪（160px + 水印 + 需亮屏），不适合当主链路。
- **不可行（纯 ADB 命令行）**：精确 `seekTo`。没有任何子命令能把"跳到第 60 秒"传给 App。
- **待验证（缺工具链）**：`app_process` 直取 Bitmap / 时长 / seekTo。权限面（`MEDIA_CONTENT_CONTROL`）是通的，
  这是唯一还有希望把封面和精确 seek 一次性解决的路，但必须能编 dex。

## 8. 对产品的影响

1. 封面不要依赖手机侧：ADB 拿不到原始图，截图方案质量不够。
2. 进度条不要做成可拖拽的绝对定位：没有 seekTo 就只能 ±10s 步进，交互上会骗人。
3. 想彻底解决，只有两条：`app_process` 桥（需要 dex 工具链）或 root。都不在"不装东西"的范围内。
