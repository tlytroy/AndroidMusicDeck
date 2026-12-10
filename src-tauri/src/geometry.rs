//! 窗口几何：拖到边缘吸附 + 贴边自动缩进。
//!
//! 做法刻意保守——**只在自己觉得"用户已经松手"的时候动窗口**：
//! 位置连续变化就是还在拖，绝不插手；稳定 250 ms 之后才判断要不要贴边。
//! 这样既不会跟用户抢窗口，也不会在拖拽中途把窗口吸走。

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager, PhysicalPosition};

/// 吸附阈值（逻辑像素）
const SNAP_PX: i32 = 16;
/// 贴边隐藏后仍然露在外面的宽度（逻辑像素）
const PEEK_PX: i32 = 6;
/// 位置稳定多久算"松手"
const SETTLE: Duration = Duration::from_millis(250);
/// 鼠标移开多久之后缩进去
const HIDE_DELAY: Duration = Duration::from_millis(700);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    None,
    Left,
    Right,
}

#[derive(Debug)]
pub struct GeomPrefs {
    pub snap: bool,
    pub autohide: bool,
    /// 前端 mouseenter/mouseleave 同步过来
    pub hover: bool,
}

impl Default for GeomPrefs {
    fn default() -> Self {
        Self {
            snap: true,
            autohide: false,
            hover: false,
        }
    }
}

pub fn spawn(app: AppHandle, prefs: Arc<Mutex<GeomPrefs>>) {
    std::thread::spawn(move || run(app, prefs));
}

fn run(app: AppHandle, prefs: Arc<Mutex<GeomPrefs>>) {
    // 等窗口和 webview 都就绪
    std::thread::sleep(Duration::from_millis(1200));

    let mut last_pos: Option<PhysicalPosition<i32>> = None;
    let mut settle_at = Instant::now();
    let mut edge = Edge::None;
    let mut collapsed = false;
    let mut left_at: Option<Instant> = None;

    loop {
        std::thread::sleep(Duration::from_millis(120));

        let Some(win) = app.get_webview_window("main") else {
            continue;
        };
        let (Ok(pos), Ok(size)) = (win.outer_position(), win.outer_size()) else {
            continue;
        };
        let (snap, autohide, hover) = {
            let p = prefs.lock().unwrap();
            (p.snap, p.autohide, p.hover)
        };
        let scale = win.scale_factor().unwrap_or(1.0);
        let snap_px = (SNAP_PX as f64 * scale) as i32;
        let peek = (PEEK_PX as f64 * scale) as i32;
        let w = size.width as i32;
        let h = size.height as i32;

        // 用户还在拖着 —— 位置一变就重置计时，并把自己拉回展开状态
        if last_pos != Some(pos) {
            last_pos = Some(pos);
            settle_at = Instant::now();
            if collapsed {
                collapsed = false;
                edge = Edge::None;
            }
            left_at = None;
            continue;
        }

        if settle_at.elapsed() < SETTLE {
            continue;
        }

        let Some(mon) = win.current_monitor().ok().flatten() else {
            continue;
        };
        let (mx, my) = (mon.position().x, mon.position().y);
        let (mw, mh) = (mon.size().width as i32, mon.size().height as i32);

        // 吸附：只在贴到左右/上/下边 16 px 以内时挪过去
        if snap && !collapsed {
            let mut x = pos.x;
            let mut y = pos.y;

            if (pos.x - mx).abs() <= snap_px {
                x = mx;
            } else if ((mx + mw) - (pos.x + w)).abs() <= snap_px {
                x = mx + mw - w;
            }
            if (pos.y - my).abs() <= snap_px {
                y = my;
            } else if ((my + mh) - (pos.y + h)).abs() <= snap_px {
                y = my + mh - h;
            }

            if x != pos.x || y != pos.y {
                let _ = win.set_position(PhysicalPosition::new(x, y));
                last_pos = Some(PhysicalPosition::new(x, y));
                settle_at = Instant::now();
                edge = if x == mx {
                    Edge::Left
                } else if x == mx + mw - w {
                    Edge::Right
                } else {
                    Edge::None
                };
                eprintln!("[geom] 吸附到 {:?} ({x},{y})", edge);
                continue;
            }
        }

        // 贴边隐藏：只在吸附到左右边、且鼠标不在窗口上时才缩
        if autohide && edge != Edge::None {
            if collapsed && hover {
                let x = if edge == Edge::Left { mx } else { mx + mw - w };
                let _ = win.set_position(PhysicalPosition::new(x, pos.y));
                last_pos = Some(PhysicalPosition::new(x, pos.y));
                settle_at = Instant::now();
                collapsed = false;
                left_at = None;
                eprintln!("[geom] 鼠标进入，滑回");
                continue;
            }

            if !collapsed {
                if hover {
                    left_at = None;
                } else {
                    let since = *left_at.get_or_insert_with(Instant::now);
                    if since.elapsed() >= HIDE_DELAY {
                        let x = if edge == Edge::Left {
                            mx - w + peek
                        } else {
                            mx + mw - peek
                        };
                        let _ = win.set_position(PhysicalPosition::new(x, pos.y));
                        last_pos = Some(PhysicalPosition::new(x, pos.y));
                        settle_at = Instant::now();
                        collapsed = true;
                        eprintln!("[geom] 贴边隐藏 {:?}", edge);
                    }
                }
            }
        } else {
            left_at = None;
        }
    }
}
