//! 便携式配置：`config.ini` 放在 exe 同目录，跟着程序走，不写注册表、不写 AppData。
//!
//! 三条约束（来自验收标准 A18）：
//! 1. 文件不存在 → 自动生成带注释的模板
//! 2. 解析失败 → 原文件备份成 `config.ini.bak`，用默认值启动，不让程序起不来
//! 3. 字段缺失 → 该字段用默认值，不整体判失败

use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Config {
    /// adb 可执行文件路径；留空则自动探测（exe 同目录 adb\adb.exe → PATH）
    pub adb: String,
    /// 无线调试地址 ip:port；留空则自动挑第一个在线设备
    pub serial: String,
    /// 没有在线设备时，用 `adb mdns services` 自动发现无线调试端口
    pub discover: bool,
    /// 轮询间隔（毫秒）
    pub poll_ms: u64,
    /// 窗口是否置顶
    pub always_on_top: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            adb: String::new(),
            serial: String::new(),
            discover: true,
            poll_ms: 500,
            always_on_top: true,
        }
    }
}

const TEMPLATE: &str = r#"; AndroidMusicDeck 配置
; 改完保存即可，重启程序生效。

[adb]
; adb 可执行文件路径。留空 = 自动探测：先找 exe 同目录的 adb\adb.exe，再找 PATH
path =

; 无线调试地址，形如 192.168.31.20:41234。留空 = 自动选第一个在线设备
serial =

; 没有在线设备时，是否用 mDNS 自动发现手机的无线调试端口
discover = true

; 状态轮询间隔（毫秒），500 比较跟手，调大能省电
poll_ms = 500

[window]
always_on_top = true
"#;

pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn ini_path() -> PathBuf {
    exe_dir().join("config.ini")
}

/// 读配置；文件不存在就写一份模板，解析失败就备份回滚到默认值。
pub fn load_or_create() -> Config {
    let path = ini_path();
    let Ok(text) = std::fs::read_to_string(&path) else {
        let _ = std::fs::write(&path, TEMPLATE);
        eprintln!("[cfg] 未找到 config.ini，已生成模板：{}", path.display());
        return Config::default();
    };
    match parse(&text) {
        Ok(cfg) => cfg,
        Err(e) => {
            let bak = path.with_extension("ini.bak");
            eprintln!(
                "[cfg] 解析失败（{e}），原文件备份为 {} 并用默认值启动",
                bak.display()
            );
            let _ = std::fs::rename(&path, &bak);
            let _ = std::fs::write(&path, TEMPLATE);
            Config::default()
        }
    }
}

/// 把 serial 写回 ini（保留其它行原样，只改 `serial =` 那一行）。
pub fn save_serial(serial: &str) {
    let path = ini_path();
    let Ok(text) = std::fs::read_to_string(&path) else {
        return;
    };
    let mut out = String::with_capacity(text.len() + serial.len());
    let mut replaced = false;
    for line in text.lines() {
        let t = line.trim_start();
        if t.starts_with("serial") && t.contains('=') {
            out.push_str(&format!("serial = {serial}\n"));
            replaced = true;
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    if !replaced {
        out.push_str(&format!("serial = {serial}\n"));
    }
    let _ = std::fs::write(path, out);
}

/// 极简 INI 解析：只认 `[section]`、`key = value`、`;`/`#` 注释。
fn parse(text: &str) -> Result<Config, String> {
    let mut cfg = Config::default();
    let mut section = String::new();

    for (i, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            section = line
                .trim_start_matches('[')
                .trim_end_matches(']')
                .trim()
                .to_ascii_lowercase();
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            return Err(format!("第 {} 行缺少 '=': {line}", i + 1));
        };
        let key = k.trim().to_ascii_lowercase();
        let val = v.trim();
        let full = format!("{section}.{key}");
        match full.as_str() {
            "adb.path" | "adb.adb" => cfg.adb = val.to_string(),
            "adb.serial" => cfg.serial = val.to_string(),
            "adb.discover" => cfg.discover = parse_bool(val, &full)?,
            "adb.poll_ms" | "adb.poll" => {
                cfg.poll_ms = val
                    .parse::<u64>()
                    .map_err(|_| format!("{full} 需要整数，实际是 {val:?}"))?
                    .clamp(120, 10_000)
            }
            "window.always_on_top" | "window.ontop" => {
                cfg.always_on_top = parse_bool(val, &full)?
            }
            // 未知字段静默忽略：老配置遇到新版本时不该报错
            _ => {}
        }
    }
    Ok(cfg)
}

fn parse_bool(v: &str, key: &str) -> Result<bool, String> {
    match v.to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Ok(true),
        "0" | "false" | "no" | "off" => Ok(false),
        _ => Err(format!("{key} 需要 true/false，实际是 {v:?}")),
    }
}
