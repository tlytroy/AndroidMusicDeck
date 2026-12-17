//! 手机状态的独立轮询：电量 / 音频路由 / Wi-Fi。
//!
//! 三条铁律（`docs/ARCHITECTURE.md` 2.2）：
//! 1. **不复用 MediaSession 的轮询线程**——那边 500 ms 一拍，任何抖动都会拖慢控制响应；
//! 2. **到期才取**：电量 60 s、路由 5 s、Wi-Fi 30 s，三个都不到期就纯睡眠；
//! 3. **变化才发**：字段没变就不 emit，避免前端每 5 s 白重绘一次。

use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};

use media_core::device::{split_snapshot, DeviceStatus, Fresh};
use tauri::{AppHandle, Emitter};

use crate::AppState;

/// 手机型号基本不会变，十分钟补一次就够（换机/重连时才需要刷新）
const MODEL_EVERY: Duration = Duration::from_secs(600);
const BATTERY_EVERY: Duration = Duration::from_secs(60);
const ROUTE_EVERY: Duration = Duration::from_secs(5);
const WIFI_EVERY: Duration = Duration::from_secs(30);
/// 即使什么都没变，也每小时补发一次，防止前端因重启/断线而永远停在旧值
const HEARTBEAT: Duration = Duration::from_secs(3600);

pub fn spawn(app: AppHandle, state: Arc<AppState>) {
    std::thread::spawn(move || run(app, state));
}

fn run(app: AppHandle, state: Arc<AppState>) {
    let mut status = DeviceStatus::default();
    let mut seen = DeviceStatus::default();
    let mut emitted_at = Instant::now() - HEARTBEAT;

    // 冷启动立刻取一次完整快照
    let mut next = [Instant::now(), Instant::now(), Instant::now(), Instant::now()];
    let mut failures = 0u32;

    loop {
        // 离线 = 只睡觉。不 spawn adb，也就不会在后台反复弹黑框。
        if !state.online.load(Ordering::SeqCst) {
            failures = 0;
            std::thread::sleep(Duration::from_millis(500));
            continue;
        }
        let now = Instant::now();
        let fresh = Fresh {
            model: now >= next[3],
            battery: now >= next[0],
            route: now >= next[1],
            wifi: now >= next[2],
        };

        if fresh.model || fresh.battery || fresh.route || fresh.wifi {
            // 每次取当前连接句柄：手动重连可能换了 serial / adb 路径
            let adb = state.poll.lock().unwrap().clone();
            let raw = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                adb.device_snapshot(fresh.model, fresh.battery, fresh.route, fresh.wifi)
            }))
            .ok()
            .and_then(|r| r.ok());

            match raw {
                Some(raw) if !raw.trim().is_empty() => {
                    failures = 0;
                    let (part, got) = split_snapshot(&raw);
                    if got.model {
                        status.model = part.model;
                        next[3] = now + MODEL_EVERY;
                    }
                    // 只覆盖这一轮真的取到的段，其余沿用缓存
                    if got.battery {
                        status.battery = part.battery;
                        next[0] = now + BATTERY_EVERY;
                    }
                    if got.route {
                        status.route = part.route;
                        next[1] = now + ROUTE_EVERY;
                    }
                    if got.wifi {
                        status.wifi = part.wifi;
                        next[2] = now + WIFI_EVERY;
                    }

                    // 暂停时系统把 STREAM_MUSIC 路由回扬声器是正常现象，
                    // 只有"正在播却不在蓝牙"才算异常，别在暂停时天天报警。
                    let playing = state
                        .last
                        .lock()
                        .unwrap()
                        .as_ref()
                        .map(|s| s.now.playing)
                        .unwrap_or(false);
                    if !playing {
                        status.route.bt_active_but_not_routing = false;
                    }

                    let changed = status != seen;
                    if changed || emitted_at.elapsed() >= HEARTBEAT {
                        seen = status.clone();
                        emitted_at = now;
                        *state.device.lock().unwrap() = status.clone();
                        if let Err(e) = app.emit("device", &status) {
                            eprintln!("[dev] emit 失败: {e}");
                        }
                        eprintln!(
                            "[dev] bat={:?}% {:?} route={:?} {:?} wifi={:?}",
                            status.battery.level,
                            status.battery.plug,
                            status.route.kind,
                            status.route.device_name,
                            status.wifi.ssid
                        );
                    }
                }
                _ => {
                    failures += 1;
                    // 连不上就退避，别每秒怼一次 adb
                    let backoff = Duration::from_secs((failures as u64 * 5).min(30));
                    next = [
                        now + backoff,
                        now + backoff.min(ROUTE_EVERY),
                        now + backoff,
                        now + backoff.min(MODEL_EVERY),
                    ];
                    if failures == 1 || failures % 10 == 0 {
                        eprintln!("[dev] 取状态失败 ×{failures}，{backoff:?} 后重试");
                    }
                }
            }
        }

        std::thread::sleep(Duration::from_millis(1000));
    }
}
