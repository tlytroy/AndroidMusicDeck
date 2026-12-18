# PoC：ADB 系统信息普查（音频路由 / 电量 / 蓝牙 / 网络 / 会话）

> **历史探测记录（2026-12-10，v0.1 阶段）**：下面写的“读不到 / 暂不做”只针对当时 Xiaomi 15、当时的系统版本与网易云音乐，不代表所有播放器或永远做不到。后续发展：自定义动作已能调用（先打通网易云喜欢）、封面 / 时长已由 `app_process` 桥接读取；歌词 / 歌单队列 / 播放顺序 / 收藏目前只在网易云上尚未接通，换播放器要重新实测。最新状态见 [README](../README.md) 与 [ROADMAP](ROADMAP.md)。
>
> 只读探测，不改播放器、不改手机。脚本：`tools/probe-system.sh`（一次性跑完并计时）。
> 设备：Xiaomi 15 / HyperOS / Android 16，无线调试 `192.168.33.244:42609`。
> 采样时间：2026-12-10 17:2x。
>
> 原始 dump 里含 SSID、内网 IP、蓝牙设备名、BSSID，**本报告只摘关键字段**。

## 0. 先看成本：一次 adb shell 往返 73–177ms

| 动作 | 耗时 | 输出体积 |
|---|---|---|
| `shell "echo x"`（纯往返） | 73–177 ms | 3 B |
| `dumpsys media_session` | 96 ms | 3.3 KB |
| `dumpsys battery` | 156 ms | 816 B |
| `dumpsys audio` | 159 ms | 180 KB |
| `dumpsys bluetooth_manager` | 147 ms | 235 KB |
| `dumpsys power` | 113 ms | 131 KB |
| `dumpsys connectivity` | 89 ms | 227 KB |
| `dumpsys wifi` | 259 ms | **2.6 MB** |
| `cmd wifi status` | 94 ms | **1.3 KB** |
| `dumpsys notification --noredact` | 323 ms | 2.4 MB |
| `dumpsys window policy` | 71 ms | 11 KB |
| `bluetooth_manager \| grep '^    Active: '` | 98 ms | 85 B |

关键结论：**传输体积由命令决定，不是服务决定**。`dumpsys wifi` 2.6 MB 而 `cmd wifi status` 只有 1.3 KB，同样信息量后者快 3 倍、便宜 2000 倍——所有查询都该带 `grep`/用 `cmd xxx` 收窄，否则 500ms 轮询会往 USB/Wi-Fi 里灌几百 MB/小时。

## 1. 当前音频输出设备 ✅ 最好用

```bash
adb shell dumpsys audio            # 取 STREAM_MUSIC 段的 Devices:
adb shell "dumpsys bluetooth_manager | grep -m1 '^    Active: '"
```

实测（正在用蓝牙耳机放歌）：

```
- STREAM_MUSIC:
   Muted: false
   Min: 0   Max: 150
   streamVolume:38
   Current: 1 (earpiece): 150, 2 (speaker): 0, 4 (headset): 40, 80 (bt_a2dp): 38, …
   Devices: bt_a2dp(80)          ← 当前实际输出
```

```
    Active: XX:XX:XX:XX:F2:ED: REDMI Clip Neo
```

- `Devices:` 一行就是**当前激活的输出路由**，取值见过：`speaker(2)`、`bt_a2dp(80)`、`headset(4)`、`usb_headset(4000000)`、`ble_headset(20000000)`。
- 设备**名称**要从 `bluetooth_manager` 的 `Active:` 行拿；HyperOS 已把 MAC 掩成 `XX:XX:XX:XX:xx:xx`，只剩后 4 位，隐私上反而省事。
- 顺带：`dumpsys audio` 里 `mCodecConfig: {codecName:AAC, 44100Hz, 16bit, STEREO}` 能显示蓝牙编码，喜欢做“音质角标”的话现成。
- 事件：**没有**。只能轮询。

## 2. 电池 ✅ 便宜

```bash
adb shell dumpsys battery
```

