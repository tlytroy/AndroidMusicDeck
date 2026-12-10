//! 手机本机状态解析：电量 / 音频输出路由 / Wi-Fi。
//!
//! 三个来源都是 `dumpsys` 的文本，格式随 ROM 漂移，所以**每个字段都可选**：
//! 解析不出来就是 `None`，绝不让整体失败——UI 上显示 `--` 比抛错有用。
//!
//! 对应文档：`docs/ARCHITECTURE.md` 2.1 节、`docs/PRD.md` FR-1/FR-2/FR-3。

use serde::{Deserialize, Serialize};

/// 充电方式。多口同时供电时记 `Multiple`。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Plug {
    #[default]
    None,
    Ac,
    Usb,
    Wireless,
    Multiple,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Battery {
    pub level: Option<u8>,
    pub charging: Option<bool>,
    pub plug: Plug,
    /// 摄氏度，已从 0.1℃ 换算
    pub temp_c: Option<f32>,
    pub voltage_mv: Option<u32>,
}

/// `STREAM_MUSIC` 的实际输出设备类型。这是「声音去了哪」的唯一权威。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RouteKind {
    #[default]
    Unknown,
    Speaker,
    Headset,
    BtA2dp,
    Ble,
    Usb,
}

impl RouteKind {
    /// 从 `Devices: bt_a2dp(80)` 这种 token 判定类型。
    pub fn from_token(tok: &str) -> Self {
        let t = tok.trim().to_ascii_lowercase();
        if t.contains("bt_a2dp") {
            RouteKind::BtA2dp
        } else if t.contains("ble_headset") || t.contains("ble_speaker") || t.contains("ble_broadcast")
        {
            RouteKind::Ble
        } else if t.contains("usb_headset") || t.contains("usb_device") {
            RouteKind::Usb
        } else if t.contains("headset") || t.contains("headphone") {
            RouteKind::Headset
        } else if t.contains("speaker") {
            RouteKind::Speaker
        } else {
            RouteKind::Unknown
        }
    }

    /// 中文短标签，主窗口直接显示。
    pub fn label(&self) -> &'static str {
        match self {
            RouteKind::Speaker => "扬声器",
            RouteKind::Headset => "有线耳机",
            RouteKind::BtA2dp => "蓝牙",
            RouteKind::Ble => "蓝牙 LE",
            RouteKind::Usb => "USB 音频",
            RouteKind::Unknown => "未知设备",
        }
    }
}

