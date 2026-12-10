# PoC：ADB 能不能读到蓝牙耳机电量

> 测试日期：2026-12-10 17:2x　设备：Xiaomi 15 / HyperOS / Android 16（`192.168.33.244:42609`）
> 耳机：REDMI Clip Neo（`XX:XX:XX:XX:F2:ED`，A2DP `mActiveDevice`，编码 AAC）
> 约束：不装手机端 APK、不 Root、不断开耳机与手机的连接、不额外安装编译工具链。
> 结论一句话：**手机知道电量（25%），但 shell 侧没有任何可读通道；分体/充电盒数据在这条链路上根本不存在。**

## P1｜Android 是否已经把电量存下来了

### 1.1 手机确实知道——设置页实锤

```
adb shell am start -a android.settings.BLUETOOTH_SETTINGS
adb shell screencap -p /sdcard/bt.png
```

设置页列表项原文：

```
REDMI Clip Neo [AAC]
已连接 | 电量为 25% | 使用中（媒体和通话）
```

这是系统 UI 自己渲染出的数字，说明 HyperOS 蓝牙栈里确实有 25% 这个值。

### 1.2 但 dumpsys 里没有这个值

```
adb shell "dumpsys bluetooth_manager | grep -inE 'battery|metadata|untethered|charging|BATTERY_LEVEL'"
```

命中只有三类，**没有一个是电量数值**：

| 行号 | 内容 | 说明 |
|---|---|---|
| 332 | `BATTERY` | 权限/能力位，与耳机电量无关 |
| 444 | `battery: ALLOWED` | 同上 |
| 1200 | `Profile: BatteryService` | 段名存在，**内容为空** |
| 1282–1288 | `HeadsetDeviceState[hasCellularService=1, isRoaming=0, signalStrength5, batteryCharge=0..5]` | HFP 状态机**日志**，见 P4 |

```
adb shell "dumpsys bluetooth_manager | grep -icE 'battery|untethered'"   →  10
```

- `METADATA_MAIN_BATTERY` / `METADATA_UNTETHERED_LEFT_BATTERY` / `METADATA_UNTETHERED_RIGHT_BATTERY` / `METADATA_UNTETHERED_CASE_BATTERY`：**0 命中**
- `mBatteryLevel` / `batteryLevel` / `battPercent`：**0 命中**

顶层段名（`dumpsys bluetooth_manager | grep -E '^[A-Za-z].*:'`）里与电量相关的只有 `Profile: BatteryService`（空）和 `Profile: BassClientService`（LE Audio 广播源，与本耳机无关）。**没有 `BluetoothDevice` metadata 缓存段。**

### 1.3 数据落在不可读的位置

```
adb shell "ls /data/misc/bluedroid/"      →  Permission denied
adb shell "settings list secure | grep -iE 'blue|batt'"
```

settings 里只有 `bluetooth_address` / `bluetooth_addr_valid` 这类配置，没有耳机电量键。

蓝牙栈进程归属：`com.xiaomi.bluetooth`（pid 6757、**uid 1002**，即厂商改名的蓝牙栈），部分设备的包列表里也出现 `[Packages]: [com.xiaomi.bluetooth]`。它持有 `android.bluetooth.headset.profile.action.CONNECTION_STATE_CHANGED`、`android.bluetooth.device.action.BATTERY_LEVEL_CHANGED` 等 receiver —— 电量在这个进程内存里，不在任何 shell 可读的文件或 provider 里。

## P2｜有没有 shell 命令入口

```
adb shell cmd bluetooth_manager
```

只有：`help/-h`、`enable`、`disable`、`enableBle`、`disableBle`、`factoryReset`、`wait-for-state`……**没有任何查询设备属性或电量的子命令。**

`service list` 里的蓝牙相关 binder：

```
146  bluetooth_manager: [android.bluetooth.IBluetoothManager]
47   android.hardware.bluetooth.IBluetoothHci/default
48   android.hardware.bluetooth.audio.IBluetoothAudioProviderFactory/default
49   android.hardware.bluetooth.finder.IBluetoothFinder/default
50   android.hardware.bluetooth.lmp_event.IBluetoothLmpEvent/default
426  vendor.qti.hardware.bluetooth.xpanprovider.IXpanProvider/default
```

`IBluetoothManager` 只暴露 adapter 级操作（启用/禁用/绑定管理），没有「读某设备电量」。没有独立电量的 binder 服务。

## P3｜框架层 API（`BluetoothDevice.getBatteryLevel()` / `getMetadata(int)`）

**未实机执行**，原因是双重阻塞，且都来自硬约束：

1. 需要 `app_process` 跑 Java —— 本机无 `javac`/`d8`（Windows 侧只有 Rust/GNU 工具链；按用户约束本轮不安装 JDK/Android build-tools），无法生成 dex；
2. 即便能跑，AOSP 侧 **`Profile: BatteryService` 为空**。AOSP 的 `BluetoothBatteryService` 是「GATT 0x180F 客户端 + 把结果写进 `BluetoothDevice` metadata」的那一层；它一个设备都没注册，说明**框架 metadata 里大概率没有值**，`getMetadata(METADATA_MAIN_BATTERY)` 很可能返回 `UNKNOWN(-1)` 而不是 25。

所以对「API 不存在 / 存在但 UNKNOWN / 权限拒绝 / 手机压根没收到」这四档，当前的证据指向：