```
  AC powered: false
  USB powered: false
  Wireless powered: true
  status: 5            # 5 = FULL
  health: 2
  level: 100
  voltage: 4342
  temperature: 375     # 37.5℃，单位 0.1℃
```

816 B、156 ms，适合 30–60s 低频轮询。`status` 取值：2 充电中 / 3 放电 / 4 未充电 / 5 满。

## 3. 蓝牙 ⚠️ 能用但输出巨大

- 蓝牙开关、`Active:` 设备名都拿得到（见上）。
- 但 `dumpsys bluetooth_manager` 单次 235 KB，里面大量是状态机日志、编解码器能力表、`carkit_name`/`speaker_name` 这类**识别白名单**。
- 建议只跑 `| grep -m1 '^    Active: '`（98 ms / 85 B）。
- MAC：本机已掩码；别的机型可能不掩，**产品里不要展示 MAC**。

## 4. 网络 ✅ 用 `cmd wifi status`，别用 `dumpsys wifi`

```bash
adb shell cmd wifi status
```

```
Wifi is connected to "Mi 10 Pro"
WifiInfo: SSID: "Mi 10 Pro", …, Wi-Fi standard: 11ax, RSSI: -24,
          Link speed: 1200Mbps, Frequency: 5180MHz, isUsable: true, …
```

1.3 KB / 94 ms，SSID、RSSI、频段、协商速率、是否可用一次拿全，够做「Wi-Fi ▮▮▮」信号角标。
默认路由在 `dumpsys connectivity` 的 `Active default network:`（本次是蜂窝 NR，Wi-Fi 只是链路在），要判断“上网走的是哪条”得看那里。
**无线 ADB 是否还连着**：`adb devices` 或直接看 adb 调用有没有超时——不用额外查询。

## 5. MediaSession 全量元数据 ❌ 文本层拿不到字段

| 字段 | 结果 |
|---|---|
| MEDIA_ID / MEDIA_URI | ❌ 不打印 |
| DISPLAY_TITLE / SUBTITLE / DESCRIPTION | ❌ 只有拼好的 `description` 一行 |
| GENRE / ALBUM_ARTIST / YEAR / TRACK_NUMBER | ❌ 不打印 |
| DURATION | ❌ 不打印（这就是之前要外部 API 补时长的原因） |
| RATING / USER_RATING | ❌ 不打印 |
| **CustomActions** | ✅ 能读：`like`、`lyric`、`收藏`、`播放模式`、`播放倍速` |
| **Queue / QueueTitle** | ✅ 能读，但**网易云是空的**：`queueTitle=null, size=0` |
| Extras | ❌ 只有 `Bundle[mParcelledData.dataSize=72]`，看不到内容 |

结论：`metadata: size=11` 说明歌名/歌手/专辑/时长/封面等 11 个 key 都在，但 `dumpsys` 只肯吐人类可读的那一行。**要枚举 key 只能走 `app_process`（未验证，见 poc-media-bridge.md）。**
CustomAction **能读不能调**——`cmd media_session` 没有 invoke custom action 的子命令。

## 6. 系统状态 ✅

```bash
adb shell dumpsys power                 # mWakefulness=Dozing / Awake
adb shell dumpsys window policy         # showing=true / screenState=SCREEN_STATE_OFF
```

- 亮屏：`mWakefulness=Awake`；灭屏：`Dozing`。
- 锁屏：`showing=true` + `deviceHasKeyguard=true`（71 ms / 11 KB，很便宜）。
- 省电模式：`dumpsys power` 里 `mIsPowered`、`LowPowerMode` 相关字段；本机当前没开，字段存在但值为 false，够用。

## 7. 事件 vs 轮询

