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
    /// 拖到屏幕边缘时自动吸附（16 px 内）
    pub snap: bool,
    /// 吸附后鼠标离开就缩进屏幕边缘，只留一条可回拉的边
    pub autohide: bool,
    /// 开机自动启动（Windows 写 HKCU Run；Linux 写 ~/.config/autostart）
    pub autostart: bool,
    /// 界面语言：auto（跟随系统）/ zh / en
    pub lang: String,
    /// 主题色：cover = 跟封面主色；否则 #rrggbb
    pub accent: String,
    /// 显示来电接听/拒接按钮（默认关：不接电话时界面干净）
    pub call_enabled: bool,
    /// 来电自动接听
    pub auto_answer: bool,
    /// 自动接听前等待秒数（留反悔时间）
    pub answer_delay: u32,
    /// 通话期间开勿扰、挂断还原
    pub call_quiet: bool,
    /// 来电时把窗口挪到屏幕中央，挂断后回原位
    pub pop_center: bool,
    /// 上次的窗口位置（自动记录）
    pub x: Option<i32>,
    pub y: Option<i32>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            adb: String::new(),
            serial: String::new(),
            discover: true,
            poll_ms: 500,
            always_on_top: true,
            snap: true,
            autohide: true,
            autostart: false,
            lang: "auto".to_string(),
            accent: "cover".to_string(),
            call_enabled: false,
            auto_answer: false,
            answer_delay: 3,
            call_quiet: true,
            pop_center: false,
            x: None,
            y: None,
        }
    }
}

const TEMPLATE: &str = r#"; AndroidMusicDeck 配置
; 改完保存即可，重启程序生效。也可以直接在界面里点设置改。

[adb]
; adb 可执行文件路径。留空 = 自动探测：先找 exe 同目录的 adb\adb.exe，再找 PATH
path = __ADB__

; 无线调试地址，形如 192.168.31.20:41234。留空 = 自动选第一个在线设备
serial = __SERIAL__

; 没有在线设备时，是否用 mDNS 自动发现手机的无线调试端口
discover = __DISCOVER__

; 状态轮询间隔（毫秒），500 比较跟手，调大能省电
poll_ms = __POLL__

[window]
; 窗口是否总是置顶
always_on_top = __ONTOP__

; 拖到屏幕边缘 18px 内自动吸附
snap = __SNAP__

; 吸附到四边后，鼠标离开就缩进去，只露一条边（带把手）可拉回来
autohide = __AUTOHIDE__

; 界面语言：auto / zh / en（auto = 跟随系统）
lang = __LANG__

; 主题色：cover = 跟随封面主色；也可以写 #rrggbb（比如 #ff375f）
accent = __ACCENT__

[app]
; 开机自动启动
autostart = __AUTOSTART__

[call]
; 来电时在小窗口上弹出绿色接听 / 红色拒接
enabled = __CALLENABLED__

; 来电自动接听（先手动验证一次「接听」在你手机上有效再开）
auto_answer = __AUTOANSWER__

; 自动接听前等几秒，给自己留反悔时间
answer_delay = __ANSWERDELAY__

; 通话期间打开勿扰、挂断后还原（避免本机其他声音盖过通话）
quiet = __CALLQUIET__

; 来电时把窗口挪到屏幕中央（挂断后回原位）
pop_center = __POPCENTER__

; 上次的窗口位置（自动记录，也可以手改）
x = __X__
y = __Y__
"#;