- API **存在**（字段名如用户所列，属于 framework 内部常量）；
- 权限面：`dumpsys package com.android.shell` 显示 `MEDIA_CONTENT_CONTROL: granted=true`（上一轮已验），但 `BLUETOOTH_CONNECT` 是否同样授予 **未验**；
- **手机收到了电量，但不是通过 AOSP 的 BatteryService 通道**——是小米私有通道，值直接进了 `com.xiaomi.bluetooth` 与设置页 UI，没回填 framework metadata。

要彻底证实第 2 点，必须真跑一次 `getMetadata()`；这需要 JDK + build-tools（或一个现成 APK）。**这是本报告唯一的未闭环项。**

## P4｜HFP 电量上报

`dumpsys bluetooth_manager` 里唯一的数值痕迹，是 `HeadsetService` 状态机的**历史日志**：

```
rec[9]:  time=12-10 09:13:31  HeadsetDeviceState[... batteryCharge=0]
rec[10]: time=12-10 09:13:31  HeadsetDeviceState[... batteryCharge=0]
rec[11]: time=12-10 09:18:08  HeadsetDeviceState[... batteryCharge=1]
rec[12]: time=12-10 09:25:44  HeadsetDeviceState[... batteryCharge=2]
rec[13]: time=12-10 09:33:50  HeadsetDeviceState[... batteryCharge=3]
rec[14]: time=12-10 09:50:00  HeadsetDeviceState[... batteryCharge=4]
rec[15]: time=12-10 10:06:47  HeadsetDeviceState[... batteryCharge=5]
```

三条硬伤，决定它不能当数据源：

1. **是日志不是现状**：最新一条停在 10:06:47，测试时已 17:26，中间七小时的变化没有记录；
2. **粒度 0–5**（HFP battery indicator 的 6 档），做不出「25%」；按这张表当前应是 5 档（满），和设置页的 25% 也对不上，说明**设置页的 25% 不是从 HFP 这条来的**；
3. 只在 `HeadsetService` 的连接状态机里刷新，纯 A2DP 播放时不更新。

## P5｜BLE Battery Service（0x180F / 0x2A19）

没有做（也不该做）：

- 手机若同时充当 GATT client 去读耳机，需要 `BLUETOOTH_CONNECT` 级别的 App 上下文；shell 没有 GATT 客户端能力；
- 会与现有 A2DP/AAC 连接争抢链路，有掉音风险；
- 用户明确要求不断开现有连接。

而 `Profile: BatteryService` 为空本身就是一个反向证据：**如果耳机对手机开放了 0x180F，这个段里应该有设备**。所以这条耳机大概率不向 Android 暴露标准电池服务（小米走私有通道）。

## 广播侧：唯一「活着」的线索，但读不出值

`dumpsys activity broadcasts` 里确实有接收方注册：

```
Action: "android.bluetooth.device.action.BATTERY_LEVEL_CHANGED"
Action: "com.xiaomi.bluetooth.action.keyboard.BATTERY_LEVEL_CHANGED"
```

历史记录 258 条，但 extras 是 `Bundle[mParcelledData.dataSize=168]` 这种 **parcelled 形态**，shell 只能看到「有 extras、多大」，解不出 key/value。想解析需要反序列化能力（= App 或 `app_process`）。

---

## 七个问题的直接回答

| # | 问题 | 结论 | 证据强度 |
|---|---|---|---|
| 1 | Android 是否已经知道耳机电量？ | **是**，25% | 设置页实锤（截图） |
| 2 | 能否通过 ADB Shell 直接读到？ | **否** | P1/P2 全空 + `/data/misc` 拒绝 + extras 不可解 |
| 3 | 能否通过 `app_process` 读取？ | **很可能否**（未实测，工具链受限） | `Profile: BatteryService` 空 → framework metadata 大概率 UNKNOWN |
| 4 | 能否获得左右耳独立电量？ | **否** | 设置页只给总电量，无分体字段 |
| 5 | 能否获得充电盒电量？ | **否** | 同上 |
| 6 | 若 ADB 读不到，是否必须装 App？ | **是，而且必须是懂小米私有协议/官方 SDK 的 App** | 值存在于 `com.xiaomi.bluetooth`（uid 1002）内存，非通用 API |
| 7 | 是否需要耳机同时连接电脑？ | **不需要，也不建议** | 电脑直连会抢 A2DP，且同样要写 BLE client |

## 对产品的含义

耳机电量这一项，**在「只用 ADB、不装 App」的约束下应当从需求里剔除**。

- 想显示「输出设备」是可以的：`dumpsys audio` 的 `STREAM_MUSIC` → `Devices: bt_a2dp(80)` + `dumpsys bluetooth_manager` 的 `Active: … REDMI Clip Neo` + `mCodecConfig: AAC 44100Hz`，这些都在上一轮 `docs/poc-system-info.md` 里验过。
- 想要电量百分比，唯一现实路径是装一个小米系 App（或接入小米 IoT SDK 的自研 App）；这与你「不装东西」的前提冲突。
- 中间态：只在 UI 上显示「REDMI Clip Neo · AAC」，不显示电量，不假装知道。

## 复现命令

```bash
A=/d/platform-tools/adb.exe; S=<serial>
$A -s $S shell "dumpsys bluetooth_manager | grep -inE 'battery|metadata|untethered|charging'"
$A -s $S shell "cmd bluetooth_manager"
$A -s $S shell "ls /data/misc/bluedroid/"
$A -s $S shell "dumpsys activity broadcasts" | grep -i "BATTERY_LEVEL_CHANGED"
$A -s $S shell "am start -a android.settings.BLUETOOTH_SETTINGS" && $A -s $S shell screencap -p /sdcard/bt.png
```