| 信息 | 有事件吗 | 只能轮询时的建议频率 |
|---|---|---|
| 播放状态/歌曲/进度 | 无（shell 层没有 MediaSession 回调） | 500 ms（现状） |
| 音频输出路由 | 无 | 5–10 s（切耳机才变） |
| 电量/充电 | 无 | 30–60 s |
| Wi-Fi/网络 | 无 | 10–30 s（`cmd wifi status`） |
| 蓝牙 Active 设备 | 无 | 10–30 s，建议和音频路由一起查 |
| 锁屏/亮屏 | 无 | 不需要，只在断连诊断时查 |

**一条命令打多个服务**：可以把 `dumpsys a; echo ---; dumpsys b` 合成一次往返，把 5 次 100ms 变成 1 次 150ms。现在播放器已经在这么干（`dumpsys media_session; cmd media_session volume; cat /proc/uptime`）。

耗电评估：轮询是“唤醒 CPU + 读系统服务”，每次几十毫秒，500ms 一次约 1–2% CPU 占用级别的负担；把电量/网络这类放到 30s 档，实测增量可以忽略。

## 8. 能力分级

### 可以直接加入 v0.1

| 信息 | 命令 | 样例 | 成本 | 用途 |
|---|---|---|---|---|
| 输出设备类型 | `dumpsys audio` → `STREAM_MUSIC` 的 `Devices:` | `bt_a2dp(80)` | 159 ms | 「正在播放到：蓝牙」 |
| 输出设备名称 + 编码 | `dumpsys bluetooth_manager \| grep '^ *Active: '` | `REDMI Clip Neo` + `AAC 44.1k` | 98 ms | 「REDMI Clip Neo · AAC」 |
| 电量/充电/温度 | `dumpsys battery` | `100% / 无线充电 / 37.5℃` | 156 ms | 角标「82%」 |
| Wi-Fi 名/信号 | `cmd wifi status` | `Mi 10 Pro, RSSI -24` | 94 ms | 角标「Wi-Fi」 |
| 锁屏/亮屏 | `dumpsys window policy` | `showing=true` | 71 ms | 断连提示「手机锁屏中」 |
| 自定义动作（只读展示） | `dumpsys media_session` | `like/lyric/收藏` | 96 ms | 展示可用操作（不可调用） |

### 可以加入但需要进一步验证

- **队列**：目前 `size=0`，换别的播放器/换场景再测；若某 App 有队列，可做“下一首预览”。
- **省电模式**：字段存在但本机未触发，需开一次省电模式复验。
- **音频路由变化**：只能轮询，需实测“拔耳机 → 多久能反映”（取决于轮询频率）。

### 不值得加入

- 完整 `dumpsys wifi`（2.6 MB）、完整 `bluetooth_manager`（235 KB）、`notification --noredact`（2.4 MB）：体积/收益比太差。
- 蓝牙 MAC / BSSID：隐私无价值。
- `MEDIA_ID` 关联网易云详情：文本层拿不到，且需要联网查库。

### 受 Android 16 / HyperOS 限制

- `metadata` 全量 key、封面 Bitmap、`DURATION`、`seekTo`：都要 `app_process` 或 root，见 `poc-media-bridge.md`。
- CustomAction 只有名字，没有调用入口。
- **蓝牙耳机电量（整体/左右耳/充电盒）**：手机确实知道（设置页显示 25%），但值只在厂商蓝牙栈 `com.xiaomi.bluetooth`（uid 1002）内存里，`dumpsys bluetooth_manager` 的 `Profile: BatteryService` 为空、无 metadata、无 shell 命令、`/data/misc/bluedroid` 不可读，广播 extras 是 parcelled 不可解。专项证据见 `poc-earbud-battery.md`。→ 产品上只显示「设备名 · 编码」，不显示电量。

## 9. 建议的产品形态（基于实测）

一行状态条足够，不堆信息：

```
网易云音乐 · 播放中
REDMI Clip Neo · AAC          🔋100% 无线充电      Wi-Fi 11ax −24dBm
```

- 输出设备是**最有价值**的新增：能一眼看出声音去了耳机还是音箱。
- 电量/网络放角标，30s 轮询，不动主循环。
- 队列、自定义动作、元数据扩展暂时都不要做——数据要么空要么拿不到。
