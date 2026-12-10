# 功能清单 · v0.1

> 状态：`✅ 已实现并验过` / `🟡 已实现待真机复核` / `⬜ 未开始` / `🚫 明确排除`
> 证据列指向文档或提交；`AC-*` 指向 `docs/ACCEPTANCE.md`。

## A. 媒体控制与状态（M1，已完成）

| ID | 功能 | 优先级 | 状态 | 证据 |
|---|---|---|---|---|
| A1 | 播放 / 暂停 | P0 | ✅ | `fe15fda` |
| A2 | 上一首 / 下一首 | P0 | ✅ | `fe15fda` |
| A3 | 当前曲目标题 / 艺术家 / 专辑 | P0 | ✅ | `parse.rs` + 真机 |
| A4 | 所属 App 名（网易云音乐等） | P1 | ✅ | `nowplaying.app` |
| A5 | 播放状态（播放/暂停/缓冲） | P0 | ✅ | `PlaybackState` 解析 |
| A6 | 进度条拖动定位 | — | 🚫 | `cmd media_session` 无 seek 子命令；`IThumbnailCache`/Binder 路径未打通，v0.1 不做 |
| A7 | 播放位置显示 | P2 | 🟡 | `live_position_ms()` 已能算实时位置（position + uptime 换算），但**没有时长来源** → 进度线当前不渲染 |
| A8 | 音量读取 / 拖动设置 | P0 | ✅ | `set_volume` 带 step 探测 |
| A9 | 音量上下微调（滚轮/点击） | P2 | ✅ | `vol_up`/`vol_down` |
| A10 | 用户自选封面（拖入自动裁方） | P2 | 🟡 | `set_cover` + `cropToSquare`；拖放链路未脚本化验证 |
| A11 | 无封面时占位图 + 播放呼吸光 | P2 | ✅ | `AlbumArt.tsx` |

## B. 连接与运维（M1，已完成）

| ID | 功能 | 优先级 | 状态 | 证据 |
|---|---|---|---|---|
| B1 | 便携 `config.ini`（exe 同目录） | P1 | ✅ | `config.rs` |
| B2 | 手动填手机地址 / adb 路径 | P1 | ✅ | `e79965c` |
| B3 | mDNS 发现无线调试设备 | P1 | ✅ | `mdns.rs`（HyperOS 需先开无线调试） |
| B4 | 断线自动重连 | P0 | ✅ | `a007728` 重连逻辑 |
| B5 | 单实例（二次启动唤起已有窗口） | P1 | ✅ | 端口 47654 |
| B6 | 关闭到托盘 / 托盘菜单 | P1 | ✅ | `build_tray` |
| B7 | 设置面板保存即生效 | P1 | ✅ | `e79965c` |
| B8 | 便携打包脚本（exe + WebView2Loader + adb） | P2 | ✅ | `6218e7f` `tools/package.sh` |

## C. 设备状态（M2，本次新增）

| ID | 功能 | 优先级 | 状态 | 证据 |
|---|---|---|---|---|
| C1 | 手机电量百分比（主窗口角标） | P1 | ✅ | `device.rs::parse_battery`；界面右上角电池图标 + 100% |
| C2 | 充电状态 / 充电方式（有线/无线/无） | P1 | ✅ | `Plug::{Ac,Usb,Wireless,Multiple}`；实测 wireless |
| C3 | 电量温度、电压（诊断页） | P2 | ✅ | `Battery.temp_c/voltage_mv` → `DeviceDiag` |
| C4 | 电量 60 s 轮询、失败显示未知 | P1 | ✅ | `scheduler.rs::BATTERY_EVERY=60s`，失败退避 5→30 s |
| C5 | STREAM_MUSIC 实际输出设备类型 | P1 | ✅ | `parse_route` → 第二行「网易云音乐 · ROSE EarFeel i7」 |
| C6 | 蓝牙设备名称解析（仅路由为蓝牙时） | P1 | ✅ | `Active:` 行 + `looks_like_mac()` |
| C7 | 编码 / 采样率 / 位深 / 声道 | P1 | ✅ | `bluetooth_manager` 的 `(Active)` 段 `mCodecConfig` → 音量左侧「LDAC 96k/32b」 |
| C8 | 路由与 Bluetooth Active 冲突标注 | P2 | ✅ | `bt_active_but_not_routing`；暂停时抑制误报 |
| C9 | Wi-Fi SSID / RSSI / 频率 / 速率 / 标准（诊断页） | P2 | ✅ | `parse_wifi`：Mi 10 Pro / -29 dBm / 5180 MHz / 11ax |
| C10 | Wi-Fi 30 s 轮询、未连接显示未知 | P2 | ✅ | `WIFI_EVERY=30s`，未连接清空字段 |
| C11 | 统一调度：单线程、命令合并、变化才推 | P1 | ✅ | `device_snapshot()` 一次 adb 取四份；`emit` 仅状态变化时 |
| C12 | 状态链路不影响 500 ms 媒体轮询 | P0 | ✅ | `scheduler` 独立线程；媒体轮询 500 ms 未变 |
| C13 | 手机型号（外放时替代"扬声器"） | P2 | ✅ | `ro.product.marketname` → 「Xiaomi 15」，10 min 刷新 |

