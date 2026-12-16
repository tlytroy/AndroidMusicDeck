//! Tauri 外壳：把 media-core 的 ADB 能力暴露成命令，并定时把状态推给前端。
//!
//! 关键约定：**所有命令都是 `async` + `spawn_blocking`**。
//! Tauri v2 里同步命令跑在主线程上，而一次 adb 往返要 150~600ms，
//! 放主线程上就是「点一下卡一下、拖动卡死」。异步命令丢到线程池，UI 线程永不阻塞。
//!
//! 另外把 adb 句柄拆成两个：`adb` 给控制用、`poll` 给轮询线程用，
//! 两者各自一把锁，点击不必等轮询跑完。

mod config;
mod autostart;
mod geometry;
mod scheduler;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use config::Config;
use media_core::device::DeviceStatus;
use media_core::{guess_adb, Adb, Snapshot};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager};

/// 单实例闸门：第一个进程占住这个端口，后续进程把「显示」信号发过来就退出。
const INSTANCE_PORT: u16 = 47654;

pub(crate) struct AppState {
    /// 控制通道（按键、音量、连接）
    adb: Mutex<Adb>,
    /// 轮询通道，独占一把锁，避免点击被一轮轮的快照堵住
    poll: Mutex<Adb>,
    /// 最近一次成功快照
    last: Mutex<Option<Snapshot>>,
    /// 手机状态（电量/路由/Wi-Fi），由 scheduler 写入，供前端冷启动时直接取
    device: Mutex<DeviceStatus>,
    /// 窗口几何偏好（吸附/贴边隐藏/鼠标悬停），由 geometry 线程消费
    geom: Arc<Mutex<geometry::GeomPrefs>>,
    /// 当前生效的配置；设置页保存后立即替换，轮询线程和 get_config 都读这一份
    cfg: Mutex<Config>,
}

/// 把阻塞活丢给线程池，等它算完再回给前端。UI 线程全程不阻塞。
async fn blocking<T, F>(f: F) -> Result<T, String>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    tauri::async_runtime::spawn_blocking(f)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn snapshot(state: tauri::State<'_, Arc<AppState>>) -> Result<Snapshot, String> {
    let st = state.inner().clone();
    blocking(move || {
        let adb = st.adb.lock().unwrap();
        adb.snapshot().map_err(|e| e.to_string())
    })
    .await?
}

#[tauri::command]
async fn dispatch(state: tauri::State<'_, Arc<AppState>>, action: String) -> Result<(), String> {
    let st = state.inner().clone();
    let act = action.clone();
    let r = blocking(move || {
        let adb = st.adb.lock().unwrap();
        adb.dispatch(&act).map_err(|e| e.to_string())
    })
    .await?;
    eprintln!("[ctl] {action} -> {r:?}");
    r
}

#[tauri::command]
async fn set_volume(state: tauri::State<'_, Arc<AppState>>, value: i32) -> Result<(), String> {
    let st = state.inner().clone();
    let r = blocking(move || {
        let adb = st.adb.lock().unwrap();
        adb.set_volume(value).map_err(|e| e.to_string())
    })
    .await?;
    eprintln!("[vol] set {value} -> {r:?}");
    r
}

/// 点一下「喜欢」（当前支持网易云音乐：自定义动作 com.netease.cloudmusic.STAR）。
/// 发送动作由 bridge dex 完成，结果以下一次快照里的 liked 为准。
#[tauri::command]
async fn toggle_like(state: tauri::State<'_, Arc<AppState>>) -> Result<String, String> {
    let st = state.inner().clone();
    let r = blocking(move || {
        let dex = config::exe_dir().join("bridge").join("classes.dex");
        let adb = st.adb.lock().unwrap();
        if !adb.bridge_push(&dex) {
            return Err("桥接程序推送失败".to_string());
        }
        adb.bridge_like()
    })
    .await?;
    eprintln!("[like] -> {r:?}");
    r
}

