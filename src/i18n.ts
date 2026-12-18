/**
 * 极简 i18n：一个字面量字典 + 占位符替换，不引第三方库。
 *
 * 语言来源优先级：config.ini 里 `lang`（zh / en）→ 系统语言 → 兜底英文。
 * `auto` 表示跟随系统（`navigator.language` 以 zh 开头则中文）。
 */

export type Lang = "zh" | "en";

const zh = {
  // 主界面
  "player.nothing": "手机没有在播放",
  "player.offline": "未连接",
  "player.hint.play": "在手机上按一下播放，这里会跟上",
  "player.hint.reconnect": "检查无线调试是否还连着",
  "player.prev": "上一首",
  "player.next": "下一首",
  "player.pause": "暂停",
  "player.play": "播放",
  "player.like": "喜欢",
  "player.liked": "已喜欢，再点取消",
  "player.like.failed": "喜欢失败：这首歌没有可用的喜欢动作",
  "player.seek": "拖动跳转播放位置",
  "player.close": "隐藏到托盘",
  "player.close.tip": "隐藏到托盘（从托盘图标可以再打开）",
  "player.battery": "电量 {level}%",
  "player.charging": "充电中",
  "player.notCharging": "未充电",
  "player.temp": "{v} ℃",

  // 设置
  "set.title": "设置",
  "set.back": "‹ 返回",
  "set.serial": "手机地址",
  "set.serial.ph": "点「发现」或手填 ip:端口",
  "set.discover": "发现",
  "set.adb": "adb 路径",
  "set.adb.ph": "留空自动探测（exe 同目录 adb\\adb.exe）",
  "set.save": "保存",
  "set.saving": "保存中…",
  "set.savedOk": "已保存，连上了",
  "set.savedFail": "已保存，但没连上：地址对吗？手机无线调试开着吗？",
  "set.scanning": "扫描中…",
  "set.scanNone": "没扫到：手机无线调试开着？和电脑同一 Wi-Fi？",
  "set.scanErr": "扫描失败：{e}",
  "set.saveErr": "保存失败：{e}",
  "set.mdns": "mDNS",
  "set.onTop": "置顶",
  "set.snap": "吸附",
  "set.snap.tip": "拖到屏幕边缘 16px 内自动贴边",
  "set.autohide": "贴边隐藏",
  "set.autohide.tip": "贴边后鼠标移开就缩进屏幕，只留一条边",
  "set.autostart": "开机自启",
  "set.autostart.tip": "登录系统后自动运行，启动时只进托盘不弹窗",
  "set.lang": "语言",
  "set.accent": "主题色",
  "set.accent.cover": "跟随封面",
  "set.accent.custom": "自定义",
  "set.lang.auto": "跟随系统",
  // 通话
  "call.incoming": "来电",
  "call.inCall": "通话中",
  "call.unknown": "未知号码",
  "call.autoIn": "{n} 秒后自动接听",
  "call.accept": "接听",
  "call.end": "拒接 / 挂断",
  "set.call": "来电",
  "set.call.enable": "显示接听/拒接",
  "set.call.auto": "自动接听",
  "set.call.delay": "等待",
  "set.call.delay.unit": "秒",
  "set.call.quiet": "通话时勿扰",
  "set.call.pop": "来电跳到屏幕中央偏下",
  "set.devices": "可用设备",
  "set.devices.empty": "没发现设备，点「发现」扫一下",
  "set.devices.cur": "当前",
  "set.devices.usb": "USB",
  "set.devices.wifi": "无线",
  "set.devices.mdns": "mDNS",

  // 诊断
  "diag.title": "设备诊断",
  "diag.battery": "电量",
  "diag.temp": "电池温度",
  "diag.voltage": "电池电压",
  "diag.model": "手机型号",
  "diag.output": "输出设备",
  "diag.codec": "蓝牙编码",
  "diag.rate": "采样 / 位深",
  "diag.channels": "声道",
  "diag.wifi": "Wi-Fi",
  "diag.signal": "信号 / 频段",
  "diag.link": "速率 / 标准",
  "diag.fail": "读取失败",
  "diag.connected": "已连接",
  "diag.disconnected": "未连接",
  "diag.stereo": "立体声",
  "diag.mono": "单声道",
  "diag.noCodec": "未协商",
  "diag.warn": "正在播放，但声音没走蓝牙",
  "plug.none": "未充电",
  "plug.ac": "充电器",
  "plug.usb": "USB 供电",
  "plug.wireless": "无线充电",
  "plug.multiple": "多路供电",
} as const;

