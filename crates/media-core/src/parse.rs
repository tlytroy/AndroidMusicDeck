//! `dumpsys media_session` 与 `cmd media_session volume` 输出解析。
//!
//! HyperOS 的输出是 GBK，不是 UTF-8；而「茫」(C3 A3) 这种两字节序列在两种编码下
//! 都合法，所以不能靠 `from_utf8().is_err()` 判定，必须按解出的汉字数量投票。

use serde::{Deserialize, Serialize};

/// 已知的媒体播放器包名，用来在多个会话里挑出真正在放歌的那个。
const KNOWN_PLAYERS: &[(&str, &str)] = &[
    ("com.netease.cloudmusic", "网易云音乐"),
    ("com.tencent.qqmusic", "QQ音乐"),
    ("com.kugou.android", "酷狗音乐"),
    ("cn.kuwo.player", "酷我音乐"),
    ("com.ximalaya.ting.android", "喜马拉雅"),
    ("tv.danmaku.bili", "哔哩哔哩"),
    ("com.google.android.youtube", "YouTube"),
    ("com.spotify.music", "Spotify"),
];

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NowPlaying {
    pub connected: bool,
    pub package: String,
    pub app: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub playing: bool,
    pub state: String,
    /// PlaybackState 上报的播放位置（毫秒）
    pub position_ms: i64,
    /// 上报位置时的 elapsedRealtime（毫秒，与 /proc/uptime 同源）
    pub updated_ms: u64,
    pub speed: f64,
    /// 网易云「喜欢」状态：自定义动作 like 的图标是实心红心(2131239498)还是空心(2131239496)。
    /// 其他播放器暂时没有可靠信号，保持 None。
    pub liked: Option<bool>,
}

impl NowPlaying {
    /// 曲目身份，用于判断"换歌了"以决定是否重取封面。
    pub fn key(&self) -> String {
        format!("{}\u{1}{}\u{1}{}", self.package, self.title, self.artist)
    }

    pub fn has_track(&self) -> bool {
        !self.title.is_empty() && self.title != "未知" && self.title != "null"
    }

