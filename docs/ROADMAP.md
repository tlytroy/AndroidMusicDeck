# 开发路线图 · Roadmap

> 更新：2026-12-18，基准版本 `v0.6.3`。
> 这里写的是**计划与探索方向**，不是已经完成的功能；实际优先级会根据真机测试结果调整。

## 0. 总原则

1. **手机端零安装、零 root**：不引入需要常驻的配套 APK，不要求通知读取权限。桥接仍走随包 `classes.dex → app_process` 的临时进程方式，跑完即退。
2. **先验证，再承诺**：每个新 App / 新能力先在真机上写探测记录（`dumpsys` 原始片段、桥接 JSON 输出、前后对比），确认可行才进 UI。
3. **能力驱动 UI**：读不到就不显示 / 禁用对应入口并说明原因，不让用户点了报错或看到假按钮。
4. **基础能力不依赖桥接**：播放 / 暂停 / 切歌 / 音量 / 状态走标准 `MediaSession + ADB`；桥接失败时优雅降级。
5. **只按 App / 版本记结论，不把网易云的行为当成通用上限**：当前未实现或当前读不到的能力，只代表已经实测的播放器、版本和机型；换播放器要重新探测。歌词、歌单队列、播放模式、收藏等未来仍可能在某些 App 上可行。

---

## 1. 🔜 下一步：切换手机媒体输出（尚未开发，只读可行性已通过）

**目标**：在电脑卡片上直接切换手机系统的媒体输出（例如蓝牙耳机 ↔ 手机扬声器），不用下拉手机控制中心。

**定位**：这是 Android 系统音频路由（`MediaRouter2` / `IMediaRouterService`），不是普通 `MediaSession` transport 控制。AOSP / 各 OEM 的系统媒体控件或控制中心通常都有媒体输出切换入口，小米的“输出为手机/耳机”不是独有概念。

### 1.1 已完成：只读可行性探测（2026-12-18，不改 App）

- 设备：Xiaomi 15（`24129PN74C` / dada），`ro.build.version.release=17`、SDK 37、`ro.mi.os.version.name=OS4.0`
- `dumpsys media_router`：
  - 当前选中路由：`REDMI Clip Neo`（`D4:2B:F0:EE:F2:ED`，`BLUETOOTH_A2DP`）
  - 可转移路由：`手机`（`ROUTE_ID_BUILTIN_SPEAKER` / `BUILTIN_SPEAKER`）
  - `RoutingSessionInfo`：`sessionId=com.android.server.media/.SystemMediaRoute2Provider:SYSTEM_SESSION`，`mIsSystemSession=true`，`mSelectedRoutes=[REDMI Clip Neo]`，`mTransferableRoutes=[手机]`
- `com.android.shell` 权限已包含 `android.permission.MEDIA_ROUTING_CONTROL`、`MODIFY_AUDIO_ROUTING`、`MODIFY_AUDIO_SETTINGS_PRIVILEGED`、`BLUETOOTH_PRIVILEGED`、`BLUETOOTH_CONNECT` 等
- 只读 `app_process` 探针结果（纯反射临时 dex，跑完已清理）：
  - 直接取 `ServiceManager.getService("media_router")` → `IMediaRouterService$Stub$Proxy`
  - 调用 `getSystemRoutes("com.android.shell", false)` **成功**，返回两条 `MediaRoute2Info`：`REDMI Clip Neo`（type=`BLUETOOTH_A2DP`, selected）与 `手机`（type=`BUILTIN_SPEAKER`）
  - 调用 `getSystemSessionInfo()` **成功**，返回当前系统会话（见上）
  - 包名填 `android` 会报 `SecurityException: callerPackageName does not match calling uid`（app_process UID 2000 对应 shell 包名）
- 公开 API 路径暂未走通：`ActivityThread.systemMain().getSystemContext()` 的包名是 `android`，`MediaRouter2.getInstance(Context)` 因包名 / uid 不匹配报错；尝试 `createPackageContext("com.android.shell", 0)` 得到 `com.android.shell` 的 Context，但初始化又遇到 NPE，未继续深挖

### 1.2 尚未验证：真正的路由切换

- 服务代理上确实暴露了写接口：
  - `transferToRouteWithRouter2(IMediaRouter2, String, MediaRoute2Info, RoutingChangeInfo)`
  - `transferToRouteWithManager(IMediaRouter2Manager, int, String, MediaRoute2Info, UserHandle, String, RoutingChangeInfo)`
  - `selectRouteWithRouter2` / `selectRouteWithManager`
  - `showMediaOutputSwitcherWithRouter2(String, MediaSession$Token)`（打开系统输出选择器）
