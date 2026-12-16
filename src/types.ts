export interface NowPlaying {
  connected: boolean;
  package: string;
  app: string;
  title: string;
  artist: string;
  album: string;
  playing: boolean;
  state: string;
  position_ms: number;
  updated_ms: number;
  speed: number;
  /** 网易云：true=红心喜欢，false=未喜欢，null=不支持/未知 */
  liked: boolean | null;
}

/** 桥接程序补回来的信息：总时长 + 封面（按曲目 key 对齐） */
export interface Extra {
  key: string;
  json: string | null;
  art: string | null;
}

export interface ExtraInfo {
  key: string;
  duration: number;
  art: string | null;
}

export interface Snapshot {
  now: NowPlaying;
  volume: number;
  volume_max: number;
  uptime_ms: number;
  /** 来电状态（0 空闲 / 1 响铃 / 2 通话中） */
  call: CallInfo;
}

export const EMPTY_SNAPSHOT: Snapshot = {
  now: {
    connected: false,
    package: "",
    app: "",
    title: "",
    artist: "",
    album: "",
    playing: false,
    state: "NONE",
    position_ms: 0,
    updated_ms: 0,
    speed: 1,
    liked: null,
  },
  volume: 0,
  volume_max: 150,
  uptime_ms: 0,
  call: { state: 0, number: "", countdown: -1 },
};

/** 浏览器里跑 `pnpm dev` 时的假数据，方便调 UI。 */
export const MOCK_SNAPSHOT: Snapshot = {
  now: {
    connected: true,
    package: "com.netease.cloudmusic",
    app: "网易云音乐",
    title: "茫",
    artist: "李润祺",
    album: "茫",
    playing: true,
    state: "PLAYING",
    position_ms: 106000,
    updated_ms: 0,
    speed: 1,
    liked: false,
  },
  volume: 38,
  volume_max: 150,
  uptime_ms: 0,
  call: { state: 0, number: "", countdown: -1 },
};

export const isTauri = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export interface CallInfo {
  state: number;      // 0 空闲 / 1 来电 / 2 通话中
  number: string;
  countdown: number;  // 自动接听倒计时（秒），-1 = 不显示
}

export interface Cfg {
  serial: string;
  adb: string;
  discover: boolean;
  poll_ms: number;
  always_on_top: boolean;
  /** 拖到屏幕边缘 16px 内自动吸附 */
  snap: boolean;
  /** 贴边后鼠标移开自动缩进屏幕 */
  autohide: boolean;
  /** 开机自动启动（系统侧：HKCU Run / XDG autostart） */
  autostart: boolean;
  /** auto / zh / en */
  lang: string;
  /** 主题色：cover = 跟封面主色，否则 #rrggbb */
  accent: string;
  call_enabled: boolean;
  auto_answer: boolean;
  answer_delay: number;
  call_quiet: boolean;
  pop_center: boolean;
  ini: string;
}

/** `devices_list` 返回的可选设备 */
export interface DeviceEntry {
  serial: string;
  label: string;
  /** usb / wifi / mdns */
  source: string;
  current: boolean;
}

/* ---------------- 手机本机状态（FR-1..FR-3） ---------------- */

export type Plug = "none" | "ac" | "usb" | "wireless" | "multiple";

export interface Battery {
  level: number | null;
  charging: boolean | null;
  plug: Plug;
  temp_c: number | null;
  voltage_mv: number | null;
}

export type RouteKind = "unknown" | "speaker" | "headset" | "bt_a2dp" | "ble" | "usb";

export interface A2dp {
  codec: string;
  sample_rate: number | null;
  bits: number | null;
  channels: number | null;
}

export interface RouteInfo {
  kind: RouteKind;
  device_name: string | null;
  a2dp: A2dp | null;
  bt_active_but_not_routing: boolean;
}

export interface Wifi {
  connected: boolean;
  ssid: string | null;
  rssi: number | null;
  freq_mhz: number | null;
  link_mbps: number | null;
  standard: string | null;
}

export interface DeviceStatus {
  model: string | null;
  battery: Battery;
  route: RouteInfo;
  wifi: Wifi;
}

export const EMPTY_DEVICE: DeviceStatus = {
  model: null,
  battery: { level: null, charging: null, plug: "none", temp_c: null, voltage_mv: null },
  route: {
    kind: "unknown",
    device_name: null,
    a2dp: null,
    bt_active_but_not_routing: false,
  },
  wifi: { connected: false, ssid: null, rssi: null, freq_mhz: null, link_mbps: null, standard: null },
};

/** 只给名字：蓝牙→耳机名，外放→手机型号。 */
export function routeName(d: DeviceStatus): string {
  const r = d.route;
  switch (r.kind) {
    case "bt_a2dp":
    case "ble":
      return r.device_name ?? "蓝牙设备";
    case "headset":
      return "有线耳机";
    case "usb":
      return "USB 音频";
    case "speaker":
      return d.model ?? "扬声器";
    default:
      return d.model ?? "—";
  }
}

/** 只给编码与规格：LDAC 96k/32b（非蓝牙为空串）。 */
export function codecLine(d: DeviceStatus): string {
  const a = d.route.a2dp;
  if (!a) return "";
  const rate = a.sample_rate ? `${Math.round(a.sample_rate / 1000)}k` : "";
  const depth = a.bits ? `${a.bits}b` : "";
  const spec = [rate, depth].filter(Boolean).join("/");
  return [a.codec, spec].filter(Boolean).join(" ");
}

/** 主窗口/封面角标用的短标签。 */
export function routeShort(d: DeviceStatus): string {
  const r = d.route;
  switch (r.kind) {
    case "bt_a2dp":
    case "ble": {
      const name = r.device_name ?? "蓝牙设备";
      return r.a2dp?.codec ? `${name} · ${r.a2dp.codec}` : name;
    }
    case "headset":
      return "有线耳机";
    case "usb":
      return "USB 音频";
    case "speaker":
      // 不外放时写手机型号，比"扬声器"更有信息量
      return d.model ?? "扬声器";
    default:
      return d.model ?? "—";
  }
}

/** 主界面第二行用的紧凑写法：名字 · 编码 96k/32b（详细版权在 tooltip 里） */
export function routeLine(d: DeviceStatus): string {
  const r = d.route;
  const bits = [routeShort(d)];
  if (r.a2dp) {
    const a = r.a2dp;
    const rate = a.sample_rate ? `${Math.round(a.sample_rate / 1000)}k` : null;
    const depth = a.bits ? `${a.bits}b` : null;
    const spec = [rate, depth].filter(Boolean).join("/");
    if (spec) bits.push(spec);
  }
  return bits.join(" · ");
}

export function routeFull(d: DeviceStatus): string {
  const r = d.route;
  const bits = [routeShort(d)];
  if (r.a2dp) {
    const a = r.a2dp;
    const spec = [
      a.sample_rate ? `${(a.sample_rate / 1000).toFixed(1)} kHz` : null,
      a.bits ? `${a.bits} bit` : null,
      a.channels === 2 ? "立体声" : a.channels === 1 ? "单声道" : null,
    ].filter(Boolean);
    if (spec.length) bits.push(spec.join(" / "));
  }
  if (r.bt_active_but_not_routing) bits.push("（蓝牙在线但未走蓝牙）");
  return bits.join(" · ");
}