const en: Record<keyof typeof zh, string> = {
  "player.nothing": "Nothing playing",
  "player.offline": "Not connected",
  "player.hint.play": "Press play on the phone and it will show up here",
  "player.hint.reconnect": "Check whether wireless debugging is still on",
  "player.prev": "Previous",
  "player.next": "Next",
  "player.pause": "Pause",
  "player.play": "Play",
  "player.like": "Like",
  "player.liked": "Liked — click to undo",
  "player.like.failed": "Couldn't like: no like action on this song",
  "player.seek": "Drag to seek",
  "player.close": "Hide to tray",
  "player.close.tip": "Hide to tray (reopen from the tray icon)",
  "player.battery": "Battery {level}%",
  "player.charging": "Charging",
  "player.notCharging": "Not charging",
  "player.temp": "{v} ℃",

  "set.title": "Settings",
  "set.back": "‹ Back",
  "set.serial": "Phone address",
  "set.serial.ph": "Hit Discover or type ip:port",
  "set.discover": "Discover",
  "set.adb": "adb path",
  "set.adb.ph": "Empty = auto (adb\\adb.exe next to the exe)",
  "set.save": "Save",
  "set.saving": "Saving…",
  "set.savedOk": "Saved and connected",
  "set.savedFail": "Saved, but not connected. Right address? Wireless debugging on?",
  "set.scanning": "Scanning…",
  "set.scanNone": "Nothing found. Wireless debugging on? Same Wi-Fi?",
  "set.scanErr": "Scan failed: {e}",
  "set.saveErr": "Save failed: {e}",
  "set.mdns": "mDNS",
  "set.onTop": "Always on top",
  "set.snap": "Snap",
  "set.snap.tip": "Snap to the screen edge within 16px",
  "set.autohide": "Auto hide",
  "set.autohide.tip": "Slide off screen when the mouse leaves, leaving a thin edge",
  "set.autostart": "Start with Windows",
  "set.autostart.tip": "Run on login, start hidden in the tray",
  "set.lang": "Language",
  "set.accent": "Accent",
  "set.accent.cover": "From cover",
  "set.accent.custom": "Custom",
  "set.lang.auto": "System",
  // call
  "call.incoming": "Incoming",
  "call.inCall": "In call",
  "call.unknown": "Unknown number",
  "call.autoIn": "Auto answer in {n}s",
  "call.accept": "Answer",
  "call.end": "Decline / Hang up",
  "set.call": "Calls",
  "set.call.enable": "Show answer/decline",
  "set.call.auto": "Auto answer",
  "set.call.delay": "Wait",
  "set.call.delay.unit": "s",
  "set.call.quiet": "Quiet during call",
  "set.call.pop": "Pop to lower center",
  "set.devices": "Devices",
  "set.devices.empty": "Nothing found yet — hit Discover",
  "set.devices.cur": "current",
  "set.devices.usb": "USB",
  "set.devices.wifi": "Wi-Fi",
  "set.devices.mdns": "mDNS",

  "diag.title": "Device status",
  "diag.battery": "Battery",
  "diag.temp": "Battery temp",
  "diag.voltage": "Battery voltage",
  "diag.model": "Phone model",
  "diag.output": "Output",
  "diag.codec": "BT codec",
  "diag.rate": "Sample / bits",
  "diag.channels": "Channels",
  "diag.wifi": "Wi-Fi",
  "diag.signal": "Signal / band",
  "diag.link": "Link / standard",
  "diag.fail": "unavailable",
  "diag.connected": "connected",
  "diag.disconnected": "disconnected",
  "diag.stereo": "stereo",
  "diag.mono": "mono",
  "diag.noCodec": "not negotiated",
  "diag.warn": "Playing, but audio is not routed to Bluetooth",
  "plug.none": "not charging",
  "plug.ac": "charger",
  "plug.usb": "USB power",
  "plug.wireless": "wireless",
  "plug.multiple": "multiple sources",
};

const dicts = { zh, en };

let current: Lang = "zh";

export function resolveLang(cfg: string): Lang {
  if (cfg === "zh" || cfg === "en") return cfg;
  const nav = (typeof navigator !== "undefined" ? navigator.language : "en") || "en";
  return nav.toLowerCase().startsWith("zh") ? "zh" : "en";
}

export function setLang(l: Lang) {
  current = l;
  if (typeof document !== "undefined") document.documentElement.lang = l;
}

export function getLang(): Lang {
  return current;
}

export type TKey = keyof typeof zh;

export function t(key: TKey, vars?: Record<string, string | number>): string {
  let s: string = dicts[current][key] ?? dicts.zh[key] ?? String(key);
  if (vars) {
    for (const [k, v] of Object.entries(vars)) s = s.split(`{${k}}`).join(String(v));
  }
  return s;
}