## E. 窗口与托盘（M2）

| ID | 功能 | 优先级 | 状态 | 证据 |
|---|---|---|---|---|
| E1 | 贴边吸附 | P2 | ✅ | `geometry.rs`（SNAP_PX） |
| E2 | 贴边自动隐藏 + 悬浮唤回 | P2 | ✅ | `geometry.rs` autohide/hover 状态机 |
| E3 | 托盘菜单「设置…」 | P1 | ✅ | `build_tray` + `open-settings` 事件 |
| E4 | 设置页按视图切换窗口尺寸（424×148 / 424×322） | P1 | ✅ | `resize_for` 命令 |
| E5 | 主界面信息分层：标题/艺人/（应用·耳机）/（编码·采样）+ 角标电量 | P1 | ✅ | `Player.tsx` + `routeName`/`codecLine` |

## D. 明确排除（不做，且已用实测关闭）

| ID | 项 | 关闭依据 |
|---|---|---|
| D1 | 蓝牙耳机电量（整体/左右耳/充电盒） | `poc-earbud-battery.md`：手机知道 25%，shell 无任何可读通道 |
| D2 | 手机端 App / Root / 小米私有协议 | 产品前提 |
| D3 | 修改 MediaSession 核心实现 | PRD 第 5 条 |
| D4 | 外部封面源（网易云 / iTunes） | 用户决定 |
| D5 | 通知栏 Bitmap 取封面、`seekTo` 之外的元数据 key | `poc-media-bridge.md`：需 `app_process`/root |
| D6 | 队列、CustomAction 调用 | `poc-system-info.md`：`queueTitle=null, size=0`；无 invoke 入口 |
| D7 | 蜂窝网络诊断、MAC/BSSID 展示 | 隐私/收益比，v0.1 不做 |

## E. 窗口能力（M2，本次新增）

| ID | 功能 | 状态 | 证据 |
|---|---|---|---|
| E1 | 拖到屏幕边缘 16 px 内自动吸附 | ✅ | `geometry.rs::SNAP_PX`；实测 x=9 → left=0 |
| E2 | 贴边后 700 ms 自动收起，只留 6 px | ✅ | `HIDE_DELAY/PEEK_PX`；悬停立即复原 |
| E3 | 设置面板可关吸附 / 关自动隐藏（便携 ini 持久化） | ✅ | `config.rs` `[window] snap/autohide` |
| E4 | 主界面把电量/输出设备放到音量条左侧空白 | ✅ | `Player.tsx` `.gap` 排版 |
| E5 | 播放态指示灯改为左侧标识块点亮 | ✅ | `AlbumArt.tsx` `.mark-on` + 光晕 |

## 统计

- 已实现并验过：**16** 项（A1–A5、A8、A9、A11、B1–B8）
- 部分/待复核：**2** 项（A7 位置可算但缺时长；A10 拖放链路）
- M2 已完成：**16** 项（C1–C6、C8–C12、E1–E5）
- M2 部分完成：**1** 项（C7 蓝牙编解码参数，系统不暴露）
- 明确排除：**8** 项（A6 + D1–D7）