#[tauri::command]
async fn connect(
    state: tauri::State<'_, Arc<AppState>>,
    serial: String,
) -> Result<bool, String> {
    {
        let mut adb = state.adb.lock().unwrap();
        adb.serial = serial.clone();
    }
    {
        let mut p = state.poll.lock().unwrap();
        p.serial = serial.clone();
    }
    config::save_serial(&serial);

    let st = state.inner().clone();
    blocking(move || st.adb.lock().unwrap().ensure()).await
}

#[tauri::command]
async fn devices(state: tauri::State<'_, Arc<AppState>>) -> Result<Vec<String>, String> {
    let st = state.inner().clone();
    blocking(move || st.adb.lock().unwrap().devices()).await
}

/// 手动触发一次自救：配置地址 → 在线设备 → mDNS 扫端口。
#[tauri::command]
async fn reconnect(state: tauri::State<'_, Arc<AppState>>) -> Result<String, String> {
    let st = state.inner().clone();
    let serial = blocking(move || {
        let mut adb = st.adb.lock().unwrap();
        let ok = adb.recover();
        (ok, adb.serial.clone())
    })
    .await?;
    if serial.0 {
        config::save_serial(&serial.1);
        Ok(serial.1)
    } else {
        Err("没有找到可用设备".into())
    }
}

/// 用户自己拖进来的封面：存成 exe 目录下的 cover.png。
/// 不联网、不从手机取图，纯粹本地文件。
fn cover_path() -> PathBuf {
    config::exe_dir().join("cover.png")
}

/// 取当前封面（data URL），没有就是 None
#[tauri::command]
fn cover() -> Option<String> {
    use base64::Engine;
    let bytes = std::fs::read(cover_path()).ok()?;
    Some(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(bytes)
    ))
}

/// 存封面：前端已经用 canvas 居中裁成正方形，这里只负责落盘
#[tauri::command]
fn set_cover(data_url: String) -> Result<(), String> {
    use base64::Engine;
    let b64 = data_url
        .split_once("base64,")
        .map(|(_, b)| b)
        .ok_or("不是 data URL")?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(b64)
        .map_err(|e| e.to_string())?;
    std::fs::write(cover_path(), bytes).map_err(|e| e.to_string())?;
    eprintln!("[cover] 已保存 {} 字节", b64.len());
    Ok(())
}

/// 清除封面，回到默认占位图
#[tauri::command]
fn clear_cover() -> Result<(), String> {
    let _ = std::fs::remove_file(cover_path());
    Ok(())
}

/// 前端 JS 报错转发到 stderr，方便在没有 devtools 的时候定位
#[tauri::command]
fn client_error(msg: String) {
    eprintln!("[js] {msg}");
}

/// 「退出」= 真的退出（托盘菜单用它），不是隐藏到托盘。
#[tauri::command]
fn quit(app: tauri::AppHandle) {
    app.exit(0);
}

/// 设置面板要读的配置（含 ini 路径，方便用户知道改的是哪个文件）。
#[derive(serde::Serialize)]
struct CfgView {
    serial: String,
    adb: String,
    discover: bool,
    poll_ms: u64,
    always_on_top: bool,
    snap: bool,
    autohide: bool,
    autostart: bool,
    lang: String,
    accent: String,
    call_enabled: bool,
    auto_answer: bool,
    answer_delay: u32,
    call_quiet: bool,
    pop_center: bool,
    ini: String,
}


/// 前端冷启动时先取一次缓存，不用等 scheduler 下一次 emit。

/// 前端把 mouseenter/mouseleave 同步过来，贴边隐藏靠它判断"鼠标还在不在"。
/// 窗口没有标题栏关闭按钮：界面上的 × 与托盘「隐藏到托盘」都走这里
#[tauri::command]
fn hide_window(app: tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
        eprintln!("[app] hide_window -> {:?}", w.is_visible());
    }
}

#[tauri::command]
fn hover(state: tauri::State<'_, Arc<AppState>>, on: bool) {
    state.geom.lock().unwrap().hover = on;
}

