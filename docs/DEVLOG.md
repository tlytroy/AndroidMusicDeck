# 开发日志 · AndroidMusicDeck

> 从“电脑上有个顺眼的小遥控器”开始，到能把手机播放器的进度条拖来拖去。
> 记录时间：2026-12-10 → 2026-12-18。对应版本 `v0.6.3`。

## 0. 起点：不要 KDE，不要在手机上装 App

最初的诉求很小：

- 手机在放歌，电脑上想有一个**好看的迷你控制器**：上一首 / 下一首 / 播停 / 音量
- 不要 KDE Connect 那种“手机还得装配套 App、还要通知读取权限”的整套方案
- 最好开源、绿色、能直接跑

查到的现成方案大多不符合要求。于是决定自己做：**只利用 Android 自带的 ADB 与 MediaSession**，手机端不装 APK、不 root、不申请通知监听权限。

第一版甚至是用 Python 写的原型，验证了 `adb shell dumpsys media_session` 能拿到播放状态、`cmd media_session dispatch` 能切歌、`input keyevent` 能调音量。随后把桌面端直接升级为 **Rust + Tauri 2 + React + WebView2**，这样发布出来只有一个几 MB 的 exe，不依赖 Python / Node 运行时。仓库也在同日改名为 **AndroidMusicDeck**。

## 1. v0.1.0：先跑通“能控制”

**2026-12-10**（首日）

- 媒体控制：播放 / 暂停、上一首 / 下一首、音量读取 / 设置、滚轮微调
- 便携 `config.ini`（exe 同目录）、设置页：手填手机地址 / adb 路径 / 发现设备
- 托盘与关闭到托盘、单实例（防止开两份）、首次运行的窗口位置
- `tools/package.sh`：便携打包 exe + WebView2Loader + adb + 说明

这一阶段发现的硬事实：

- `cmd media_session volume --stream 3 --set N` 会回一句“will set volume”，表面成功，**实际静默无效**；真正可靠的是 `input keyevent 24/25`，实测每个 keyevent 走一档 10。
- `dumpsys media_session` 输出是多段 block，`Media button session` 才是当前真正激活的那个；状态要跟同一 block 里 `state=PlaybackState` 配对。
- 音量滑块拖动时不能每个鼠标事件都发命令：需要节流 / 只在需要时提交，并防止轮询结果把滑块“拽回去”。

## 2. ADB 能力边界的三份探测报告

**2026-12-10 ~ 12-11**

在加功能前，专门系统地测试了“shell 到底能看到什么”。三份报告保留在仓库：

- [系统媒体控件数据读取能力验证报告](poc-media-bridge.md)
- [ADB 系统信息普查报告](poc-system-info.md)
- [耳机电量 ADB 可行性 PoC](poc-earbud-battery.md)

当时的结论摘要：

| 想做的事 | 仅用 `dumpsys` / `cmd` | 后来的结果 |
|---|---|---|
| 播放 / 暂停 / 切歌 | ✅ | ✅ 保持 |
| 音量 | ✅（keyevent 方案） | ✅ |
| 电量 / 充电 / 电池温度电压 | ✅ BatteryService | ✅ |
| 蓝牙路由 / 编码 / 采样率 | ✅ BluetoothManager | ✅ |
| Wi-Fi 信号 / 频段 / 速率 | ✅ WifiManager / cmd wifi | ✅ |
| 总时长 / 专辑封面 / 喜欢状态 | ❌ `dumpsys` 只打印 metadata description 摘要，shell 无 MEDIA_CONTENT_CONTROL | **✅ 由 app_process 桥接读取** |
| 拖动播放进度 | ❌ `cmd media_session` 无 seek 子命令 | **✅ v0.6.3 由桥接调用 seekTo** |
| 耳机左右耳 / 充电仓电量 | ❌ 系统知道但 shell 默认读不到 | 仍待探索（取决于厂商协议 / 权限） |
| 播放队列 / 播放顺序 | ⚠️ 某些 App 的 queue 不通过 shell 可读接口暴露 | 仍属探索项，不保证通用 |

