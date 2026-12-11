//! 窗口几何：拖到屏幕边缘吸附 + 贴边自动缩进（四边都支持）。
//!
//! 原则：**只在自己觉得"用户已经松手"的时候动窗口**。
//! 位置连续变化就是还在拖，绝不插手；稳定一小会儿之后才判断要不要贴边。
//! 鼠标一离开就缩，不给延时——要一直控制，用户会把窗口拖出来。

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize};

/// 吸附阈值（逻辑像素）：离边缘这么近就吸上去
const SNAP_PX: i32 = 18;
/// 贴边隐藏后仍然露在外面的宽度/高度（逻辑像素）
const PEEK_PX: i32 = 20;
/// 位置稳定多久算"松手"
const SETTLE: Duration = Duration::from_millis(220);
/// 滑进/滑出的动画时长
const SLIDE: Duration = Duration::from_millis(240);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    None,
    Left,
    Right,
    Top,
    Bottom,
}

impl Edge {
    fn as_str(self) -> Option<&'static str> {
        match self {
            Edge::None => None,
            Edge::Left => Some("left"),
            Edge::Right => Some("right"),
            Edge::Top => Some("top"),
            Edge::Bottom => Some("bottom"),
        }
    }
    fn vertical(self) -> bool {
        matches!(self, Edge::Top | Edge::Bottom)
    }
}

#[derive(Debug)]
pub struct GeomPrefs {
    pub snap: bool,
    pub autohide: bool,
    /// 前端 mouseenter/mouseleave 同步过来
    pub hover: bool,
    /// 当前是否缩在屏幕外（由本线程写，别处只读）
    pub collapsed: bool,
    /// 正在播滑动动画（这期间别把位置写进配置）
    pub animating: bool,
    /// 来电等场景强制展开：忽略 hover、不允许缩回去
    pub force_open: bool,
    /// 强制展开时顺便挪到屏幕中央
    pub pop_center: bool,
}

impl Default for GeomPrefs {
    fn default() -> Self {
        Self {
            snap: true,
            autohide: false,
            hover: false,
            force_open: false,
            pop_center: false,
            collapsed: false,
            animating: false,
        }
    }
}

pub fn spawn(app: AppHandle, prefs: Arc<Mutex<GeomPrefs>>) {
    std::thread::spawn(move || run(app, prefs));
}

/// 吸附落定后把位置记进 config.ini（隐藏状态不记）
fn remember(x: i32, y: i32) {
    let _ = crate::config::save_position(x, y);
}

/// 告诉前端"现在贴在哪一边、是不是缩起来了"，让它画那个小把手
fn broadcast(app: &AppHandle, edge: Edge, collapsed: bool) {
    let _ = app.emit(
        "dock",
        serde_json::json!({ "edge": edge.as_str(), "collapsed": collapsed }),
    );
}

/// 沿单一坐标轴滑动：按真实时钟推进 + smoothstep 缓动，只在整数坐标变化时才搬窗口。
/// 每次 `set_position` 都要等 DWM/WebView2 重合成，实测 10~40ms 抖动，
/// 所以按 15ms 采样、掉帧就跳过，比硬凑帧更稳。
fn slide_to(win: &tauri::WebviewWindow, from: (i32, i32), to: (i32, i32)) {
    if from == to {
        return;
    }
    let start = Instant::now();
    let (fx, fy) = (from.0 as f64, from.1 as f64);
    let (tx, ty) = (to.0 as f64, to.1 as f64);
    let mut last = from;
    while start.elapsed() < SLIDE {
        let p = (start.elapsed().as_secs_f64() / SLIDE.as_secs_f64()).min(1.0);
        let eased = p * p * (3.0 - 2.0 * p); // smoothstep：两端都慢慢起停
        let cur = (
            (fx + (tx - fx) * eased).round() as i32,
            (fy + (ty - fy) * eased).round() as i32,
        );
        if cur != last {
            let _ = win.set_position(PhysicalPosition::new(cur.0, cur.1));
            last = cur;
        }
        std::thread::sleep(Duration::from_millis(15));
    }
    let _ = win.set_position(PhysicalPosition::new(to.0, to.1));
}