- 难点：router / manager 是回调 Binder 接口，需要真正实现并注册 `IMediaRouter2` 或 `IMediaRouter2Manager`（或找到无需回调的直接路径）；`IMediaRouter2Manager` / `MediaRouter2` 及 `MediaRoute2Info` 的类虽然可见，但构造、权限校验、OEM 行为都要真机验证
- **本次没有调用任何切换接口、没有改 App、没有改用户当前音频输出**

### 1.3 正式开发时的验收

- [ ] 真机双向切换成功：蓝牙耳机 → 手机扬声器 → 再回蓝牙耳机，声音实际走新路由而不是只改显示
- [ ] 切换后音乐不中断或可接受地自动继续；`dumpsys media_router` 的 selectedRoutes 与目标一致
- [ ] 至少验证一个非 HyperOS ROM / 另一家 OEM，能力不足时给出清晰提示而不是假按钮
- [ ] 多蓝牙设备 / 无蓝牙设备 / 通话中不提供误导性入口；应用退出不破坏系统默认路由
- [ ] 界面位置与交互方式确定后再动代码；当前仅保留计划

---

## 2. 之后优先：适配更多音乐 App

### 2.1 目标

目前最完整的功能（封面 / 时长 / 进度拖动 / 喜欢）主要围绕**网易云音乐**打穿。下一步让它成为一个真正多播放器的桌面控制器：

- 国内常见：QQ 音乐、酷狗音乐、酷我音乐、小米音乐、华为音乐
- 国际：Spotify、YouTube Music、Apple Music（看 Android 端会话是否可读）
- 本地 / 开源播放器：椒盐音乐、Poweramp、Musicolet、VLC 等

> 所有这些都**尚未逐一验证**，列出来是测试目标而不是兼容承诺。

### 2.2 先做「能力矩阵」

做一个可自动采集的最小测试工具（或在设置 → 诊断里加「复制兼容性报告」），在播放不同 App 时收集：

| 维度 | 要确认的东西 |
|---|---|
| 会话识别 | 包名、`Media button session` 是否指向它、`active=true` 的 block、多会话并存怎么选 |
| 基础状态 | 标题 / 艺人 / 专辑 / 所属 App、播放态、`position` / `speed` / `updated` |
| 元数据 | `DURATION`、`ALBUM_ART` / `ART_URI`、`USER_RATING` 有没有、格式是什么 |
| 标准控制 | `cmd media_session dispatch` 的 play/pause/next/prev 是否响应 |
| 进度 | `seekTo` 调用前后 `afterRaw/afterNow` 是否变化、暂停时能否 seek |
| 喜欢 | 有没有自定义 action、真实 action 字符串、发完后的状态回读 / 图标 id 变化 |
| 倍速 | `PlaybackState.speed` 可读吗？有没有可调接口 / 自定义动作？ |
| 稳定性 | 连续切歌、锁屏、切后台、蓝牙重连后是否还正常 |

输出一张 `docs/compat-matrix.md`（计划）：

| App | 包名 | 基础控制 | 元数据 / 封面 | Seek | 喜欢 | 倍速 | 备注 |
|---|---|---|---|---|---|---|---|
| 网易云音乐 | `com.netease.cloudmusic` | ✅ | ✅ | ✅（v0.6.3） | ✅ `com.netease.cloudmusic.STAR` | 🟡 待探测 | 主要测试环境：Xiaomi 15；历史版本多为 HyperOS 2 / Android 15，2026-12-18 路由探针在 HyperOS 4.0 / Android 17 (SDK 37) |
| QQ 音乐 | `com.tencent.qqmusic` | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | 待测 |
| 酷狗音乐 | `com.kugou.android` | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | 待测 |
| 酷我音乐 | `cn.kuwo.player` | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | 待测 |
| 小米音乐 | `com.miui.player` | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | 待测 |
| Spotify | `com.spotify.music` | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | 待测 |
| 本地播放器 | 多个 | ⬜ | ⬜ | ⬜ | ⬜ | ⬜ | 选 2~3 个代表 |

图例：✅ 已实测支持 / 🟡 部分或待确认 / ⬜ 未开始。

### 2.2.1 尚未实现的高级信息（结论仅限当前网易云实测，不代表其它播放器）

| 信息 | 当前实现 | 网易云音乐（本次测试）观察 | 其它播放器 |
|---|---|---|---|
| 歌词正文 | ⬜ 未实现 | 当前 `MediaMetadata` 无歌词文本；自定义动作 `lyric` 只是打开歌词页的入口 | 未测，可能由其它 App 在 metadata / extras / 自有接口提供 |
| 歌单 / 播放队列 | ⬜ 未实现 | 之前 `QueueProbe` 的 `getQueue()` 返回空，未向 shell 暴露队列 | 未测，本地播放器等可能填 queue；未来按 App 重新验证 |
| 播放顺序 / 循环模式 | ⬜ 未实现 | 会话只看到名为 `播放模式`、`播放倍速` 的自定义动作，extras 内容与当前模式未解析、未验证 | 未测，不同 App 可能通过 extras / 自定义动作暴露或提供控制 |
| 收藏 | ⬜ 未实现 | 有 `收藏` 自定义动作名，未解析 / 未适配；与红心 `喜欢` 是不同动作 | 未测 |