#[tauri::command]
fn device_status(state: tauri::State<'_, Arc<AppState>>) -> DeviceStatus {
    state.device.lock().unwrap().clone()
}

#[tauri::command]
fn get_config(state: tauri::State<'_, Arc<AppState>>) -> CfgView {
    let cfg = state.cfg.lock().unwrap().clone();
    CfgView {
        serial: state.adb.lock().unwrap().serial.clone(),
        adb: cfg.adb.clone(),
        discover: cfg.discover,
        poll_ms: cfg.poll_ms,
        always_on_top: cfg.always_on_top,
        snap: cfg.snap,
        autohide: cfg.autohide,
        autostart: cfg.autostart,
        lang: cfg.lang.clone(),
        accent: cfg.accent.clone(),
        call_enabled: cfg.call_enabled,
        auto_answer: cfg.auto_answer,
        answer_delay: cfg.answer_delay,
        call_quiet: cfg.call_quiet,
        pop_center: cfg.pop_center,
        ini: config::ini_path().display().to_string(),
    }
}

/// 设置页内容比播放器高，切过去时把窗口撑高，回来再收回去。
/// 播放器固定 424×148，设置页 424×320（够放下全部行 + 折叠的诊断区）。
/// 设置页按内容自动定高：无滚动条，整页铺开。
#[tauri::command]
fn fit_height(height: f64, window: tauri::WebviewWindow) -> Result<(), String> {
    let h = height.clamp(180.0, 900.0).round();
    window
        .set_size(tauri::LogicalSize::new(424.0, h))
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn resize_for(view: String, window: tauri::WebviewWindow) -> Result<(), String> {
    let (w, h) = match view.as_str() {
        "settings" => (424.0, 322.0),
        _ => (424.0, 160.0),
    };
    window
        .set_size(tauri::LogicalSize::new(w, h))
        .map_err(|e| e.to_string())
}

/// 保存设置：写 ini → 同步到两个 adb 句柄 → 立刻按新地址连一次。
#[tauri::command]
async fn save_config(
    state: tauri::State<'_, Arc<AppState>>,
    serial: String,
    adb: Option<String>,
    discover: Option<bool>,
    poll_ms: Option<u64>,
    always_on_top: Option<bool>,
    snap: Option<bool>,
    autohide: Option<bool>,
    autostart: Option<bool>,
    lang: Option<String>,
    accent: Option<String>,
    call_enabled: Option<bool>,
    auto_answer: Option<bool>,
    answer_delay: Option<u32>,
    call_quiet: Option<bool>,
    pop_center: Option<bool>,
) -> Result<String, String> {
    let old = state.cfg.lock().unwrap().clone();
    let cfg = Config {
        adb: adb.unwrap_or(old.adb),
        serial: serial.clone(),
        discover: discover.unwrap_or(old.discover),
        poll_ms: poll_ms.unwrap_or(old.poll_ms).clamp(120, 10_000),
        always_on_top: always_on_top.unwrap_or(old.always_on_top),
        snap: snap.unwrap_or(old.snap),
        autohide: autohide.unwrap_or(old.autohide),
        autostart: autostart.unwrap_or(old.autostart),
        lang: lang.unwrap_or(old.lang),
        accent: accent.unwrap_or(old.accent),
        call_enabled: call_enabled.unwrap_or(old.call_enabled),
        auto_answer: auto_answer.unwrap_or(old.auto_answer),
        answer_delay: answer_delay.unwrap_or(old.answer_delay).clamp(0, 60),
        call_quiet: call_quiet.unwrap_or(old.call_quiet),
        pop_center: pop_center.unwrap_or(old.pop_center),
        x: old.x,
        y: old.y,
    };
    let path = config::save(&cfg).map_err(|e| e.to_string())?;
    // 新配置立刻成为当前配置：下一次 get_config / 轮询就按新值工作，无需重启
    *state.cfg.lock().unwrap() = cfg.clone();

    // 开机自启：系统侧立即落地（写失败只记日志，别挡住其它设置保存）
    if autostart.is_some() {
        if let Err(e) = autostart::apply(cfg.autostart) {
            eprintln!("[app] 开机自启设置失败：{e}");
        }
    }

    // 几何偏好立即生效，不用重启
    {
        let mut g = state.geom.lock().unwrap();
        g.snap = cfg.snap;
        g.autohide = cfg.autohide;
        g.pop_center = cfg.pop_center;
    }

    {
        let mut a = state.adb.lock().unwrap();
        a.serial = serial.clone();
    }
    {
        let mut p = state.poll.lock().unwrap();
        p.serial = serial.clone();
    }
    eprintln!("[cfg] 已保存到 {}，serial={serial:?}", path.display());

    let st = state.inner().clone();
    let ok = blocking(move || st.adb.lock().unwrap().ensure()).await?;
    Ok(format!(
        "{}|{ok}",
        path.display()
    ))
}

#[derive(serde::Serialize)]
struct DeviceEntry {
    serial: String,
    label: String,
    /// usb / wifi / mdns
    source: String,
    current: bool,
}

/// 设置页的设备下拉：`adb devices -l` 的 USB / 无线，加上 mDNS 扫到的无线调试端口。
#[tauri::command]
async fn devices_list(state: tauri::State<'_, Arc<AppState>>) -> Result<Vec<DeviceEntry>, String> {
    let st = state.inner().clone();
    blocking(move || {
        let adb = st.adb.lock().unwrap();
        let cur = adb.serial.clone();
        let mut out: Vec<DeviceEntry> = Vec::new();
        for (serial, model, usb) in adb.devices_detail() {
            let label = if model.is_empty() {
                serial.clone()
            } else {
                format!("{model} · {serial}")
            };
            out.push(DeviceEntry {
                current: serial == cur,
                serial,
                label,
                source: if usb { "usb" } else { "wifi" }.to_string(),
            });
        }
        for addr in adb.mdns_services() {
            if out.iter().any(|d| d.serial == addr) {
                continue;
            }
            out.push(DeviceEntry {
                current: addr == cur,
                label: addr.clone(),
                serial: addr,
                source: "mdns".to_string(),
            });
        }
        out
    })
    .await
}

/// 接听 / 挂断。
/// - accept: KEYCODE_HEADSETHOOK(79)，和耳机线控按键同一个通道
/// - end:    KEYCODE_ENDCALL(6)
#[tauri::command]
async fn call_action(state: tauri::State<'_, Arc<AppState>>, action: String) -> Result<(), String> {
    let key = match action.as_str() {
        "accept" => 79,
        "end" => 6,
        _ => return Err(format!("未知的通话动作: {action}")),
    };
    let st = state.inner().clone();
    let r = blocking(move || {
        let adb = st.adb.lock().unwrap();
        adb.call_key(key).map_err(|e| e.to_string())
    })
    .await?;
    r
}

/// 扫描可连接的地址：在线设备 + mDNS 广播到的无线调试端口。
#[tauri::command]
async fn discover(state: tauri::State<'_, Arc<AppState>>) -> Result<Vec<String>, String> {
    let st = state.inner().clone();
    blocking(move || {
        let adb = st.adb.lock().unwrap();
        let mut out = adb.devices();
        for addr in adb.mdns_services() {
            if !out.contains(&addr) {
                out.push(addr);
            }
        }
        out
    })
    .await
}

fn show_window(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn toggle_window(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        if w.is_visible().unwrap_or(false) {
            let _ = w.hide();
        } else {
            let _ = w.show();
            let _ = w.unminimize();
            let _ = w.set_focus();
        }
    }
}

/// 托盘菜单点一下就干一件事，全部丢到线程里跑，别堵消息循环。
fn handle_menu(app: &tauri::AppHandle, id: &str) {
    match id {
        "quit" => app.exit(0),
        "show" => show_window(app),
        "hide" => {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.hide();
            }
        }
        "settings" => {
            show_window(app);
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.emit("open-settings", ());
            }
        }
        "prev" | "toggle" | "next" => {
            let action = match id {
                "prev" => "previous",
                "next" => "next",
                _ => "play-pause",
            };
            let app = app.clone();
            std::thread::spawn(move || {
                if let Some(st) = app.try_state::<Arc<AppState>>() {
                    let adb = st.adb.lock().unwrap();
                    let _ = adb.dispatch(action);
                }
            });
        }
        "reconnect" => {
            let app = app.clone();
            std::thread::spawn(move || {
                if let Some(st) = app.try_state::<Arc<AppState>>() {
                    let ok = st.poll.lock().unwrap().recover();
                    eprintln!("[tray] reconnect -> {ok}");
                    show_window(&app);
                }
            });
        }
        _ => {}
    }
}