fn run(app: AppHandle, prefs: Arc<Mutex<GeomPrefs>>) {
    let win = match app.get_webview_window("main") {
        Some(w) => w,
        None => return,
    };

    let scale = win.scale_factor().unwrap_or(1.0).max(0.5);
    let snap_px = (SNAP_PX as f64 * scale).round() as i32;
    let peek = (PEEK_PX as f64 * scale).round() as i32;

    let mut last_pos: Option<PhysicalPosition<i32>> = None;
    let mut last_size: Option<PhysicalSize<u32>> = None;
    let mut settle_at = Instant::now();
    let mut edge = Edge::None;
    let mut collapsed = false;
    let mut announced = (Edge::None, false);

    let mut force_restore: Option<(i32, i32, bool)> = None;
    // 瞬移回原位后，WebView 会补发一次 mouseenter，别让它把窗口又拽出来
    let mut hover_guard: Option<Instant> = None;
    let mut was_force = false;

    loop {
        std::thread::sleep(Duration::from_millis(16));

        // 来电时要求强制展开：连托盘里藏着也得拽出来
        let (force, pop_center) = {
            let g = prefs.lock().unwrap();
            (g.force_open, g.pop_center)
        };
        if !win.is_visible().unwrap_or(true) {
            if force {
                let _ = win.show();
            } else {
                continue;
            }
        }

        let (snap, autohide, hover_raw) = {
            let g = prefs.lock().unwrap();
            (g.snap, g.autohide, g.hover)
        };
        // 强制展开时把 hover 当 true 用：既会把缩进去的滑出来，也不会再缩回去
        let hover = if hover_guard.map(|g| Instant::now() < g).unwrap_or(false) {
            false
        } else {
            hover_raw || force
        };
        let Some(pos) = win.outer_position().ok() else {
            continue;
        };
        let size = match win.outer_size() {
            Ok(s) => s,
            Err(_) => continue,
        };
        let (w, h) = (size.width as i32, size.height as i32);
        let (mx, my, mw, mh) = match win.current_monitor() {
            Ok(Some(m)) => {
                let p = m.position();
                let s = m.size();
                (p.x, p.y, s.width as i32, s.height as i32)
            }
            _ => (0, 0, 1920, 1080),
        };

        // 只写标记，不碰局部变量，避免闭包借用冲突
        let mark = |anim: bool, col: bool| {
            let mut g = prefs.lock().unwrap();
            g.animating = anim;
            g.collapsed = col;
        };

        // 展开后应该贴在屏幕里的位置
        let expanded = |edge: Edge, x: i32, y: i32| -> (i32, i32) {
            match edge {
                Edge::Left => (mx, y),
                Edge::Right => (mx + mw - w, y),
                Edge::Top => (x, my),
                Edge::Bottom => (x, my + mh - h),
                Edge::None => (x, y),
            }
        };
        // 缩起来之后的位置：只沿那条边露 peek 像素
        let collapsed_at = |edge: Edge, x: i32, y: i32| -> (i32, i32) {
            match edge {
                Edge::Left => (mx - w + peek, y),
                Edge::Right => (mx + mw - peek, y),
                Edge::Top => (x, my - h + peek),
                Edge::Bottom => (x, my + mh - peek),
                Edge::None => (x, y),
            }
        };

        // 窗体尺寸变了（主界面 ↔ 设置页）：从贴边隐藏里拉回来
        if last_size != Some(size) {
            last_size = Some(size);
            if collapsed {
                let (x, y) = expanded(edge, pos.x, pos.y);
                collapsed = false;
                mark(true, collapsed);
                slide_to(&win, (pos.x, pos.y), (x, y));
                mark(false, collapsed);
                last_pos = Some(PhysicalPosition::new(x, y));
                edge = Edge::None;
                settle_at = Instant::now();
                continue;
            }
        }

        // 关了开关还缩在外面 = bug，立刻拉回来
        if collapsed && (!autohide || !snap) {
            let (x, y) = expanded(edge, pos.x, pos.y);
            collapsed = false;
            mark(true, collapsed);
            slide_to(&win, (pos.x, pos.y), (x, y));
            mark(false, collapsed);
            last_pos = Some(PhysicalPosition::new(x, y));
            edge = Edge::None;
            settle_at = Instant::now();
            continue;
        }

        // 用户还在拖着 —— 位置一变就重置计时，并把自己拉回展开状态
        if last_pos != Some(pos) {
            last_pos = Some(pos);
            settle_at = Instant::now();
            if collapsed {
                collapsed = false;
                edge = Edge::None;
            }
            continue;
        }

        if settle_at.elapsed() < SETTLE {
            continue;
        }

        // 吸附：离边 18px 以内、或者已经越过边界（拖到屏幕外）都吸回来。
        // 左右/上下各自取"超出更多"的一侧，避免宽窗口两边同时命中时乱跳。
        if snap && !collapsed {
            let mut x = pos.x;
            let mut y = pos.y;
            let mut edge_x = Edge::None;
            let mut edge_y = Edge::None;

            let over_left = mx - pos.x;
            let over_right = (pos.x + w) - (mx + mw);
            if over_left > -snap_px && over_left >= over_right {
                x = mx;
                edge_x = Edge::Left;
            } else if over_right > -snap_px {
                x = mx + mw - w;
                edge_x = Edge::Right;
            }

            let over_top = my - pos.y;
            let over_bottom = (pos.y + h) - (my + mh);
            if over_top > -snap_px && over_top >= over_bottom {
                y = my;
                edge_y = Edge::Top;
            } else if over_bottom > -snap_px {
                y = my + mh - h;
                edge_y = Edge::Bottom;
            }

            if x != pos.x || y != pos.y {
                mark(true, collapsed);
                let _ = win.set_position(PhysicalPosition::new(x, y));
                mark(false, collapsed);
                last_pos = Some(PhysicalPosition::new(x, y));
                settle_at = Instant::now();
                remember(x, y);
            }
            // 同时贴着两条边时，横向优先（横着滑走比竖着更符合直觉）
            edge = if edge_x != Edge::None { edge_x } else { edge_y };
        }

        // 来电面板：直接出现 / 直接消失，不做任何滑动动画
        if force != was_force {
            was_force = force;
            if force {
                if force_restore.is_none() {
                    force_restore = Some((pos.x, pos.y, collapsed));
                }
                let target = if pop_center {
                    let cx = mx + (mw - w) / 2;
                    // 竖向放在"中央偏下"：像系统横幅那样出现在视线下方，不挡正中间
                    let cy = my + ((mh - h) as f64 * 0.72) as i32;
                    (cx, cy)
                } else if collapsed && edge != Edge::None {
                    expanded(edge, pos.x, pos.y)
                } else {
                    (pos.x, pos.y)
                };
                let _ = win.set_position(PhysicalPosition::new(target.0, target.1));
                collapsed = false;
                mark(false, false);
                last_pos = Some(PhysicalPosition::new(target.0, target.1));
            } else if let Some((rx, ry, was_collapsed)) = force_restore.take() {
                let _ = win.set_position(PhysicalPosition::new(rx, ry));
                collapsed = was_collapsed;
                mark(false, collapsed);
                last_pos = Some(PhysicalPosition::new(rx, ry));
            }
            settle_at = Instant::now();
            // 瞬移后 WebView 会补发 mouseenter，别让它立刻按 hover 又把窗口拽出来
            hover_guard = Some(Instant::now() + Duration::from_millis(500));
            continue;
        }

        // 贴边隐藏：鼠标一离开就沿那条边缩进去
        if autohide && edge != Edge::None {
            if collapsed {
                if hover {
                    let (x, y) = expanded(edge, pos.x, pos.y);
                    collapsed = false;
                    mark(true, collapsed);
                    slide_to(&win, (pos.x, pos.y), (x, y));
                    mark(false, collapsed);
                    last_pos = Some(PhysicalPosition::new(x, y));
                    settle_at = Instant::now();
                    remember(x, y);
                }
            } else if !hover {
                let (x, y) = collapsed_at(edge, pos.x, pos.y);
                collapsed = true;
                mark(true, collapsed);
                slide_to(&win, (pos.x, pos.y), (x, y));
                mark(false, collapsed);
                last_pos = Some(PhysicalPosition::new(x, y));
                settle_at = Instant::now();
            }
        }

        if announced != (edge, collapsed) {
            announced = (edge, collapsed);
            broadcast(&app, edge, collapsed);
            eprintln!("[geom] 贴边 {:?}（{}向）collapsed={}",
                edge, if edge.vertical() { "竖向" } else { "横向" }, collapsed);
        }
    }
}
