# 架构设计 · v0.1（含设备状态）

> 配套：`docs/PRD.md`、`docs/FEATURES.md`、`docs/ACCEPTANCE.md`
> 实测基线：`docs/poc-system-info.md`（命令体积与时延）、`docs/poc-media-bridge.md`（会话/进度/音量）、`docs/poc-earbud-battery.md`（明确排除项）
> 本文只写"怎么搭"，不重复已验证结论。

## 1. 现状分层

```
┌──────────────────────────────────────────────┐
│ React (src/)                                  │
│  App.tsx  state ── listen("snapshot"/"offline")│
│  Player / ProgressBar / VolumeControl / Settings│
└───────────────┬──────────────────────────────┘
                │ invoke(cmd) ↑ emit(event)
┌───────────────▼──────────────────────────────┐
│ src-tauri/src/lib.rs（命令层 + 轮询线程）      │
│  AppState { adb, player: Mutex<PlayerState> } │
│  poll_loop: 500ms → parse → emit "snapshot"   │
└───────────────┬──────────────────────────────┘
┌───────────────▼──────────────────────────────┐
│ crates/media-core                             │
│  adb.rs   进程调用 / shell / 断线重连          │
│  parse.rs dumpsys 文本 → NowPlaying / volume  │
│  config.rs 便携 config.ini                    │
│  mdns.rs   _adb-tls-connect 发现              │
└──────────────────────────────────────────────┘
```

约束（既有、不得破坏）：

- 所有 tauri 命令都是 `async` + `spawn_blocking`，主线程不做 shell；
- 媒体轮询是**独立线程**，500 ms 固定节拍，一次 `adb shell` 拿「会话 + 音量 + uptime」；
- exe 目录 `config.ini`（便携）、`cover.png`（用户封面）。

## 2. 新增的三层

```
crates/media-core/src/device.rs       ← 解析层（纯函数，可单测）
src-tauri/src/scheduler.rs            ← 调度层（唯一的状态轮询者）
src/components/DeviceDiag.tsx         ← 展示层（诊断页三组只读数据）
```

### 2.1 解析层 `device.rs`

```rust
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Battery {
    pub level: Option<u8>,          // 0..=100
    pub charging: Option<bool>,     // status == 2/5 或任一 powered
    pub plug: Plug,                 // None / Ac / Usb / Wireless / Multiple
    pub temp_c: Option<f32>,        // temperature / 10.0
    pub voltage_mv: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Route {                  // STREAM_MUSIC 实际输出（权威）
    pub kind: RouteKind,            // Speaker/Headset/BtA2dp/Ble/Usb/Unknown
    pub device_name: Option<String>,// 蓝牙时由 Active: 行补
    pub codec: Option<String>,      // AAC / LDAC / SBC
    pub sample_rate: Option<u32>,
    pub bits: Option<u16>,
    pub channels: Option<u8>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wifi {
    pub connected: bool,
    pub ssid: Option<String>,
    pub rssi: Option<i32>,
    pub freq_mhz: Option<u32>,
    pub link_mbps: Option<u32>,
    pub standard: Option<String>,   // 11ax / 11ac ...
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DeviceStatus {
    pub battery: Battery,
    pub route: Route,
    pub wifi: Wifi,
}
```

解析入口各自独立，便于用固定 dump 文本做单测：

```rust
pub fn parse_battery(s: &str) -> Battery;
pub fn parse_route(audio: &str, bt_active: &str) -> Route;
pub fn parse_wifi(s: &str) -> Wifi;
```

`parse_route` 的关键规则（对应 PRD FR-2 的"严格区分"）：

1. 只看 `STREAM_MUSIC` 段里的 `Devices:` 列表 → 取第一个设备作为 `kind`；
2. `kind == BtA2dp` 时，才去 `Active:` 行取名字（`XX:XX:XX:XX:F2:ED: REDMI Clip Neo` → `REDMI Clip Neo`）；
3. `kind != BtA2dp` 但 `Active:` 有值时，`device_name` 保持 `None`，另置 `bt_active_but_not_routing = true`，由诊断页显示「蓝牙已连接但声音未走蓝牙」；
4. 编码/采样率/位深/声道取 `mCodecConfig: {codecName:AAC, 44100Hz, 16bit, STEREO}`，只在 `BtA2dp` 时有意义。

### 2.2 调度层 `scheduler.rs`

**单线程 + 到期表**，不引入 tokio 定时器，不 per-feature 起线程。

```rust
const T_BATTERY: Duration = 60s;
const T_ROUTE:   Duration = 30s;
const T_WIFI:    Duration = 30s;

loop {
    tick = 1s
    due = [battery?, route?, wifi?]  // 依上次成功时间判定
    if due.is_empty() { continue }
    out = adb.shell(build_merged(due))      // 一次往返
    let mut d = DeviceStatus::default();
    if due.battery { d.battery = parse_battery(slice(out, "BAT")) }
    if due.route   { d.route   = parse_route(slice(out,"AUD"), slice(out,"BT")) }
    if due.wifi    { d.wifi    = parse_wifi(slice(out, "WIFI")) }
    merge_into_cache(&mut cache, due, d);   // 未刷新的字段保留旧值
    if cache != last_emitted { emit("device", &cache); last_emitted = cache.clone() }
}
```

**合并命令**（按到期源动态拼接，标记分隔，与现有音量读取同法）：