    /// 换算到"此刻播到哪"。
    pub fn live_position_ms(&self, uptime_ms: u64) -> i64 {
        if self.position_ms <= 0 || self.updated_ms == 0 || uptime_ms == 0 {
            return self.position_ms.max(0);
        }
        let elapsed = (uptime_ms as i64 - self.updated_ms as i64).max(0);
        (self.position_ms as f64 + elapsed as f64 * self.speed.max(0.0)) as i64
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Snapshot {
    pub now: NowPlaying,
    pub volume: i32,
    pub volume_max: i32,
    pub uptime_ms: u64,
    pub call: CallInfo,
}

/// 通话状态。ADB 只能拿到状态和号码，拿不到联系人姓名。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CallInfo {
    /// 0 空闲 / 1 来电响铃 / 2 通话中
    pub state: i32,
    /// 来电号码（`mCallIncomingNumber`），可能为空
    pub number: String,
    /// 自动接听倒计时（秒）；-1 表示不显示
    pub countdown: i32,
}

impl Default for CallInfo { fn default() -> Self { Self { state: 0, number: String::new(), countdown: -1 } } }

impl CallInfo {
    pub fn ringing(&self) -> bool { self.state == 1 }
    pub fn busy(&self) -> bool { self.state == 2 }
}

#[allow(dead_code)]
fn cjk_len(s: &str) -> usize {
    s.chars().filter(|c| !c.is_ascii()).count()
}

/// GBK / UTF-8 自动识别。
///
/// UTF-8 是自校验编码：一段真正的中文 GBK 文本几乎不可能整体通过 UTF-8 校验，
/// 反过来 UTF-8 文本却总能被 GBK 解成一串"看起来也像汉字"的乱码（姹嫃娉 之类），
/// 所以按汉字数量投票会判错。正确顺序是先信 UTF-8，校验失败才退 GBK。
pub fn smart_decode(raw: &[u8]) -> String {
    if raw.is_empty() {
        return String::new();
    }
    match std::str::from_utf8(raw) {
        Ok(u) => u.to_string(),
        Err(_) => {
            let (s, _, _) = encoding_rs::GBK.decode(raw);
            s.into_owned()
        }
    }
}

/// mediaSession 里没有独立的字段可读，但 `Media button session is <pkg>/<id>` 这一行
/// 指明了谁在响应耳机/蓝牙按键 —— 通常就是真正在播歌的那个。
fn button_package(text: &str) -> Option<String> {
    for line in text.lines() {
        if let Some(rest) = line.trim().strip_prefix("Media button session is ") {
            let pkg = rest.split('/').next().unwrap_or("").trim().to_string();
            if !pkg.is_empty() {
                return Some(pkg);
            }
        }
    }
    None
}

fn app_label(pkg: &str) -> String {
    for (p, label) in KNOWN_PLAYERS {
        if *p == pkg {
            return (*label).to_string();
        }
    }
    // com.foo.bar -> Bar
    pkg.rsplit('.').next().unwrap_or(pkg).to_string()
}

fn is_player(pkg: &str) -> bool {
    KNOWN_PLAYERS.iter().any(|(p, _)| *p == pkg)
}

/// `metadata: size=11, description=茫, 李润祺, null`
fn parse_description(block: &[&str]) -> (String, String, String) {
    for line in block {
        let Some(pos) = line.find("metadata:") else { continue };
        let Some(dpos) = line[pos..].find("description=") else { continue };
        let desc = &line[pos + dpos + "description=".len()..];
        let desc = desc.trim_end();
        let mut parts: Vec<&str> = desc.rsplitn(3, ", ").collect();
        parts.reverse(); // [标题部分, 歌手, 专辑]
        let clean = |s: &str| {
            let s = s.trim();
            if s == "null" {
                String::new()
            } else {
                s.to_string()
            }
        };
        let title = parts.first().map(|s| clean(s)).unwrap_or_default();
        let artist = parts.get(1).map(|s| clean(s)).unwrap_or_default();
        let album = parts.get(2).map(|s| clean(s)).unwrap_or_default();
        return (title, artist, album);
    }
    (String::new(), String::new(), String::new())
}

fn parse_block(block: &[&str]) -> Option<NowPlaying> {
    let mut np = NowPlaying::default();
    let mut found = false;
    for line in block {
        if np.package.is_empty() {
            if let Some(p) = line.find("package=") {
                np.package = line[p + 8..].trim().to_string();
                found = true;
            }
        }
        if let Some(s) = line.find("state=PlaybackState {state=") {
            let rest = &line[s + "state=PlaybackState {state=".len()..];
            let name: String = rest
                .chars()
                .take_while(|c| c.is_ascii_uppercase() || *c == '_')
                .collect();
            np.state = name;
            np.playing = matches!(
                np.state.as_str(),
                "PLAYING" | "BUFFERING" | "FAST_FORWARDING"
            );
            if let Some(p) = line.find("position=") {
                let num: String = line[p + 9..]
                    .chars()
                    .take_while(|c| c.is_ascii_digit() || *c == '-')
                    .collect();
                np.position_ms = num.parse().unwrap_or(0);
            }
            if let Some(p) = line.find("speed=") {
                let num: String = line[p + 6..]
                    .chars()
                    .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
                    .collect();
                np.speed = num.parse().unwrap_or(1.0);
            }
            if let Some(p) = line.find("updated=") {
                let num: String = line[p + 8..].chars().take_while(|c| c.is_ascii_digit()).collect();
                np.updated_ms = num.parse().unwrap_or(0);
            }
            if np.package == "com.netease.cloudmusic" {
                if let Some(p) = line.find("mName='like") {
                    let tail = &line[p..];
                    if let Some(i) = tail.find("mIcon=") {
                        let icon: String = tail[i + 6..]
                            .chars()
                            .take_while(|c| c.is_ascii_digit())
                            .collect();
                        np.liked = match icon.as_str() {
                            "2131239498" => Some(true),
                            "2131239496" => Some(false),
                            _ => None,
                        };
                    }
                }
            }
        }
        if line.contains("metadata:") {
            let (t, a, al) = parse_description(block);
            np.title = t;
            np.artist = a;
            np.album = al;
        }
    }
    if np.speed <= 0.0 {
        np.speed = 1.0;
    }
    if found {
        Some(np)
    } else {
        None
    }
}

/// 会话块头长这样（类型不止 MediaSession）：
/// `MediaSession com.x/MediaSession/90 (userId=0)`、`Audio com.x/Audio/88 (userId=0)`、
/// `MediaSessionManager com.x/MediaSessionManager/89 (userId=0)`
fn is_session_header(line: &str) -> bool {
    const TYPES: [&str; 6] = [
        "MediaSession ",
        "MediaSessionManager ",
        "MediaSessionService ",
        "Audio ",
        "MediaController ",
        "MediaController2 ",
    ];
    line.contains("(userId=") && TYPES.iter().any(|t| line.starts_with(t))
}

/// 解析 `dumpsys media_session`。返回 (当前曲目, 会话总数)。
pub fn parse_media(text: &str) -> (NowPlaying, usize) {
    let text = text.replace('\r', "");
    let lines: Vec<&str> = text.lines().collect();

    // 切块：每个缩进的 `MediaSession <pkg>/<id>` 开一块，块内是比它更深缩进的行
    let mut blocks: Vec<Vec<&str>> = Vec::new();
    let mut cur: Vec<&str> = Vec::new();
    for line in lines.iter() {
        let trimmed = line.trim_start();
        let indented = trimmed.len() < line.len();
        if indented && is_session_header(trimmed) {
            if !cur.is_empty() {
                blocks.push(std::mem::take(&mut cur));
            }
            cur.push(trimmed);
            continue;
        }
        if cur.is_empty() {
            continue;
        }
        if !indented {
            // 回到顶层说明当前块结束
            blocks.push(std::mem::take(&mut cur));
            continue;
        }
        cur.push(trimmed);
    }
    if !cur.is_empty() {
        blocks.push(cur);
    }

    let hint = button_package(&text);
    let mut parsed: Vec<NowPlaying> = blocks.iter().filter_map(|b| parse_block(b)).collect();
    let total = parsed.len();

    // 先按"媒体按键会话"选，但它得真的有曲目（有的 App 只占着按钮却没 metadata）
    if let Some(ref pkg) = hint {
        if let Some(pos) = parsed
            .iter()
            .position(|n| &n.package == pkg && n.has_track())
        {
            let mut np = parsed.remove(pos);
            np.app = app_label(&np.package);
            return (np, total);
        }
    }
    // 退一步：正在播且有曲目 > 有曲目 > 已知播放器
    if let Some(pos) = parsed.iter().position(|n| n.has_track() && n.playing) {
        let mut np = parsed.remove(pos);
        np.app = app_label(&np.package);
        return (np, total);
    }
    if let Some(pos) = parsed.iter().position(|n| n.has_track()) {
        let mut np = parsed.remove(pos);
        np.app = app_label(&np.package);
        return (np, total);
    }
    if let Some(pos) = parsed.iter().position(|n| is_player(&n.package)) {
        let mut np = parsed.remove(pos);
        np.app = app_label(&np.package);
        return (np, total);
    }
    let mut np = parsed.into_iter().next().unwrap_or_default();
    if !np.package.is_empty() {
        np.app = app_label(&np.package);
    }
    (np, total)
}

/// `[V] volume is 38 in range [0..150]`
pub fn parse_volume(text: &str) -> (i32, i32) {
    let Some(pos) = text.find("volume is ") else {
        return (0, 0);
    };
    let rest = &text[pos + "volume is ".len()..];
    let cur: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    let max = match rest.find("range [") {
        Some(p) => {
            let inner = &rest[p..];
            match inner.find("..") {
                Some(d) => {
                    let after = &inner[d + 2..];
                    let n: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
                    n.parse().unwrap_or(0)
                }
                None => 0,
            }
        }
        None => 0,
    };
    (cur.parse().unwrap_or(0), max)
}

/// 解析合并快照：`dumpsys media_session; echo @@VOL@@; ... ; echo @@UP@@; cat /proc/uptime`
pub fn parse_snapshot(text: &str) -> Snapshot {
    let (media, rest) = match text.find("@@VOL@@") {
        Some(p) => (&text[..p], &text[p + "@@VOL@@".len()..]),
        None => (text, ""),
    };
    let (vol_part_up, call_part) = match rest.find("@@CALL@@") {
        Some(p) => (&rest[..p], &rest[p + "@@CALL@@".len()..]),
        None => (rest, ""),
    };
    let (vol_part, up_part) = match vol_part_up.find("@@UP@@") {
        Some(p) => (&vol_part_up[..p], &vol_part_up[p + "@@UP@@".len()..]),
        None => (vol_part_up, ""),
    };
    let (now, _) = parse_media(media);
    let (mut v, mut vmax) = parse_volume(vol_part);
    if vmax <= 0 {
        let (v2, m2) = parse_volume(media);
        v = v2;
        vmax = m2;
    }
    let uptime_ms = up_part
        .split_whitespace()
        .next()
        .and_then(|s| s.parse::<f64>().ok())
        .map(|s| (s * 1000.0) as u64)
        .unwrap_or(0);
    Snapshot {
        now,
        volume: v,
        volume_max: vmax,
        uptime_ms,
        call: parse_call(call_part),
    }
}

/// `dumpsys telephony.registry` 的两行：mCallState / mCallIncomingNumber
pub fn parse_call(text: &str) -> CallInfo {
    let mut info = CallInfo::default();
    for line in text.lines() {
        let l = line.trim();
        if let Some(v) = l.strip_prefix("mCallState=") {
            if let Ok(n) = v.trim().parse::<i32>() {
                if n > info.state {
                    info.state = n;
                }
            }
        } else if let Some(v) = l.strip_prefix("mCallIncomingNumber=") {
            let v = v.trim();
            if !v.is_empty() {
                info.number = v.to_string();
            }
        }
    }
    info
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "Media button session is com.netease.cloudmusic/MediaSession/25 (userId=0)\n    MediaSession com.netease.cloudmusic/MediaSession/25 (userId=0)\n      package=com.netease.cloudmusic\n      active=true\n      state=PlaybackState {state=PLAYING(3), position=173477, buffered position=0, speed=1.0, updated=22970953, actions=822, active item id=-1, error=null}\n      metadata: size=11, description=茫, 李润祺, null\n@@VOL@@\n[V] volume is 38 in range [0..150]\n@@UP@@\n22970.53 12345.67\n";

    #[test]
    fn parses_real_hyperos_dump() {
        let s = parse_snapshot(SAMPLE);
        assert_eq!(s.now.package, "com.netease.cloudmusic");
        assert_eq!(s.now.app, "网易云音乐");
        assert_eq!(s.now.title, "茫");
        assert_eq!(s.now.artist, "李润祺");
        assert!(s.now.album.is_empty());
        assert!(s.now.playing);
        assert_eq!(s.now.state, "PLAYING");
        assert_eq!(s.now.position_ms, 173477);
        assert_eq!(s.volume, 38);
        assert_eq!(s.volume_max, 150);
        assert!(s.uptime_ms >= 22970000);
        // 上报位置到"现在"的换算
        assert!(s.now.live_position_ms(s.uptime_ms) >= 173477);
    }

    #[test]
    fn decodes_gbk_text() {
        // 「茫, 李润祺」的 GBK 字节
        let gbk: &[u8] = &[0xC3, 0xA3, 0x2C, 0x20, 0xC0, 0xEE, 0xC8, 0xF3, 0xEC, 0xF7];
        let s = smart_decode(gbk);
        assert!(s.contains('茫'), "got {s:?}");
        assert!(s.contains('李'), "got {s:?}");
    }

    #[test]
    fn splits_title_with_commas() {
        let d = "A, B, C, 歌手, 专辑";
        let mut parts: Vec<&str> = d.rsplitn(3, ", ").collect();
        parts.reverse();
        assert_eq!(parts[0], "A, B, C");
        assert_eq!(parts[1], "歌手");
        assert_eq!(parts[2], "专辑");
    }
}