> 这一段的关键教训：**“ADB 默认命令做不到”不等于“Android 上做不到”**。`cmd media_session` 只是很薄的一层封装，而系统的 MediaSession 本身拥有完整元数据和控制器。
>
> 同样要记住：**“某个 App 没暴露”不等于“所有播放器都不行”**。本仓库里所有“读不到 / 暂不支持”的记录，只对应当时实测的 App、版本、ROM 和机型；换播放器以后必须重新探测，可行就适配，不能拿旧印象把新可能封死。

## 3. v0.2.0：从“能用”变成“顺眼”

**2026-12-10**

这一阶段几乎全是界面和交互打磨：

- M2 设备状态上线：电量 / 充电方式、电池温度电压、机型、输出设备与编码（LDAC / AAC / SBC）、采样率位深、Wi-Fi 信号与速率
- 主界面信息分层，后来固定为：标题 / 艺人 / 专辑·输出设备 / 进度行 / 控制按钮 + 音量
- **四边磁吸 + 贴边隐藏**：拖到上 / 下 / 左 / 右边自动吸附；鼠标离开立刻缩进屏幕边，只留一点边缘和品红把手；鼠标靠近又滑出来
- 隐藏露出宽度反复调：32 → 34 → 20 逻辑像素；把手改到露出的那条边中间，既好看又能当抓手
- 开机自启（HKCU Run）与 `--hidden` 静默启动
- 关闭入口：因为无边框没有系统标题栏，补了卡片右上角 `×` 收进托盘 + 托盘菜单「隐藏到托盘 / 显示播放器」；关闭图标居中、底圆、带淡色常驻底
- 透明窗体踩坑：
  - 大 `box-shadow` 超出窗口矩形会被硬切出直角黑边 → 改成只留极淡投影 + 1px 描边
  - 隐藏窗口后如果轮询继续 show，就会“关不掉” → 补 `IsWindowVisible` 判断
  - 动态内容偶发旧帧残留 → 截图 / 测试时用小幅移动强制重绘，不要误以为是渲染 bug

## 4. v0.3.0：来电面板

**2026-12-11**

- `telephony.registry` 读 `mCallState`（响铃 / 通话中）和 `mCallIncomingNumber`
- 来电时卡片整张替换为来电面板：绿键 `KEYCODE_CALL`（79）接听、红键 `KEYCODE_ENDCALL`（6）拒接；通话中只留挂断
- 可选：自动接听倒计时、通话时勿扰 `cmd notification set_dnd on/off`、来电时窗口弹出并挪到屏幕中央偏下
- 踩坑：
  - 来电弹出如果是从隐藏位置滑动出现，动画过程中可能露出旧画面 / 显脏；改为直出直回最稳
  - 几何轮询里 `force_open` 要压过 hover/自动隐藏，同时要在挂断后恢复
  - 后写的 CSS 规则覆盖了来电面板定位导致面板叠在播放器上，v0.6.0 修复

## 5. 关键突破：`app_process` 桥接 → 时长、封面、红心

**2026-12-11**

README 曾经很诚实地写着“进度条 / 封面做不出来”，原因是：

1. `dumpsys media_session` 的 `metadata: size=11, description=标题, 艺人, null` 只是摘要，**不包含时长、封面、`USER_RATING`**；
2. `cmd media_session` 也没有 `seek`；
3. 普通 shell 的 `dumpsys` 没有权限把完整 `MediaMetadata` 序列化出来。

进一步研究发现 Android 自带 `app_process` 可以在 shell 身份下运行一个纯 Java 的 dex，反射访问系统隐藏的 `ISessionController` / `MediaMetadata`。于是有了 `bridge/Bridge.java`：

- 一个只依赖 Android 系统类的单文件 Java 程序，无第三方库；编译成约 15 KB 的 `classes.dex`
- 运行时推到 `/data/local/tmp/deckbridge.dex`，通过 `app_process` 跑一次、输出一行 JSON 后立即退出
- **不安装 APK、不常驻、不需要额外授权**，保持“手机端零安装”
- 读取 `MediaMetadata` 的 `METADATA_KEY_DURATION`、`METADATA_KEY_ALBUM_ART`（或 `ALBUM_ART_URI`），并从 `PlaybackState.customActions` 读出 `like` 等自定义动作
- 第一次成功读出真实时长与封面时，界面终于从占位音符变成了真正的专辑封面，底部出现可读的 `当前 / 总时长`