> 这些条目的状态是“**暂未实现 / 暂未适配**”，不是“Android 做不到”，也不是“以后所有播放器都不行”。未来若某个 App 提供，就单独增加对应适配与验收记录。以前的 v0.1 文档里把这些写成“明确排除”的措辞已过时，以此处为准。

### 2.3 技术方案

**短期（不改架构，先吃标准协议）**

- 桥接选择当前活跃会话时不要写死包名偏好网易云，而是以 `Media button session` + 播放态 + `active` 为准；多活跃会话提供设置项手动选
- `customActions` 里读取 `action` 与 `displayName`，把已知的网易云 `STAR` 作为适配器；其他 App 先识别是否存在 like/收藏，列出原始字符串方便收集
- 音乐 App 有的用 `ALBUM_ART`，有的只给 `ALBUM_ART_URI` / `ART`，桥接需补 URI 读取分支
- UI 按钮显隐与禁用按「当前桥接能力」决定：`can_seek / can_like / has_cover / has_duration`

**中期（引入播放器适配层）**

在 `crates/media-core` 与 `bridge/Bridge.java` 之间加一个逻辑适配器（名字待定：`PlayerProfile`）：

- **标准 MediaSession 适配器**：任何 App 都能用的通用读 + transport controls + seek（如果系统控制器允许）
- **App 适配器**：每个 App 一个 profile：包名、已知动作名、专属字段、已知坑（如是否只在解锁时有效）
- **未知 App 的 generic fallback**：只显示基础控制和已探测到的能力
- 适配器数据尽量声明式配置，不去逆向加密 / 绕过会员或 DRM，只调用公开的 MediaSession 控制器 / 自定义媒体动作

**长期（可选的贡献者友好）**

- 在设置页提供「导出诊断」：用户点一下就能复制当前 `dumpsys media_session` 关键块 + 桥接 JSON + 能力矩阵，无需自己拼并敏化隐私信息（不收集通知内容）
- GitHub issue 模板：手机型号 / ROM 版本 / App 名称版本 / 期望能力 / 诊断输出

### 2.4 验收标准

- [ ] 至少 3 个不同音乐 App 在真机上能稳定显示标题 / 进度 / 控制
- [ ] 每个 App 的「能否 seek / 能否喜欢」有明确结论并记录在矩阵
- [ ] 不支持的能力不出现假按钮；切换 App 时 UI 自动刷新
- [ ] 网易云音乐现有全部功能无回归
- [ ] 至少覆盖一台非 HyperOS 设备的兼容记录（有用户提供即可）

### 2.5 风险

- 某些 App 不在 MediaSession 暴露完整元数据或 `seekTo`（例如只给直播 / 流媒体或会员曲目）→ 只能不支持
- `app_process` 可能被部分 ROM / SELinux 限制 → 返回清晰原因，降级到基础控制
- 国内 App 的自定义动作名 / 常量随版本变化 → 探测失败要能记录并回退，不把特定版本写死成唯一可能

---

## 3. 后续：听书场景

听书 / 播客 / 曲艺 / 课程和音乐的使用方式很不同：**一集可能 30 分钟到几小时、按章节、经常锁屏听、需要倍速和定时结束**。目标不是把音乐 UI 硬套过去，而是让它成为舒服的听书遥控器。

### 3.1 候选 App（待实测）

喜马拉雅、番茄畅听、微信读书（听书）、得到、小宇宙（播客）、Apple Podcasts 等。同样，先看它们有没有把章节 / 时长 / 播放速度暴露给 MediaSession；没有的只能当普通播放器控制。

### 3.2 功能点

- **超长时长显示**：超过 1 小时保持 `h:mm:ss` 或 `mm:ss` 一致规则，不让进度行被大数字挤爆
- **章节信息**：若 MediaSession metadata 有 `MEDIA_ID` / `ALBUM` / `TITLE` 或 queue / description 能反映章节，展示「第 12 章 · 标题」；否则不强求
- **上一章 / 下一章**：App 通常映射到媒体 `skipToNext/Previous`；有的可能自定义动作，需逐个适配；要和「上一集」区分清楚
- **续播 / 记忆位置**：App 自己会记；桌面端只准确显示实际位置，拖动后回读真实位置
- **定时停止（Sleep Timer，探索项）**：到点暂停（或渐弱）需要桌面端计时并发 `pause`，要确保只在正在播放时执行、可取消、不会误暂停其它 App 的音频；是否与系统媒体按钮冲突要测试
- **闹钟 / 通知不干扰**：提醒和来电面板的优先级已由系统媒体会话状态处理