/// 按当前配置渲染整份 ini（注释保留）。
pub fn render(cfg: &Config) -> String {
    TEMPLATE
        .replace("__ADB__", &cfg.adb)
        .replace("__SERIAL__", &cfg.serial)
        .replace("__DISCOVER__", if cfg.discover { "true" } else { "false" })
        .replace("__POLL__", &cfg.poll_ms.to_string())
        .replace("__ONTOP__", if cfg.always_on_top { "true" } else { "false" })
        .replace("__SNAP__", if cfg.snap { "true" } else { "false" })
        .replace("__AUTOHIDE__", if cfg.autohide { "true" } else { "false" })
        .replace("__AUTOSTART__", if cfg.autostart { "true" } else { "false" })
        .replace("__LANG__", &cfg.lang)
        .replace("__ACCENT__", &cfg.accent)
        .replace("__CALLENABLED__", if cfg.call_enabled { "true" } else { "false" })
        .replace("__AUTOANSWER__", if cfg.auto_answer { "true" } else { "false" })
        .replace("__ANSWERDELAY__", &cfg.answer_delay.to_string())
        .replace("__CALLQUIET__", if cfg.call_quiet { "true" } else { "false" })
        .replace("__POPCENTER__", if cfg.pop_center { "true" } else { "false" })
        .replace("__X__", &cfg.x.map(|v| v.to_string()).unwrap_or_default())
        .replace("__Y__", &cfg.y.map(|v| v.to_string()).unwrap_or_default())
}

/// 覆盖写入 ini，返回写入的路径。
pub fn save(cfg: &Config) -> std::io::Result<PathBuf> {
    let path = ini_path();
    std::fs::write(&path, render(cfg))?;
    Ok(path)
}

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
        let _ = std::fs::write(&path, render(&Config::default()));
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
            let _ = std::fs::write(&path, render(&Config::default()));
            Config::default()
        }
    }
}

/// 把连上的 serial 写回 ini（其余字段原样保留）。
pub fn save_serial(serial: &str) {
    let mut cfg = std::fs::read_to_string(ini_path())
        .ok()
        .and_then(|s| parse(&s).ok())
        .unwrap_or_default();
    cfg.serial = serial.to_string();
    let _ = save(&cfg);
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
            "window.x" => cfg.x = val.trim().parse::<i32>().ok(),
            "window.y" => cfg.y = val.trim().parse::<i32>().ok(),
            "window.snap" => cfg.snap = parse_bool(val, &full)?,
            "window.autohide" | "window.auto_hide" => cfg.autohide = parse_bool(val, &full)?,
            "app.autostart" | "app.auto_start" => cfg.autostart = parse_bool(val, &full)?,
            "call.enabled" | "call.call_enabled" => {
                cfg.call_enabled = parse_bool(val, &full)?
            }
            "call.auto_answer" => cfg.auto_answer = parse_bool(val, &full)?,
            "call.answer_delay" => {
                cfg.answer_delay = val
                    .parse::<u32>()
                    .map_err(|_| format!("{full} 需要整数，实际是 {val:?}"))?
                    .clamp(0, 60)
            }
            "call.quiet" | "call.call_quiet" => cfg.call_quiet = parse_bool(val, &full)?,
            "call.pop_center" | "call.popup_center" => {
                cfg.pop_center = parse_bool(val, &full)?
            }
            "window.accent" | "app.accent" => {
                // 只认 "#rrggbb"，其它（空、cover、手改坏的值）都当"跟随封面"
                cfg.accent = if v.starts_with('#') && v.len() == 7 {
                    v.to_string()
                } else {
                    "cover".to_string()
                };
                continue;
            }
            "window.lang" | "app.lang" => {
                let v = val.to_ascii_lowercase();
                cfg.lang = if v == "zh" || v == "en" { v } else { "auto".to_string() }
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

/// 只更新 ini 里的窗口位置（节流由调用方控制）。保留其余行与注释。
pub fn save_position(x: i32, y: i32) -> std::io::Result<()> {
    let path = ini_path();
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    if text.is_empty() {
        return Ok(());
    }

    let mut out: Vec<String> = Vec::new();
    let mut in_window = false;
    let mut wrote = false;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            if in_window && !wrote {
                out.push(format!("x = {x}"));
                out.push(format!("y = {y}"));
                wrote = true;
            }
            in_window = trimmed.eq_ignore_ascii_case("[window]");
        }
        if in_window {
            let key = trimmed.split('=').next().unwrap_or("").trim();
            if key == "x" || key == "y" {
                continue;
            }
        }
        out.push(line.to_string());
    }
    if in_window && !wrote {
        out.push(format!("x = {x}"));
        out.push(format!("y = {y}"));
    }
    std::fs::write(&path, out.join("\n") + "\n")
}