代价：桥接输出必须是**干净的一行 JSON**，不能混入任何日志；并且不同 ROM 对 `app_process` 的 SELinux 策略可能不同，因此桥接被设计为“可选增强”，失败时界面自动退回占位封面与无进度模式，播放控制不受影响。

## 6. v0.4 → v0.5.0：把视觉做得像样

**2026-12-11**

- 封面出现后，布局彻底重排：封面 + 文字列 + 进度行 + 控制条；封面模糊铺底并做暗色渐变压住，文字用细投影保证可读
- 进度行从控制条下方移到上方；时间 `当前 / 总时长` 放进度条右侧
- 按钮被 flex 压缩成椭圆的修复：`.btn/.btn-primary` 加 `flex: 0 0 auto`，主按钮 42px
- 圆角同心：卡片 20、内边距 12、封面 10；电量 / 关闭固定回右上角 `top:8 right:10`
- 音量条缩短为原 75%（100 → 74px），避免抢占空间
- **强调色跟随封面主色**：解析封面像素取色，生成播放键 / 进度 / 音量 / 红心光晕的 accent；设置里可选「跟随封面」或自定义颜色
- 修复主题色曾经永远不生效：Tauri 命令返回的是手写 `CfgView`，新增字段只加进 `Config` 不够，必须同步到 `CfgView`
- 设置页重写：中英双语、多设备下拉（USB / 无线 / mDNS 结果合并）、首次运行窗口居中、开发诊断表
- 来电面板样式在 0.4 系列补齐：圆角红 / 绿按钮、号码放大、整卡显示

## 7. v0.6.0：红心喜欢（网易云音乐）

**2026-12-16**

- 通过桥接读 `MediaMetadata.USER_RATING`：`rating=1.0, hasHeart=true` 即已喜欢
- 给 MediaSession 发自定义动作时需要发的是 **`CustomAction.getAction()` 的完整值**。网易云音乐的这个动作显示名是 `like`，但真正有效的是 `com.netease.cloudmusic.STAR`；之前发 `like` 没反应，发 `STAR` 后空心立刻变红心，`USER_RATING` / 图标 id 同步切换
- 卡片控制栏加入第 4 个圆形按钮爱心：未喜欢是描边，已喜欢是强调色实心并带呼吸光晕；再点取消
- UI 状态根据每轮 `dumpsys` 的自定义动作图标 id 判断（网易云：`2131239496` 未喜欢，`2131239498` 已喜欢），或用桥接 `USER_RATING` 兜底更正；切歌自动刷新
- 真机测试：空心 → 红心 → 空心往返通过；只在网易云音乐专门适配并测试

## 8. v0.6.1：设置“保存了但没生效”的状态 bug

**2026-12-16**

现象：设置页勾上“显示接听/拒接”“自动接听”等，点保存后界面没变化，重启才生效。

根因：主轮询线程启动时把启动时的 `Config` 拷进了闭包，保存只改了 `AppState.cfg` 的一份拷贝，但轮询每轮仍读旧闭包。修复为：

- 每轮从 `state.cfg.lock()` 读最新配置
- `save_config` 写盘后替换内存配置，`get_config` 返回最新值
- 前端 `Settings` 保存后刷新 `App.cfg`
- 用真实来电（响铃 mCallState=1 → 通话中=2 → 挂断）复测：来电识别、号码、自动弹出、挂断恢复都正常

## 9. v0.6.2：离线别折腾

**2026-12-17**

反馈：没连手机时，在后台会不停刷新找手机、快速闪黑框，很折腾。

原因：旧的轮询在每个 tick 失败后 `ensure → adb devices / mDNS / recover`，每 500ms 起一次 `adb.exe`；Windows 下控制台程序启动会闪黑窗。

重构为 `online=false` 即 Idle：