### 3.3 验收标准

- [ ] 至少 2 个听书 / 播客 App 的时长、进度、暂停续播稳定
- [ ] 长音频拖动后位置校准误差 < 2 秒（以 `dumpsys` 的 afterNow 为准）
- [ ] 章节能力若 App 不暴露，UI 隐藏章节按钮而不是报错
- [ ] 定时停止可取消，退出程序或暂停后不残留

---

## 4. 后续：倍速控制

想用于音乐 / 播客 / 听书：常见预设 `0.75× / 1.0× / 1.25× / 1.5× / 2.0×`。

### 4.1 分两步：先读，再写

1. **读当前速度**：桥接读 `PlaybackState.getPlaybackSpeed()`；界面只在可读时展示当前倍速（例如 `1.5×` 小徽标）
2. **设速度**：先尝试系统媒体控制器能提供的标准能力；不同 Android 版本 / App 实现差异大，如果系统接口不可写，再查 App 是否暴露自定义动作；若都不行，这个 App 标记为不支持倍速

> 不通过修改 App 私有数据、注入 / Hook 等重手段来“强制”改速，保持零安装、可逆、可退出。

### 4.2 UI 设计草案

- 控制行右侧 / 设置 popover 放一个小 `1.0×` 胶囊；点击循环或弹出预设列表
- 只对 `can_set_speed == true` 的会话显示；切歌 / 切 App 后从回读状态刷新
- 记住上次选择（可选“新 App 默认 1.0×”），但 UI 始终以手机真实状态为准

### 4.3 验收标准

- [ ] 至少一个真实播放场景可以切换 1.0× 与 1.5× 并从 `dumpsys / PlaybackState` 回读确认
- [ ] 不支持的 App 自动隐藏，不报错、不影响播放
- [ ] 切歌 / 重启 / 换 App 后 UI 与实际倍速一致

---

## 5. 其它想法池（按兴趣，不承诺）

- 歌词 / 歌单队列 / 播放模式 / 收藏：当前仅在网易云上未接通；以后按播放器单独探测，结果可能不同，不作为跨 App 的否定结论
- 蓝牙耳机左右 / 充电仓电量（系统弹窗有但不代表 shell 可读，可能需要厂商协议）
- 更省资源的轮询：现在 500ms 一次 adb shell；探索事件驱动或按需降频
- 主题与外观：更丰富的主题、可选透明磨砂玻璃（之前的毛玻璃探索因透明 WebView2 合成问题暂缓）
- 测试与发布：更多自动化 UI 截图、跨 DPI 测试、Windows 10/11 回归清单、Release CI 交叉编译

---

## 6. 里程碑建议

| 里程碑 | 内容 | 完成标志 |
|---|---|---|
| **M6.5 · 音频输出切换（下一步）** | 验证 `IMediaRouterService` 实际 transfer / 回调注册；电脑卡片切换手机媒体输出 | 真机双向切换成功 + 至少 1 个其它 ROM 的兼容记录 |
| **M7 · 多 App 探测** | 诊断导出 + 能力矩阵 + 桥接通用化（不把网易云写死） | 至少 3 个 App 真机数据进矩阵，通用控制稳定 |
| **M8 · 音乐 App 扩展** | QQ / 酷狗 / 酷我 / Spotify 等按结果适配 like/seek/cover | 至少 2 个新 App 全部或部分高级能力通过 |
| **M9 · 听书模式** | 长音频显示、章节（若可得）、定时停止 | 2 个听书 App 稳定使用 |
| **M10 · 倍速** | 读取速度 + 预设倍速 + 回落 | 1 个以上 App 真机验证，失败 App 隐藏 |
| **M11 · 打磨发布** | 文档、发布包、回归测试、社区 issue 模板 | 形成可复制的用户贡献流程 |

---

## 7. 如何贡献 / 提需求

带着下面信息开 GitHub issue 会非常高效：

- 手机型号、ROM / Android 版本、桌面 Windows 版本
- 音乐 / 听书 App 名称、版本
- 想要的功能：播放控制 / 封面 / 进度拖动 / 喜欢 / 倍速 / 听书章节…
- 代码构建与运行日志（设置 → 关于或命令行启动时 stderr 的 `[poll]` / `[bridge]`）
- `adb shell dumpsys media_session` 中当前 App 的 block（可隐去不相关的歌曲信息；但保留 `actions=`, `custom actions=[...]`, `metadata:`, `package=` 等字段）

不要求你懂 Rust / Java —— 只要提供一份真实设备上的「能做 / 不能做」测试结果，就能帮助把适配矩阵填满。