```bash
dumpsys battery; echo @@BAT@@; \
dumpsys audio | awk '/^- STREAM_MUSIC:/{f=1} f&&/^- STREAM_/&&!/STREAM_MUSIC/{exit} f'; echo @@AUD@@; \
dumpsys bluetooth_manager | grep '^    Active: '; echo @@BT@@; \
cmd wifi status
```

体积控制依据（实测）：`dumpsys audio` 全量 180 KB，但 `STREAM_MUSIC` 段只有几行；`bluetooth_manager` 全量 235 KB，`grep '^    Active: '` 只剩 85 B；`cmd wifi status` 1.3 KB。合并后单次传输 **< 3 KB**，时延按最慢者计（`dumpsys audio` ~159 ms）。

**为什么不用 `dumpsys wifi`**：2.6 MB / 259 ms，体积收益比极差（实测）。

**互不干扰**（PRD FR-4.4）：

- 状态线程持有**独立的 `Adb` 实例**（自己的 adb.exe 进程），不与媒体线程共享锁；
- 媒体线程 500 ms 的 `shell` 调用不因状态线程而排队；
- 若状态线程一次调用耗时超过下一周期，**跳过该周期**（`in_flight` 标记），不堆积；
- 播放控制命令（`next`/`seek`/`set_volume`）走 `spawn_blocking`，与两个轮询线程并行。

**失败与退避**：

| 情况 | 处理 |
|---|---|
| 单源解析失败 | 该源字段置 `None`，其余保留；不发 `device` 事件（无变化） |
| shell 超时（10 s） | 丢弃本次；`fail[n] += 1` |
| 连续 3 次失败 | 该源进入 `stale`，30 s→5 min 退避，UI 显示「未知」 |
| ADB 断开 | 三源同时 `stale`，`recover()` 接管；恢复后立即全量重取一次 |

### 2.3 事件契约

```ts
// types.ts
export interface DeviceStatus {
  battery: { level: number | null; charging: boolean | null;
             plug: "none" | "ac" | "usb" | "wireless" | "multiple";
             temp_c: number | null; voltage_mv: number | null };
  route:   { kind: "speaker" | "headset" | "bt_a2dp" | "ble" | "usb" | "unknown";
             device_name: string | null; codec: string | null;
             sample_rate: number | null; bits: number | null; channels: number | null;
             bt_active_but_not_routing: boolean };
  wifi:    { connected: boolean; ssid: string | null; rssi: number | null;
             freq_mhz: number | null; link_mbps: number | null; standard: string | null };
}
```

- 事件名 `device`；首帧/重连各推一次全量；
- 变化才推（`PartialEq` 比较），前端不做"防抖比对"；
- 前端只 `listen("device")`，**不发起任何轮询**。

### 2.4 前端落位

| 组件 | 改动 |
|---|---|
| `Player.tsx` | 元信息行追加 `· {routeLabel}`；右上角新增电量角标（齿轮左侧，`🔋`/`⚡` + `%`） |
| `DeviceDiag.tsx` | 新增。设置页内三组：手机（温度/电压/充电方式）、音频（编码/采样率/位深/声道/冲突提示）、网络（SSID/RSSI/频率/速率/标准） |
| `Settings.tsx` | 底部挂 `<DeviceDiag/>`，不新增页面、不新增路由 |
| `App.tsx` | 一个 `useEffect` 订阅 `device`，塞进 state 传给 Player / Settings |

`未知` 统一呈现：`--`（不显示 0、不显示占位图标闪烁）。

## 3. 目录变化

```
crates/media-core/src/
  device.rs           新增（解析层 + 单测）
  adb.rs              加 fn device_snapshot(&self, need: Flags) -> String
src-tauri/src/
  scheduler.rs        新增（单线程调度 + 缓存 + 事件）
  lib.rs              仅两处改动：注册 scheduler::spawn(handle, adb)；generate_handler 不变
src/components/
  DeviceDiag.tsx      新增
src/types.ts          加 DeviceStatus
```

**`lib.rs` 的 `poll_loop` 与所有 `#[tauri::command]` 一行不动** —— 这是 PRD 第 5 条硬要求。

## 4. 测试策略

| 层 | 方式 |
|---|---|
| 解析层 | 用真实 dump 片段做 fixture（`fixtures/battery.txt`、`audio-music.txt`、`bt-active.txt`、`wifi-status.txt`），断言各字段；含"充电中/未充电/无线充电""扬声器/耳机/蓝牙""未连 Wi-Fi"四类边界 |
| 调度层 | 单测 `build_merged(due)` 的拼接结果；`merge_into_cache` 的字段保留语义 |
| 集成 | `--shot` 截图 + 日志断言：30 s 内 `device` 事件数 ≤ 2，且变化时才出现 |
| 回归 | 连续 20 次 `next`，记录 UI 反馈时延（脚本点击 + 截图比对），确认 500 ms 轮询未被拖慢 |

## 5. 风险

| 风险 | 影响 | 对策 |
|---|---|---|
| HyperOS 的 `dumpsys audio` 段格式变动 | 路由解析失败 → 显示未知 | `parse_route` 容忍缺字段；保留原始片段到日志便于回补 |
| `awk` 在部分 ROM 缺失 | 命令失败 | 回退为 `dumpsys audio` 全量 + 本地解析（多 180 KB，可接受） |
| 状态线程与 adb server 争用 | 偶发 1~2 s 抖动 | 独立 Adb 实例 + 单次超时 10 s + 跳过堆积周期 |
| 用户把耳机连着但声音走扬声器 | 误显示为蓝牙 | `bt_active_but_not_routing` 显式标注（诊断页） |