- 后台不跑 `adb`、不扫 mDNS、不自动重连，不做 `ensure`
- 启动只探测一次保存的地址；没连上就自动停在设置页，等你点「发现」或手填地址保存
- 调度线程每 500ms 只检查内存里的 `online` 原子标志，不触碰 adb
- 离线时 `devices_list` 不自动调用（进设置页不再自动 scan），mDNS 复选框移除
- 所有后台命令加 `CREATE_NO_WINDOW`，隐藏即刻生效
- 真机 / 便携版验证：日志只出现一次 `未连接：后台查找已暂停`，静置 5 秒无新增日志，窗口停在设置页
- 实测离线静默由用户确认通过

## 10. v0.6.3：拖动进度条，终于把“做不到”变成过去式

**2026-12-18**

这是最喜欢的一次更新。

之前 README 写“进度条不能拖”，理由是 `cmd media_session` 没有 seek。后来想明白：锁屏控件能拖、系统有 `ISessionController.seekTo`，只是一个 Java Dex 桥接就能到。于是：

1. 在 `bridge/Bridge.java` 增加 `--seek <milliseconds>`：通过反射遍历当前活跃的 `ISessionController`，调用 `seekTo(position)`；同时返回 `before / after` 以及 `afterUpdated`
2. Rust 核心 `Adb::bridge_seek(ms)` 调用桥接；Tauri 命令 `seek_to(ms)` 做范围保护并调用
3. 前端进度条：
   - `pointerdown` 后圆点跟手，按住拖动时本地实时计算时间预览与填充比例，不向手机发命令
   - 松手（`pointerup` / `pointercancel`）只提交一次 seek：先乐观显示目标位置，避免界面“回弹”，等下一轮轮询/桥接回传的真实位置校正
   - 点击轨道任意位置也能跳；键盘无障碍支持：`←/→` ±5s、`Shift + ←/→` ±30s、`Home/End`
   - 不可用（无时长 / 桥接失败）时自动禁用拖动
4. 真机验证（Xiaomi 15 / HyperOS 2 / Android 15 / 网易云音乐）：拖到约 25% 位置，桥接返回 `"ok":true, method:"seekTo", beforeRaw:~87533, afterRaw:~64844, afterNow:~64844"`，手机端 `dumpsys` 位置跳至约 64 秒并继续播放；界面时间从拖前跳到目标附近继续走

**关键点**：拖动过程零 IPC，松手才发一次；桥接回读 `afterNow` 证明手机端真实位置已经改变，而不是只改界面假象。

## 11. 其它实际踩坑（留给以后）

- **字体 / 图标**：⚡ 彩色 emoji 不接受 CSS 颜色 → 改内联 SVG `currentColor` 才是统一灰白
- **`dumpsys` 与桥接速度**：`app_process` 约需 200ms 级，所以仅在切歌或需要额外信息时调用，不能每轮轮询都跑
- **透明窗口 + WebView2**：截图需强制重绘或使用独立桌面截图；`box-shadow` 大范围会被窗体矩形裁剪
- **`Cargo.lock`/README 混入 CRLF**：Windows 脚本读写文本时注意保持 LF，否则 git diff 巨量噪音
- **PowerShell 与 here-string**：`@'` 在单引号 here-string 里写 `@'`/`'@` 规则，容易踩嵌套解析
- **WSL git credential helper**：`~/.github_token` 路径在 Windows 侧 `C:\Users\tlyth\.github_token`，WSL 的 `~` 是 `/home/atdoc`，直接拼会打错路径（但旧 helper 仍在、push 成功）
- **Release 上传**：用 Python urllib 直接 GitHub API 上传 zip 稳定；PowerShell 里写中文 here-string / `.ps1` 反而容易解析失败

## 12. 设计取舍反思

- **为什么坚持不在手机装 App**：一旦要装配套 App，就绕不开通知监听、后台常驻、厂商省电权限等麻烦。ADB + 系统 MediaSession + 临时 `app_process` 的路线虽然受限更多，但“零安装、零 root、退出即无痕”是最大特色
- **为什么失败要优雅降级**：`app_process` 可能被某些 ROM 的 SELinux 拦、网易云的私有动作不代表其它 App；所以桥接是可选增强，基础控制永远可用
- **为什么 UI 反复迭代这么久**：桌面小组件是每天要看几十次的东西，对齐、圆角、字重、强调色、边缘反光差一两像素，观感差很远；好在现在有截图与自动化拖拽验证，迭代成本已经降下来了