fn build_tray(app: &tauri::AppHandle) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "显示播放器", true, None::<&str>)?;
    let prev = MenuItem::with_id(app, "prev", "上一首", true, None::<&str>)?;
    let toggle = MenuItem::with_id(app, "toggle", "播放 / 暂停", true, None::<&str>)?;
    let next = MenuItem::with_id(app, "next", "下一首", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "设置…", true, None::<&str>)?;
    let recon = MenuItem::with_id(app, "reconnect", "重新连接手机", true, None::<&str>)?;
    let hide = MenuItem::with_id(app, "hide", "隐藏到托盘", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
    let sep1 = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let sep3 = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(
        app,
        &[
            &show, &hide, &sep1, &prev, &toggle, &next, &sep2, &settings, &recon, &sep3, &quit_item,
        ],
    )?;

    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip("AndroidMusicDeck")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, ev| handle_menu(app, &ev.id().0))
        .on_tray_icon_event(|tray, ev| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = ev
            {
                toggle_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

/// 单实例闸门。返回 false 表示已有实例在跑，本进程已经把「显示」信号发出去，可以退出了。
fn instance_gate(app: &tauri::AppHandle) -> bool {
    match std::net::TcpListener::bind(("127.0.0.1", INSTANCE_PORT)) {
        Ok(listener) => {
            let handle = app.clone();
            std::thread::spawn(move || {
                use std::io::Read;
                for mut stream in listener.incoming().flatten() {
                    let mut buf = [0u8; 32];
                    let _ = stream.read(&mut buf);
                    show_window(&handle);
                }
            });
            true
        }
        Err(_) => {
            use std::io::Write;
            if let Ok(mut s) = std::net::TcpStream::connect(("127.0.0.1", INSTANCE_PORT)) {
                let _ = s.write_all(b"show\n");
                let _ = s.flush();
                std::thread::sleep(Duration::from_millis(250));
            }
            false
        }
    }
}

pub fn run() {
    let cfg = config::load_or_create();

    tauri::Builder::default()
        .setup(move |app| {
            if !instance_gate(app.handle()) {
                eprintln!("[app] 已有实例在运行，唤醒它之后退出");
                std::process::exit(0);
            }

            let exe = if cfg.adb.is_empty() {
                guess_adb()
            } else {
                PathBuf::from(&cfg.adb)
            };
            eprintln!(
                "[cfg] adb={} serial={:?} discover={} poll={}ms call_enabled={} delay={}",
                exe.display(),
                cfg.serial,
                cfg.discover,
                cfg.poll_ms,
                cfg.call_enabled,
                cfg.answer_delay
            );

            let mut adb = Adb::new(exe.clone(), cfg.serial.clone());
            if adb.serial.is_empty() {
                adb.serial = adb.devices().into_iter().next().unwrap_or_default();
                if adb.serial.is_empty() && cfg.discover {
                    adb.recover();
                }
            }
            // 轮询用独立句柄：同一个 serial，不同的进程调用，互不抢锁
            let poll_adb = Adb::new(exe, adb.serial.clone());

            let state = Arc::new(AppState {
                adb: Mutex::new(adb),
                poll: Mutex::new(poll_adb),
                last: Mutex::new(None),
                device: Mutex::new(DeviceStatus::default()),
                geom: Arc::new(Mutex::new(geometry::GeomPrefs {
                    snap: cfg.snap,
                    autohide: cfg.autohide,
                    hover: false,
                    collapsed: false,
                    animating: false,
                    force_open: false,
                    pop_center: cfg.pop_center,
                })),
                cfg: Mutex::new(cfg.clone()),
            });
            app.manage(state.clone());

            // 自启开关是"系统里有没有这一项"，不是配置里写了什么：以开关为准自愈一次
            eprintln!(
                "[app] autostart cfg={} 系统侧={}",
                cfg.autostart,
                autostart::is_enabled()
            );
            if cfg.autostart && !autostart::is_enabled() {
                let _ = autostart::apply(true);
            }

            if let Some(w) = app.get_webview_window("main") {
                let _ = w.set_always_on_top(cfg.always_on_top);
                // 开机自启进来的（--hidden）只留托盘，不弹窗。
                // webview 起来后 Tauri 会再 show 一次，所以这里补几次 hide 压住它。
                if std::env::args().any(|a| a == "--hidden") {
                    let _ = w.hide();
                    let h = app.handle().clone();
                    std::thread::spawn(move || {
                        for _ in 0..4 {
                            std::thread::sleep(std::time::Duration::from_millis(350));
                            if let Some(win) = h.get_webview_window("main") {
                                let _ = win.hide();
                            }
                        }
                    });
                    eprintln!("[app] --hidden 启动，窗口收进托盘");
                }
                match (cfg.x, cfg.y) {
                    (Some(x), Some(y)) => {
                        let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
                    }
                    // 第一次运行：放屏幕正中偏下，别贴着左上角
                    _ => {
                        if let (Ok(size), Ok(Some(mon))) = (w.outer_size(), w.current_monitor()) {
                            let mp = mon.position();
                            let ms = mon.size();
                            let x = mp.x + (ms.width as i32 - size.width as i32) / 2;
                            let y = mp.y + (ms.height as f64 * 0.62) as i32 - size.height as i32 / 2;
                            let _ = w.set_position(tauri::PhysicalPosition::new(x.max(0), y.max(0)));
                        }
                    }
                }
            }

            // 调试：DECK_VIEW=settings 启动即进设置页（等 webview 起来再发，早发会丢）
            if std::env::var("DECK_VIEW").map(|v| v == "settings").unwrap_or(false) {
                let h = app.handle().clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(1800));
                    let _ = h.emit("open-settings", ());
                });
            }

            build_tray(app.handle())?;
            eprintln!("[app] 托盘已建立");

            // 窗口几何：贴边吸附 / 贴边隐藏
            geometry::spawn(app.handle().clone(), state.geom.clone());

            // 手机状态轮询（电量/路由/Wi-Fi），独立线程 + 独立 adb 句柄
            // 注意：std::sync::Mutex 不可重入，两次 lock 写在一行会直接死锁（踩过）
            let (dev_exe, dev_serial) = {
                let a = state.adb.lock().unwrap();
                (a.exe.clone(), a.serial.clone())
            };
            let dev_adb = Adb::new(dev_exe, dev_serial);
            scheduler::spawn(app.handle().clone(), dev_adb, state.clone());

            // 状态轮询线程（在自己的线程里，不碰 UI 线程）
            let handle = app.handle().clone();
            // 桥接：只在曲目变化时跑一次，避免每轮 poll 都起进程
            let mut last_bridge_key = String::new();
            let bridge_busy = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let discover = cfg.discover;
            std::thread::spawn(move || {
                let mut misses = 0u32;
                let started = std::time::Instant::now();
                let mut ringing_since: Option<std::time::Instant> = None;
                let mut quiet_on = false;
                loop {
                    // 单次快照出错、甚至 panic，都不许把整条轮询线程带走
                    let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        let mut adb = state.poll.lock().unwrap();
                        if adb.ensure() {
                            return adb.snapshot().ok();
                        }
                        // 连续掉线才尝试自救，避免每轮都扫 mDNS 拖慢节奏
                        misses += 1;
                        if misses >= 6 && discover && adb.recover() {
                            misses = 0;
                            return adb.snapshot().ok();
                        }
                        None
                    }))
                    .ok()
                    .flatten();

                    let mut out = out;
                    if let Some(snap) = out.as_mut() {
                        // 调试用：DECK_DEBUG_CALL=ring 伪装一通来电，方便截图/联调
                        // 调试钩子：DECK_DEBUG_CALL=ring|busy，配 DELAY/UNTIL 秒，用来在没人打电话时自测
                        {
                            let after = std::env::var("DECK_DEBUG_CALL_DELAY")
                                .ok()
                                .and_then(|v| v.parse::<u64>().ok())
                                .unwrap_or(0);
                            let until = std::env::var("DECK_DEBUG_CALL_UNTIL")
                                .ok()
                                .and_then(|v| v.parse::<u64>().ok());
                            let secs = started.elapsed().as_secs();
                            let within = secs >= after && until.map(|u| secs < u).unwrap_or(true);
                            let want = if within {
                                std::env::var("DECK_DEBUG_CALL").ok()
                            } else {
                                None
                            };
                            match want.as_deref() {
                                Some("ring") => {
                                    snap.call.state = 1;
                                    snap.call.number = "138 0013 8000".into();
                                }
                                Some("busy") => {
                                    snap.call.state = 2;
                                    snap.call.number = "138 0013 8000".into();
                                }
                                _ => {
                                    if std::env::var("DECK_DEBUG_CALL").is_ok() {
                                        snap.call.state = 0;
                                        snap.call.number = String::new();
                                    }
                                }
                            }
                        }
                        // 每轮都读当前配置：设置页保存后立即生效，不用重启
                        let (_call_enabled, auto_answer, answer_delay, call_quiet) = {
                            let c = state.cfg.lock().unwrap();
                            (
                                c.call_enabled,
                                c.call_enabled && c.auto_answer,
                                c.answer_delay as i64,
                                c.call_enabled && c.call_quiet,
                            )
                        };
                        match snap.call.state {
                            1 => {
                                if auto_answer {
                                    let since = *ringing_since
                                        .get_or_insert_with(std::time::Instant::now);
                                    let left = answer_delay - since.elapsed().as_secs() as i64;
                                    if left <= 0 {
                                        if let Ok(adb) = state.poll.lock() {
                                            let _ = adb.call_key(79);
                                        }
                                        ringing_since = None;
                                    } else {
                                        snap.call.countdown = left as i32;
                                    }
                                }
                            }
                            2 => {
                                ringing_since = None;
                                if call_quiet && !quiet_on {
                                    if let Ok(adb) = state.poll.lock() {
                                        let _ = adb.set_dnd(true);
                                    }
                                    quiet_on = true;
                                }
                            }
                            _ => {
                                ringing_since = None;
                                if quiet_on {
                                    if let Ok(adb) = state.poll.lock() {
                                        let _ = adb.set_dnd(false);
                                    }
                                    quiet_on = false;
                                }
                            }
                        }
                    }

                    match out {
                        Some(snap) => {
                            misses = 0;
                            eprintln!(
                                "[poll] {} - {} | {:?} | vol={}",
                                snap.now.title, snap.now.artist, snap.now.state, snap.volume
                            );
                            // 来电/通话中：强制把窗口从屏幕边缘拽出来，并顶到最前
                            {
                                let call_enabled = state.cfg.lock().unwrap().call_enabled;
                                let mut g = state.geom.lock().unwrap();
                                let want = snap.call.state != 0 && call_enabled;
                                if g.force_open != want {
                                    g.force_open = want;
                                    eprintln!("[geom] force_open={want}");
                                }
                            }
                            if snap.call.state != 0 {
                                eprintln!(
                                    "[call] state={} num={:?} cd={}",
                                    snap.call.state, snap.call.number, snap.call.countdown
                                );
                            }
                            *state.last.lock().unwrap() = Some(snap.clone());
                            if let Err(e) = handle.emit("snapshot", &snap) {
                                eprintln!("[poll] emit failed: {e}");
                            }
                            // 可选桥接：dumpsys 给不了总时长和封面，这里补一次
                            if snap.now.has_track() {
                                let key = snap.now.key();
                                if key != last_bridge_key {
                                    last_bridge_key = key.clone();
                                    if !bridge_busy.swap(true, std::sync::atomic::Ordering::SeqCst) {
                                        let h = handle.clone();
                                        let st = state.clone();
                                        let busy = bridge_busy.clone();
                                        std::thread::spawn(move || {
                                            let adb_b = { st.poll.lock().unwrap().clone() };
                                            let dex = config::exe_dir().join("bridge").join("classes.dex");
                                            let payload = if adb_b.bridge_push(&dex) {
                                                match adb_b.bridge_query(true) {
                                                    Some((json, art)) => {
                                                        eprintln!(
                                                            "[bridge] ok json={}B art={:?}",
                                                            json.len(),
                                                            art.as_ref().map(|b| b.len())
                                                        );
                                                        use base64::Engine;
                                                        let art_url = art.map(|b| {
                                                            format!(
                                                                "data:image/png;base64,{}",
                                                                base64::engine::general_purpose::STANDARD.encode(b)
                                                            )
                                                        });
                                                        serde_json::json!({ "key": key, "json": json, "art": art_url })
                                                    }
                                                    None => serde_json::json!({ "key": key, "json": null, "art": null }),
                                                }
                                            } else {
                                                eprintln!("[bridge] dex 推送失败：{}", dex.display());
                                                serde_json::json!({ "key": key, "json": null, "art": null })
                                            };
                                            if let Err(e) = h.emit("extra", payload) {
                                                eprintln!("[bridge] emit failed: {e}");
                                            }
                                            busy.store(false, std::sync::atomic::Ordering::SeqCst);
                                        });
                                    }
                                }
                            }
                        }
                        None => {
                            eprintln!("[poll] offline");
                            let _ = handle.emit("offline", ());
                        }
                    }
                    let poll_ms = state.cfg.lock().unwrap().poll_ms;
                    std::thread::sleep(Duration::from_millis(poll_ms));
                }
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            // X 按钮 = 收进托盘；要真退出走托盘菜单或 quit 命令
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
            // 记住窗口位置：拖动停下后节流写盘（缩在屏幕外时不记）
            if let tauri::WindowEvent::Moved(pos) = event {
                if let Some(state) = window.app_handle().try_state::<Arc<AppState>>() {
                    let quiet = state
                        .geom
                        .lock()
                        .map(|g| g.collapsed || g.animating)
                        .unwrap_or(true);
                    if !quiet {
                        static LAST: std::sync::OnceLock<std::sync::Mutex<Option<std::time::Instant>>> =
                            std::sync::OnceLock::new();
                        let m = LAST.get_or_init(|| std::sync::Mutex::new(None));
                        let mut g = m.lock().unwrap();
                        let due = g.map(|t| t.elapsed() >= std::time::Duration::from_millis(1200)).unwrap_or(true);
                        if due {
                            *g = Some(std::time::Instant::now());
                            drop(g);
                            let _ = config::save_position(pos.x, pos.y);
                        }
                    }
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            snapshot,
            device_status,
            devices_list,
            call_action,
            hide_window,
            hover,
            dispatch,
            set_volume,
            toggle_like,
            connect,
            devices,
            reconnect,
            get_config,
            save_config,
            resize_for,
            fit_height,
            discover,
            cover,
            set_cover,
            clear_cover,
            client_error,
            quit
        ])
        .run(tauri::generate_context!())
        .expect("error while running AndroidMusicDeck");
}
