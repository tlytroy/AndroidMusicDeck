//! ADB 进程封装：连接维护、快照、传控、音量。
//!
//! 只认一条铁律——**每条命令都要带 `-s <serial>`**，否则 adb server 会在多设备
//! （USB + 无线）时返回 "more than one device"。

use std::path::PathBuf;
use std::process::{Command, Stdio};

use crate::parse::{parse_snapshot, smart_decode, Snapshot};

/// 所有 adb 子进程都必须走这里：后台程序（devtools/autostart）里不加这个标记，
/// Windows 会给每个子进程闪一下黑色控制台窗口。
fn quiet_command(exe: &std::path::Path) -> Command {
    let mut cmd = Command::new(exe);
    cmd.stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

#[derive(Debug, Clone)]
pub struct Adb {
    /// adb 可执行文件；Windows 上是 D:\platform-tools\adb.exe
    pub exe: PathBuf,
    /// 无线调试地址，形如 192.168.1.5:5555
    pub serial: String,
}

impl Adb {
    pub fn new(exe: impl Into<PathBuf>, serial: impl Into<String>) -> Self {
        Self {
            exe: exe.into(),
            serial: serial.into(),
        }
    }

    fn base(&self) -> Command {
        let mut cmd = quiet_command(&self.exe);
        cmd.arg("-s").arg(&self.serial);
        cmd
    }

    /// 跑一条 shell 命令，返回解码后的输出。
    pub fn shell(&self, script: &str) -> std::io::Result<String> {
        let out = self.base().arg("shell").arg(script).output()?;
        Ok(smart_decode(&out.stdout))
    }

    /// 设备是否在线（`adb -s X get-state`）
    pub fn alive(&self) -> bool {
        match self.base().arg("get-state").output() {
            Ok(o) => String::from_utf8_lossy(&o.stdout).trim() == "device",
            Err(_) => false,
        }
    }

    /// 一次取回手机状态：电量 / 音频路由 / Wi-Fi。
    ///
    /// `dumpsys audio`（180 KB）和 `dumpsys bluetooth_manager`（235 KB）都必须切片，
    /// 只取需要的那几行，否则每轮 poll 就是几百 KB 文本 —— 见 `docs/ARCHITECTURE.md` 2.1。
    pub fn device_snapshot(
        &self,
        model: bool,
        battery: bool,
        route: bool,
        wifi: bool,
    ) -> std::io::Result<String> {
        let mut parts: Vec<String> = Vec::new();
        if model {
            parts.push(
                "getprop ro.product.marketname; getprop ro.product.model; echo @@MDL@@".into(),
            );
        }
        if battery {
            parts.push("dumpsys battery".into());
        }
        if route {
            parts.push("echo @@BAT@@".into());
            // STREAM_MUSIC 段：从 "^- STREAM_MUSIC:" 到下一个 "^- STREAM_"
            parts.push(
                "dumpsys audio | awk '/^- STREAM_MUSIC:/{f=1;next} f&&/^- STREAM_/{exit} f'".into(),
            );
            parts.push("echo @@AUD@@".into());
            parts.push("dumpsys bluetooth_manager | awk '/^    Active: /{if(!a){a=1;print}} /A2dpStateMachine for /{act=index($0,\"(Active)\")>0} act && /mCodecConfig:/ && !c {print; c=1}'".into());
            parts.push("echo @@BT@@".into());
        }
        if wifi {
            parts.push("cmd wifi status".into());
        }
        let script = parts.join("; ");
        self.shell(&script)
    }

    /// 掉线就重连一次。
    pub fn ensure(&self) -> bool {
        if self.serial.trim().is_empty() {
            return false;
        }
        if self.alive() {
            return true;
        }
        let _ = quiet_command(&self.exe)
            .arg("connect")
            .arg(&self.serial)
            .output();
        std::thread::sleep(std::time::Duration::from_millis(400));
        self.alive()
    }

    /// 一次往返取全部状态：媒体会话 + 音量 + 开机时长。
    pub fn snapshot(&self) -> std::io::Result<Snapshot> {
        let text = self.shell(
            "dumpsys media_session; echo @@VOL@@; \
             cmd media_session volume --stream 3 --get; \
             echo @@UP@@; cat /proc/uptime; \
             echo @@CALL@@; dumpsys telephony.registry 2>/dev/null \
             | grep -m1 mCallState; dumpsys telephony.registry 2>/dev/null \
             | grep -m1 mCallIncomingNumber",
        )?;
        let mut snap = parse_snapshot(&text);
        snap.now.connected = true;
        Ok(snap)
    }
    /// 通话动作：接听走 KEYCODE_HEADSETHOOK(79)，挂断走 KEYCODE_ENDCALL(6)。
    ///
    /// 没有 `cmd telecom` 能用——HyperOS 上根本没有 accept/end 子命令，
    /// 只有 set-phone-account-* 这些配账号的命令。
    pub fn call_key(&self, key: i32) -> std::io::Result<()> {
        self.shell(&format!("input keyevent {key}")).map(|_| ())
    }

    /// 开关勿扰。`cmd notification set_dnd` 在 HyperOS 上实测有效（zen_mode 0/2），
    /// `settings put global zen_mode` 反而是假成功。
    pub fn set_dnd(&self, on: bool) -> std::io::Result<()> {
        self.shell(&format!(
            "cmd notification set_dnd {}",
            if on { "on" } else { "off" }
        ))
        .map(|_| ())
    }

    /// 传控：play-pause / next / previous / play / pause / stop
    pub fn dispatch(&self, action: &str) -> std::io::Result<()> {
        debug_assert!(matches!(
            action,
            "play-pause" | "next" | "previous" | "play" | "pause" | "stop"
        ));
        self.base()
            .arg("shell")
            .arg(format!("cmd media_session dispatch {action}"))
            .output()?;
        Ok(())
    }

    /// 读当前媒体音量（index, max）。
    pub fn volume(&self) -> std::io::Result<(i32, i32)> {
        let out = self.shell("cmd media_session volume --stream 3 --get")?;
        let (cur, max) = crate::parse::parse_volume(&out);
        Ok(if max > 0 { (cur, max) } else { (0, 150) })
    }

    /// 调音量。
    ///
    /// 注意：`cmd media_session volume --stream 3 --set N` 在这台机器上
    /// **打印成功但不生效**（AudioService 拒绝 shell 直接设值），所以改走
    /// `input keyevent 24/25`，一次按键 = 一个音量档；档位大小因机型不同
    /// （这台是 10/档，范围 0..150），第一次按键后用实测差值反推。
    pub fn set_volume(&self, value: i32) -> std::io::Result<()> {
        let target = value.clamp(0, 150);
        let mut step = 10i32;
        for _ in 0..3 {
            let (cur, _max) = self.volume()?;
            let delta = target - cur;
            if delta.abs() <= step / 2 {
                return Ok(());
            }
            let n = ((delta as f64) / (step as f64)).round() as i32;
            if n == 0 {
                return Ok(());
            }
            let n = n.abs().min(20);
            let key = if delta > 0 { 24 } else { 25 };
            let codes = std::iter::repeat(key.to_string())
                .take(n as usize)
                .collect::<Vec<_>>()
                .join(" ");
            self.shell(&format!("input keyevent {codes}"))?;
            let (now, _max) = self.volume()?;
            let moved = (now - cur).abs();
            if moved > 0 {
                step = (moved / n).max(1);
            }
        }
        Ok(())
    }

    /// `adb mdns services` 里发现的无线调试地址（形如 ip:port）。
    ///
    /// 无线调试的端口每次重启手机都会变，靠 mDNS 服务发现比让用户手填端口靠谱：
    /// 输出里带 `_adb-tls-connect._tcp` 的行，最后一个字段就是可 connect 的地址。
    pub fn mdns_services(&self) -> Vec<String> {
        let Ok(o) = quiet_command(&self.exe).arg("mdns").arg("services").output() else {
            return Vec::new();
        };
        String::from_utf8_lossy(&o.stdout)
            .lines()
            .filter(|l| l.contains("_adb-tls-connect._tcp"))
            .filter_map(|l| l.split_whitespace().last())
            .filter(|s| s.contains(':') && !s.starts_with('_'))
            .map(|s| s.to_string())
            .collect()
    }

    /// 断线自救：先试配置里的地址，再看在线设备，最后用 mDNS 扫一遍。
    /// 成功时会把 `serial` 更新成真正连上的那个地址。
    pub fn recover(&mut self) -> bool {
        if !self.serial.is_empty() && self.ensure() {
            return true;
        }
        if let Some(first) = self.devices().into_iter().next() {
            self.serial = first;
            return self.ensure();
        }
        for addr in self.mdns_services() {
            let _ = quiet_command(&self.exe).arg("connect").arg(&addr).output();
            std::thread::sleep(std::time::Duration::from_millis(350));
            self.serial = addr.clone();
            if self.alive() {
                eprintln!("[adb] mDNS 找回设备：{addr}");
                return true;
            }
        }
        false
    }

    /// `adb devices -l` 解析成 (serial, model, 是否 USB)。model 取不到时为空串。
    pub fn devices_detail(&self) -> Vec<(String, String, bool)> {
        let Ok(o) = quiet_command(&self.exe).arg("devices").arg("-l").output() else {
            return Vec::new();
        };
        String::from_utf8_lossy(&o.stdout)
            .lines()
            .skip(1)
            .filter_map(|l| {
                let mut it = l.split_whitespace();
                let serial = it.next()?.to_string();
                let state = it.next()?;
                if state != "device" {
                    return None;
                }
                // `model:Xiaomi_15 device:Xiaomi_15 transport_id:3`
                let mut model = String::new();
                for tok in it {
                    if let Some(m) = tok.strip_prefix("model:") {
                        model = m.replace('_', " ");
                    }
                }
                let usb = !serial.contains(':');
                Some((serial, model, usb))
            })
            .collect()
    }

    /// `adb devices -l` 里所有在线 serial。
    pub fn devices(&self) -> Vec<String> {
        let Ok(o) = quiet_command(&self.exe).arg("devices").output() else {
            return Vec::new();
        };
        String::from_utf8_lossy(&o.stdout)
            .lines()
            .skip(1)
            .filter_map(|l| {
                let mut it = l.split_whitespace();
                let serial = it.next()?;
                let state = it.next()?;
                (state == "device").then(|| serial.to_string())
            })
            .collect()
    }
}

// ---------- 可选桥接程序：用 app_process 读 MediaMetadata ----------
//
// `dumpsys media_session` 只给 description，拿不到总时长和封面。
// 桥接程序（bridge/classes.dex，8.5 KB）在 shell UID 下跑一次，直接读
// ISessionManager → ISessionController → MediaMetadata，把 DURATION 和
// ALBUM_ART 取出来。手机侧不装任何 APK，dex 用完可以删。

/// 推到手机的 dex 路径
pub const BRIDGE_DEX: &str = "/data/local/tmp/deckbridge.dex";
/// 桥接程序导出的封面（PNG）
pub const BRIDGE_ART: &str = "/data/local/tmp/deckart.png";

impl Adb {
    /// 跑一条 take-raw-bytes 的命令（`exec-out` / `push` 之类）
    pub(crate) fn raw(&self, args: &[&str]) -> Option<Vec<u8>> {
        let out = self.base().args(args).output().ok()?;
        if !out.status.success() {
            return None;
        }
        Some(out.stdout)
    }

    /// 把 dex 推到手机。返回是否成功（失败就整个桥接功能降级）。
    pub fn bridge_push(&self, dex: &std::path::Path) -> bool {
        if !dex.exists() {
            return false;
        }
        let local = dex.to_string_lossy().to_string();
        self.raw(&["push", &local, BRIDGE_DEX]).is_some()
    }

    /// 跑一次桥接，返回 (JSON 行, 封面 PNG 字节)。
    pub fn bridge_query(&self, with_art: bool) -> Option<(String, Option<Vec<u8>>)> {
        let mut cmd = format!(
            "CLASSPATH={} app_process /system/bin com.deck.Bridge --json",
            BRIDGE_DEX
        );
        if with_art {
            cmd.push_str(&format!(" --art {BRIDGE_ART}"));
        }
        let text = self.shell(&cmd).ok()?;
        let json = text
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with('{'))?
            .trim()
            .to_string();
        if json.contains("\"error\"") {
            return None;
        }
        let art = if with_art {
            self.raw(&["exec-out", "cat", BRIDGE_ART])
                .filter(|b| b.len() > 1024)
        } else {
            None
        };
        Some((json, art))
    }

    /// 触发当前播放器的「喜欢」自定义动作（网易云：action=com.netease.cloudmusic.STAR）。
    /// 成功返回 `{"ok":true,...}`，无可用动作或发送失败返回 Err。
    pub fn bridge_like(&self) -> Result<String, String> {
        let cmd = format!(
            "CLASSPATH={} app_process /system/bin com.deck.Bridge --like",
            BRIDGE_DEX
        );
        let text = self.shell(&cmd).map_err(|e| e.to_string())?;
        let json = text
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with('{'))
            .map(|l| l.trim().to_string())
            .ok_or_else(|| "桥接程序没有返回结果".to_string())?;
        if json.contains("\"error\"") {
            return Err(json);
        }
        Ok(json)
    }

    /// 让当前活跃播放器跳到指定位置（毫秒）。
    /// 走 ISessionController.seekTo，不依赖播放器自己提供 seek 自定义动作。
    pub fn bridge_seek(&self, position_ms: u64) -> Result<String, String> {
        let cmd = format!(
            "CLASSPATH={} app_process /system/bin com.deck.Bridge --seek {}",
            BRIDGE_DEX, position_ms
        );
        let text = self.shell(&cmd).map_err(|e| e.to_string())?;
        let json = text
            .lines()
            .rev()
            .find(|l| l.trim_start().starts_with('{'))
            .map(|l| l.trim().to_string())
            .ok_or_else(|| "桥接程序没有返回结果".to_string())?;
        if !json.contains("\"ok\":true") {
            return Err(json);
        }
        Ok(json)
    }
}