## 13. 2026-12-18 调研：切换媒体输出（只读探针，未开发）

用户问：手机下拉媒体控件里的“输出为手机 / 耳机”能不能以后做进卡片？要求先只验证可行性，不开发、不动 App。

**先厘清概念**：这是 Android 系统媒体路由（`MediaRouter2` / `MediaRouterService`）的能力，不是 `MediaSession` 的 transport；AOSP / 各 OEM 的系统媒体控件或控制中心通常都有输出切换，小米的入口不是独有功能。

**只读验证（全部临时 `app_process` 反射探针，已清理手机上的临时 dex，未改 App 源码）**：

- 手机：Xiaomi 15 (dada)，`ro.build.version.release=17`，SDK=37，OS4.0；`media_router` 服务存在
- `dumpsys media_router`：当前 `SYSTEM_SESSION` 选中 `REDMI Clip Neo`（`BLUETOOTH_A2DP`）；transferable 路由是 `手机`（`BUILTIN_SPEAKER`）
- `com.android.shell` 的 granted 权限包含 `MEDIA_ROUTING_CONTROL`、`MODIFY_AUDIO_ROUTING`、`MODIFY_AUDIO_SETTINGS_PRIVILEGED`、`BLUETOOTH_PRIVILEGED`、`BLUETOOTH_CONNECT`
- 用 `IMediaRouterService$Stub$Proxy` 以包名 `com.android.shell` 调用：`getSystemRoutes` 成功返回两条 `MediaRoute2Info`（REDMI Clip Neo = BLUETOOTH_A2DP、手机 = BUILTIN_SPEAKER）；`getSystemSessionInfo()` 成功返回 `SYSTEM_SESSION` 的 selected / transferable；用包名 `android` 会报 `callerPackageName does not match calling uid`
- `MediaRouter2.getInstance(Context)` 公共 API 路线：系统上下文包名是 `android`，与 app_process 的 uid 2000 不匹配；改用 shell 包名的 Context 又出现 NPE，尚未解决
- 代理上能看到写接口 `transferToRouteWithRouter2` / `transferToRouteWithManager` / `selectRouteWith*` / `showMediaOutputSwitcherWith*`，但需要实现并注册 `IMediaRouter2` / `IMediaRouter2Manager` 回调；**真正切换未验证，也没有调用任何切换接口**

**结论**：只读路由能力已验证通过，实际切换仍需后续 R&D；用户决定留作下一步开发，本次只更新文档、不开发。

**当前明确未实现、且不能外推到所有播放器的项目**：

- 歌词正文：网易云当前会话的 `MediaMetadata` 没有歌词文本，`lyric` 自定义动作只是入口；其它播放器未测
- 歌单 / 播放队列：此前 `QueueProbe` 对网易云的 `getQueue()` 返回空；其它播放器未测
- 播放顺序 / 循环模式：只见到 `播放模式` / `播放倍速` 自定义动作名，extras 与当前模式未解析、未验证切换；其它播放器未测
- 收藏：只看到 `收藏` 自定义动作名，未适配；和 `喜欢` 是不同动作；其它播放器未测

## 14. 当前状态（2026-12-18）

- 最新版本：**v0.6.3**
- 已验证设备：Xiaomi 15 / HyperOS 2 / Android 15；音乐 App：网易云音乐
- GitHub：<https://github.com/tlytroy/AndroidMusicDeck>
- 已发布资产：`AndroidMusicDeck-v0.6.3-win64.zip`
- 桌面最终版位置：`D:\AndroidMusicDeck\`
- **下一步（尚未开发，仅只读可行性通过）**：切换手机音频输出到蓝牙耳机 / 手机扬声器，见 [ROADMAP.md](ROADMAP.md) 第 1 节
- 歌词 / 歌单队列 / 播放顺序 / 收藏：当前在网易云上未实现，仅记录本次实测范围；以后换播放器需要重新验证，可行就适配
- 完整路线与结论边界见 [ROADMAP.md](ROADMAP.md)；使用说明与未实现清单见 [README.md](../README.md)