/// A2DP 实际协商出来的编码参数（`bluetooth_manager` 的 `mCodecConfig:` 行）
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct A2dp {
    pub codec: String,
    pub sample_rate: Option<u32>,
    pub bits: Option<u8>,
    pub channels: Option<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Route {
    pub kind: RouteKind,
    /// 仅当 `kind == BtA2dp` 时由 `bluetooth_manager` 的 `Active:` 行补齐
    pub device_name: Option<String>,
    /// 蓝牙连着、但声音没走蓝牙 —— 诊断页要显式提示，避免"以为在耳机里"
    pub bt_active_but_not_routing: bool,
    pub a2dp: Option<A2dp>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Wifi {
    pub connected: bool,
    pub ssid: Option<String>,
    pub rssi: Option<i32>,
    pub freq_mhz: Option<u32>,
    pub link_mbps: Option<u32>,
    pub standard: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DeviceStatus {
    /// 手机型号，如 `Xiaomi 15`（`ro.product.marketname`，取不到再退 `ro.product.model`）
    pub model: Option<String>,
    pub battery: Battery,
    pub route: Route,
    pub wifi: Wifi,
}

/// 各源是否刷新过；`false` 的源要沿用缓存里的旧值。
#[derive(Debug, Clone, Copy, Default)]
pub struct Fresh {
    pub model: bool,
    pub battery: bool,
    pub route: bool,
    pub wifi: bool,
}

// ---------------------------------------------------------------- battery

/// 解析 `dumpsys battery`。
pub fn parse_battery(s: &str) -> Battery {
    let mut b = Battery::default();
    let mut ac = false;
    let mut usb = false;
    let mut wireless = false;

    for line in s.lines() {
        let Some((k, v)) = line.split_once(':') else {
            continue;
        };
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim();
        match key.as_str() {
            "level" => b.level = val.parse::<i32>().ok().map(|n| n.clamp(0, 100) as u8),
            "status" => {
                // 2 = charging, 5 = full
                b.charging = val.parse::<u8>().ok().map(|n| n == 2 || n == 5);
            }
            "voltage" => b.voltage_mv = val.parse::<u32>().ok().filter(|n| *n > 0),
            "temperature" => {
                b.temp_c = val
                    .parse::<f32>()
                    .ok()
                    .map(|t| (t / 10.0 * 10.0).round() / 10.0)
                    .filter(|t| *t > -40.0 && *t < 120.0)
            }
            "ac powered" => ac = eq_true(val),
            "usb powered" => usb = eq_true(val),
            "wireless powered" => wireless = eq_true(val),
            _ => {}
        }
    }

    b.plug = match (ac, usb, wireless) {
        (true, true, _) | (true, _, true) | (_, true, true) => Plug::Multiple,
        (true, false, false) => Plug::Ac,
        (false, true, false) => Plug::Usb,
        (false, false, true) => Plug::Wireless,
        _ => Plug::None,
    };
    if b.plug != Plug::None && b.charging.is_none() {
        b.charging = Some(true);
    }
    b
}

fn eq_true(v: &str) -> bool {
    matches!(v.trim().to_ascii_lowercase().as_str(), "true" | "yes" | "1")
}

// ---------------------------------------------------------------- route

/// `mCodecConfig: {codecName:AAC,mCodecType:1,...,mSampleRate:0x1(44100),mBitsPerSample:0x1(16),mChannelMode:0x2(STEREO)}`
///
/// `0x0(NONE)` 表示还没协商出来，按未知处理。
pub fn parse_codec(bt: &str) -> Option<A2dp> {
    let line = bt
        .lines()
        .find(|l| l.contains("mCodecConfig:") && l.contains("codecName:"))?;
    let codec = line
        .split("codecName:")
        .nth(1)?
        .split(',')
        .next()?
        .trim()
        .to_string();
    if codec.is_empty() {
        return None;
    }
    let in_parens = |key: &str| -> Option<u32> {
        let rest = line.split(key).nth(1)?;
        let open = rest.find('(')?;
        let close = rest[open..].find(')')? + open;
        rest[open + 1..close].trim().parse().ok()
    };
    let channels = line.split("mChannelMode:").nth(1).and_then(|r| {
        let open = r.find('(')?;
        let close = r[open..].find(')')? + open;
        match &r[open + 1..close] {
            "STEREO" => Some(2),
            "MONO" => Some(1),
            _ => None,
        }
    });
    Some(A2dp {
        codec,
        sample_rate: in_parens("mSampleRate:"),
        bits: in_parens("mBitsPerSample:").map(|v| v as u8),
        channels,
    })
}

/// `getprop ro.product.marketname` + `ro.product.model`（两行），取第一个非空。
pub fn parse_model(props: &str) -> Option<String> {
    props
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .map(str::to_string)
}

/// 解析 `dumpsys audio` 的 `STREAM_MUSIC` 段 + `bluetooth_manager` 的 `Active:` 行。
///
/// 权威顺序（PRD FR-2）：
/// 1. `STREAM_MUSIC` 的 `Devices:` 决定"声音去哪"；
/// 2. 只有它是蓝牙时，才用 `Active:` 补名字；
/// 3. 蓝牙在线但路由不是蓝牙 → `bt_active_but_not_routing = true`。
pub fn parse_route(audio: &str, bt_active: &str) -> Route {
    let mut r = Route::default();

    for line in audio.lines() {
        let t = line.trim();
        if let Some(rest) = t.strip_prefix("Devices:") {
            // 取第一个设备 token，如 `bt_a2dp(80)` 或 `speaker(2)|bt_a2dp(80)`
            let first = rest
                .split(['|', ','])
                .map(|x| x.trim())
                .find(|x| !x.is_empty() && !x.starts_with("0x"));
            if let Some(tok) = first {
                r.kind = RouteKind::from_token(tok);
                break;
            }
        }
    }

    let bt_name = bt_active
        .lines()
        .find_map(|l| l.trim().strip_prefix("Active:"))
        .and_then(|rest| {
            // `XX:XX:XX:XX:F2:ED: REDMI Clip Neo` —— 前 17 字符是 MAC，其余是名字
            let rest = rest.trim();
            let name = if rest.len() > 17 && looks_like_mac(&rest[..17]) {
                rest[17..].trim_start_matches(':').trim()
            } else {
                rest
            };
            // 无连接时 HyperOS 打印 `Active: NULL` / `Active: 0`，都不是设备名
            let low = name.to_ascii_lowercase();
            if name.is_empty() || low == "null" || low == "none" || low == "0" {
                None
            } else {
                Some(name.to_string())
            }
        });

    // 蓝牙名字总是保留（诊断页要显示"蓝牙连着谁"），
    // 只有"连上了但声音没走蓝牙"才打标记 —— 播放时这才是异常，暂停时是正常的。
    let bt_on = bt_name.is_some();
    r.device_name = bt_name;
    r.bt_active_but_not_routing = bt_on && !matches!(r.kind, RouteKind::BtA2dp | RouteKind::Ble);
    if bt_on && matches!(r.kind, RouteKind::BtA2dp | RouteKind::Ble) {
        r.a2dp = parse_codec(bt_active);
    }
    r
}

/// `XX:XX:XX:XX:F2:ED` 形态判定（第 3/6/9/12/15 位是冒号）。
fn looks_like_mac(s: &str) -> bool {
    s.len() == 17
        && s.char_indices()
            .all(|(i, c)| {
                if matches!(i, 2 | 5 | 8 | 11 | 14) {
                    c == ':'
                } else {
                    // 有的 ROM 把 MAC 脱敏成 XX:XX:…，所以只要求"非冒号非空白"
                    c != ':' && !c.is_whitespace()
                }
            })
}

// ---------------------------------------------------------------- wifi

/// 解析 `cmd wifi status`。未连接时 `connected = false`，其余字段全空。
pub fn parse_wifi(s: &str) -> Wifi {
    let mut w = Wifi::default();
    let low = s.to_ascii_lowercase();

    if low.contains("wifi is connected to") {
        w.connected = true;
    }
    // 有些版本只有 WifiInfo 而没有上面那句
    if !w.connected && low.contains("supplicant state: completed") {
        w.connected = true;
    }

    if let Some(i) = s.find("SSID:") {
        let rest = &s[i + 5..];
        let rest = rest.trim_start().trim_start_matches('"');
        let end = rest.find('"').unwrap_or_else(|| rest.find(',').unwrap_or(rest.len()));
        let ssid = rest[..end].trim();
        if !ssid.is_empty() && ssid != "<unknown ssid>" {
            w.ssid = Some(ssid.to_string());
        }
    }

    w.rssi = find_num::<i32>(s, "RSSI:");
    w.freq_mhz = find_num::<u32>(s, "Frequency:");
    w.link_mbps = find_num::<u32>(s, "Link speed:");

    if let Some(i) = s.find("Wi-Fi standard:") {
        let rest = &s[i + "Wi-Fi standard:".len()..];
        let tok = rest
            .trim_start()
            .split([',', '\n'])
            .next()
            .unwrap_or("")
            .trim();
        if !tok.is_empty() {
            w.standard = Some(tok.to_string());
        }
    }

    if !w.connected {
        w.ssid = None;
        w.rssi = None;
        w.freq_mhz = None;
        w.link_mbps = None;
        w.standard = None;
    }
    w
}

/// 取 `KEY: 123` 里的数字；`Link speed: 1200Mbps` 这种带单位的也能取到。
fn find_num<T: std::str::FromStr>(s: &str, key: &str) -> Option<T> {
    let i = s.find(key)?;
    let rest = &s[i + key.len()..];
    let rest = rest.trim_start();
    let mut digits = String::new();
    for ch in rest.chars() {
        if ch.is_ascii_digit() || (ch == '-' && digits.is_empty()) {
            digits.push(ch);
        } else if ch == '.' {
            // 小数只保留到点前，够用（MHz/Mbps 都是整数）
            if digits.is_empty() {
                return None;
            }
            break;
        } else {
            break;
        }
    }
    digits.parse::<T>().ok()
}


// ---------------------------------------------------------------- 快照切分

pub const M_MDL: &str = "@@MDL@@";
pub const M_BAT: &str = "@@BAT@@";
pub const M_AUD: &str = "@@AUD@@";
pub const M_BT: &str = "@@BT@@";

/// 把 `device_snapshot` 的合并输出切回三段并解析。
///
/// 段落缺失说明那一项本轮没取（或命令失败），对应 `Fresh` 置 false，
/// 调用方应沿用缓存里的旧值而不是把 UI 清空。
pub fn split_snapshot(s: &str) -> (DeviceStatus, Fresh) {
    let mut st = DeviceStatus::default();
    let mut fresh = Fresh::default();

    let (mdl, rest) = split_at(s, M_MDL);
    if let Some(mdl) = mdl.filter(|x| !x.trim().is_empty()) {
        st.model = parse_model(mdl);
        fresh.model = st.model.is_some();
    }

    let (bat, rest) = split_at(rest, M_BAT);
    if let Some(bat) = bat.filter(|x| !x.trim().is_empty()) {
        st.battery = parse_battery(bat);
        fresh.battery = true;
    }

    let (aud, rest) = split_at(rest, M_AUD);
    let (bt, wifi) = match aud {
        Some(_) => {
            let (bt, tail) = split_at(rest, M_BT);
            (bt, tail)
        }
        None => (None, rest),
    };

    if let Some(aud) = aud {
        st.route = parse_route(aud, bt.unwrap_or(""));
        fresh.route = true;
    }
    if !wifi.trim().is_empty() {
        st.wifi = parse_wifi(wifi);
        fresh.wifi = true;
    }

    (st, fresh)
}

/// 按标记切成「前 / 后」；标记不存在时前半为 None、后半原样返回。
fn split_at<'a>(s: &'a str, marker: &str) -> (Option<&'a str>, &'a str) {
    match s.find(marker) {
        Some(i) => (Some(&s[..i]), &s[i + marker.len()..]),
        None => (None, s),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BATTERY: &str = "\
Current Battery Service state:
  AC powered: false
  USB powered: false
  Wireless powered: true
  Dock powered: false
  status: 5
  health: 2
  present: true
  level: 100
  scale: 100
  voltage: 4342
  temperature: 375
  technology: Li-ion
";

    const AUDIO_BT: &str = "\
  - STREAM_MUSIC:
     Muted: false
     Min: 0
     Max: 150
     streamVolume:38
     Current: 38 (speaker): 40, 38 (bt_a2dp): 38
     Devices: bt_a2dp(80)
     Volume Group:
     mCodecConfig: {codecName:AAC, 44100Hz, 16bit, STEREO}
  - STREAM_ALARM:
     Devices: speaker(2)
";

    const AUDIO_SPK: &str = "\
  - STREAM_MUSIC:
     Devices: speaker(2)
";

    const BT_ACTIVE: &str = "    Active: XX:XX:XX:XX:F2:ED: REDMI Clip Neo\n    mCodecConfig: {codecName:AAC,mCodecType:1,mCodecPriority:2001,mSampleRate:0x1(44100),mBitsPerSample:0x1(16),mChannelMode:0x2(STEREO)}\n";

    const WIFI_ON: &str = "\
Wifi is enabled
Wifi is connected to \"Mi 10 Pro\"
WifiInfo: SSID: \"Mi 10 Pro\", BSSID: xx, MAC: xx, Supplicant state: COMPLETED, Wi-Fi standard: 11ax, RSSI: -24, Link speed: 1200Mbps, Tx Link speed: 1200Mbps, Max Supported Tx Link speed: 2400Mbps, Frequency: 5180MHz, Net ID: 0, Metered hint: false, score: 60
";

    const WIFI_OFF: &str = "Wifi is disabled\n";

    #[test]
    fn battery_wireless_full() {
        let b = parse_battery(BATTERY);
        assert_eq!(b.level, Some(100));
        assert_eq!(b.charging, Some(true));
        assert_eq!(b.plug, Plug::Wireless);
        assert_eq!(b.voltage_mv, Some(4342));
        assert_eq!(b.temp_c, Some(37.5));
    }

    #[test]
    fn battery_absent_fields_are_none() {
        let b = parse_battery("Current Battery Service state:\n  level: 42\n");
        assert_eq!(b.level, Some(42));
        assert_eq!(b.plug, Plug::None);
        assert_eq!(b.temp_c, None);
        assert_eq!(b.charging, None);
    }

    #[test]
    fn route_bt_with_name_and_codec() {
        let r = parse_route(AUDIO_BT, BT_ACTIVE);
        assert_eq!(r.kind, RouteKind::BtA2dp);
        assert_eq!(r.device_name.as_deref(), Some("REDMI Clip Neo"));
        let a = r.a2dp.as_ref().expect("应解析出 A2DP 参数");
        assert_eq!(a.codec, "AAC");
        assert_eq!(a.sample_rate, Some(44100));
        assert_eq!(a.bits, Some(16));
        assert_eq!(a.channels, Some(2));
        assert!(!r.bt_active_but_not_routing);
    }

    #[test]
    fn route_speaker_while_bt_active_is_flagged() {
        let r = parse_route(AUDIO_SPK, BT_ACTIVE);
        assert_eq!(r.kind, RouteKind::Speaker);
        // 名字仍然保留，方便诊断页显示；只有标记说明"没在走蓝牙"
        assert_eq!(r.device_name.as_deref(), Some("REDMI Clip Neo"));
        assert!(r.bt_active_but_not_routing);
    }

    #[test]
    fn route_null_active_line_is_ignored() {
        let r = parse_route(AUDIO_SPK, "    Active: NULL\n    Active: 0\n");
        assert_eq!(r.device_name, None);
        assert!(!r.bt_active_but_not_routing);
    }

    #[test]
    fn route_without_bt() {
        let r = parse_route(AUDIO_SPK, "");
        assert_eq!(r.kind, RouteKind::Speaker);
        assert!(!r.bt_active_but_not_routing);
    }

    #[test]
    fn wifi_connected_fields() {
        let w = parse_wifi(WIFI_ON);
        assert!(w.connected);
        assert_eq!(w.ssid.as_deref(), Some("Mi 10 Pro"));
        assert_eq!(w.rssi, Some(-24));
        assert_eq!(w.freq_mhz, Some(5180));
        assert_eq!(w.link_mbps, Some(1200));
        assert_eq!(w.standard.as_deref(), Some("11ax"));
    }


    #[test]
    fn splits_full_snapshot() {
        let raw = format!("{BATTERY}{M_BAT}{AUDIO_BT}{M_AUD}{BT_ACTIVE}{M_BT}{WIFI_ON}");
        let (st, fresh) = split_snapshot(&raw);
        assert!(fresh.battery && fresh.route && fresh.wifi);
        assert_eq!(st.battery.level, Some(100));
        assert_eq!(st.route.kind, RouteKind::BtA2dp);
        assert_eq!(st.route.device_name.as_deref(), Some("REDMI Clip Neo"));
        assert_eq!(st.wifi.ssid.as_deref(), Some("Mi 10 Pro"));
    }

    #[test]
    fn partial_snapshot_marks_missing_fresh() {
        // 只取了电量
        let raw = format!("{BATTERY}{M_BAT}");
        let (st, fresh) = split_snapshot(&raw);
        assert!(fresh.battery);
        assert!(!fresh.route);
        assert!(!fresh.wifi);
        assert_eq!(st.route.kind, RouteKind::Unknown);
    }

    #[test]
    fn wifi_disabled_clears_fields() {
        let w = parse_wifi(WIFI_OFF);
        assert!(!w.connected);
        assert_eq!(w.ssid, None);
        assert_eq!(w.rssi, None);
    }
}

#[cfg(test)]
mod codec_tests {
    use super::*;

    const LINE: &str = "    mCodecConfig: {codecName:AAC,mCodecType:1,mCodecPriority:2001,mSampleRate:0x1(44100),mBitsPerSample:0x1(16),mChannelMode:0x2(STEREO),mPeerMaxQuality:-1}";

    #[test]
    fn parses_real_a2dp_config() {
        let a = parse_codec(LINE).expect("should parse");
        assert_eq!(a.codec, "AAC");
        assert_eq!(a.sample_rate, Some(44100));
        assert_eq!(a.bits, Some(16));
        assert_eq!(a.channels, Some(2));
    }

    #[test]
    fn ignores_unnegotiated_config() {
        let none = "    mCodecConfig: {codecName:LDAC,mCodecType:4,mSampleRate:0x0(NONE),mBitsPerSample:0x0(NONE),mChannelMode:0x0(NONE)}";
        let a = parse_codec(none).expect("name 仍在");
        assert_eq!(a.sample_rate, None);
        assert_eq!(a.bits, None);
        assert_eq!(a.channels, None);
    }

    #[test]
    fn missing_line_is_none() {
        assert!(parse_codec("    Active: XX:XX:XX:XX:F2:ED: Clip Neo").is_none());
    }
}
