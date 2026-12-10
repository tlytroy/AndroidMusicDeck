//! 封面与时长补全。
//!
//! MediaSession 的 dumpsys 里**没有**封面，也没有时长，这两样只能在线补：
//! 先用「标题 + 歌手」在网易云搜索拿到歌曲 id，再取 `song/detail` 里的
//! `al.picUrl`（封面）和 `dt`（时长，毫秒）。
//!
//! 这里刻意不做"猜"：搜不到就返回 None，UI 退化成音符占位图，
//! 切歌、暂停这些核心能力完全不依赖网络。

use std::collections::HashMap;
use std::io::Read;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use base64::Engine;
use serde::{Deserialize, Serialize};

const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
                  (KHTML, like Gecko) Chrome/122.0.0.0 Safari/537.36";
const REFERER: &str = "https://music.163.com/";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Artwork {
    /// JPEG/PNG 的 base64，前端直接塞 `<img src="data:image/jpeg;base64,...">`
    pub cover: Option<String>,
    /// 时长（毫秒），0 表示未知
    pub duration_ms: u64,
}

#[derive(Default)]
struct Cache {
    map: HashMap<String, (Artwork, Instant)>,
}

static CACHE: Mutex<Option<Cache>> = Mutex::new(None);

const TTL: Duration = Duration::from_secs(30 * 60);

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(4))
        .user_agent(UA)
        .build()
}

fn get(agent: &ureq::Agent, url: &str) -> Option<Vec<u8>> {
    let resp = match agent
        .get(url)
        .set("Referer", REFERER)
        .set("Cookie", "appver=2.0.2")
        .call()
    {
        Ok(r) => r,
        Err(e) => {
            eprintln!("[art] http error {e} :: {url}");
            return None;
        }
    };
    let mut buf = Vec::new();
    resp.into_reader()
        .take(4 * 1024 * 1024)
        .read_to_end(&mut buf)
        .ok()?;
    Some(buf)
}

fn song_id(agent: &ureq::Agent, title: &str, artist: &str) -> Option<(i64, u64)> {
    let q = format!("{} {}", title, artist);
    let url = format!(
        "https://music.163.com/api/search/get?s={}&type=1&limit=5&offset=0",
        urlencode(&q)
    );
    let body = get(agent, &url)?;
    let v: serde_json::Value = serde_json::from_slice(&body).ok()?;
    let songs = v.get("result")?.get("songs")?.as_array()?;
    // 优先挑标题完全一致的，避免翻唱顶掉原唱
    let mut best = None;
    for s in songs {
        let name = s.get("name").and_then(|x| x.as_str()).unwrap_or_default();
        let id = s.get("id").and_then(|x| x.as_i64())?;
        let dur = s.get("duration").and_then(|x| x.as_u64()).unwrap_or(0);
        if normalize(name) == normalize(title) {
            best = Some((id, dur));
            break;
        }
        best.get_or_insert((id, dur));
    }
    best
}

fn detail(agent: &ureq::Agent, id: i64) -> Option<(String, u64)> {
    let url = format!("https://music.163.com/api/song/detail?ids=[{}]", id);
    let body = get(agent, &url)?;
    let v: serde_json::Value = serde_json::from_slice(&body).ok()?;
    let song = v.get("songs")?.get(0)?;
    let dur = song.get("dt").and_then(|x| x.as_u64()).unwrap_or(0);
    let cover = song
        .get("al")
        .and_then(|a| a.get("picUrl"))
        .and_then(|p| p.as_str())
        .unwrap_or_default()
        .to_string();
    Some((cover, dur))
}

fn normalize(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_whitespace() && !"「」『』()（）[]【】-·".contains(*c))
        .flat_map(|c| c.to_lowercase())
        .collect()
}

fn urlencode(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 3);
    for b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char)
            }
            b' ' => out.push_str("%20"),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

/// 查询封面与时长。结果按 `标题|歌手` 缓存 30 分钟，避免每次轮询都打网络。
pub fn lookup(title: &str, artist: &str) -> Option<Artwork> {
    if title.trim().is_empty() {
        return None;
    }
    let key = format!("{}|{}", normalize(title), normalize(artist));

    if let Ok(mut guard) = CACHE.lock() {
        let cache = guard.get_or_insert_with(Cache::default);
        if let Some((art, at)) = cache.map.get(&key) {
            if at.elapsed() < TTL {
                return Some(art.clone());
            }
        }
    }

    let agent = agent();
    let (id, dur_hint) = song_id(&agent, title, artist)?;
    let (cover_url, dur) = detail(&agent, id).unwrap_or((String::new(), dur_hint));

    let cover = if cover_url.is_empty() {
        None
    } else {
        let sized = format!("{}?param=200y200", cover_url);
        get(&agent, &sized).and_then(|bytes| {
            if bytes.is_empty() {
                None
            } else {
                Some(base64::engine::general_purpose::STANDARD.encode(bytes))
            }
        })
    };

    let art = Artwork {
        cover,
        duration_ms: if dur > 0 { dur } else { dur_hint },
    };

    if let Ok(mut guard) = CACHE.lock() {
        let cache = guard.get_or_insert_with(Cache::default);
        cache.map.insert(key, (art.clone(), Instant::now()));
    }
    Some(art)
}
