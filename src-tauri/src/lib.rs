//! Tauri 外壳：把 media-core 的 ADB 能力暴露成命令，并定时把状态推给前端。
//!
//! 关键约定：**所有命令都是 `async` + `spawn_blocking`**。
//! Tauri v2 里同步命令跑在主线程上，而一次 adb 往返要 150~600ms，
//! 放主线程上就是「点一下卡一下、拖动卡死」。异步命令丢到线程池，UI 线程永不阻塞。
//!
//! 另外把 adb 句柄拆成两个：`adb` 给控制用、`poll` 给轮询线程用，
//! 两者各自一把锁，点击不必等轮询跑完。

mod config;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use config::Config;
use media_core::{guess_adb, Adb, Snapshot};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager};

/// 单实例闸门：第一个进程占住这个端口，后续进程把「显示」信号发过来就退出。
const INSTANCE_PORT: u16 = 47654;

struct AppState {
    /// 控制通道（按键、音量、连接）
    adb: Mutex<Adb>,
    /// 轮询通道，独占一把锁，避免点击被一轮轮的快照堵住
    poll: Mutex<Adb>,
    /// 最近一次成功快照
    last: Mutex<Option<Snapshot>>,
    /// 启动时读到的配置（只读）
    cfg: Config,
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
        let mut adb = st.adb.lock().unwrap();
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

/// 封面 + 时长：只补 dumpsys 里没有的东西，失败就返回 None，UI 自己退化。
#[tauri::command]
async fn artwork(title: String, artist: String) -> Result<Option<media_core::Artwork>, String> {
    blocking(move || {
        let r = media_core::artwork::lookup(&title, &artist);
        eprintln!(
            "[art] {} / {} -> dur={:?} cover_len={:?}",
            title,
            artist,
            r.as_ref().map(|a| a.duration_ms),
            r.as_ref().and_then(|a| a.cover.as_ref().map(|c| c.len()))
        );
        r
    })
    .await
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
    ini: String,
}

#[tauri::command]
fn get_config(state: tauri::State<'_, Arc<AppState>>) -> CfgView {
    let cfg = &state.cfg;
    CfgView {
        serial: state.adb.lock().unwrap().serial.clone(),
        adb: cfg.adb.clone(),
        discover: cfg.discover,
        poll_ms: cfg.poll_ms,
        always_on_top: cfg.always_on_top,
        ini: config::ini_path().display().to_string(),
    }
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
) -> Result<String, String> {
    let old = state.cfg.clone();
    let cfg = Config {
        adb: adb.unwrap_or(old.adb),
        serial: serial.clone(),
        discover: discover.unwrap_or(old.discover),
        poll_ms: poll_ms.unwrap_or(old.poll_ms).clamp(120, 10_000),
        always_on_top: always_on_top.unwrap_or(old.always_on_top),
    };
    let path = config::save(&cfg).map_err(|e| e.to_string())?;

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
    let recon = MenuItem::with_id(app, "reconnect", "重新连接手机", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &prev, &toggle, &next, &recon, &quit_item])?;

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
                "[cfg] adb={} serial={:?} discover={} poll={}ms",
                exe.display(),
                cfg.serial,
                cfg.discover,
                cfg.poll_ms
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
                cfg: cfg.clone(),
            });
            app.manage(state.clone());

            if let Some(w) = app.get_webview_window("main") {
                let _ = w.set_always_on_top(cfg.always_on_top);
            }

            build_tray(app.handle())?;
            eprintln!("[app] 托盘已建立");

            // 状态轮询线程（在自己的线程里，不碰 UI 线程）
            let handle = app.handle().clone();
            let poll_ms = cfg.poll_ms;
            let discover = cfg.discover;
            std::thread::spawn(move || {
                let mut misses = 0u32;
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

                    match out {
                        Some(snap) => {
                            misses = 0;
                            eprintln!(
                                "[poll] {} - {} | {:?} | vol={}",
                                snap.now.title, snap.now.artist, snap.now.state, snap.volume
                            );
                            *state.last.lock().unwrap() = Some(snap.clone());
                            if let Err(e) = handle.emit("snapshot", &snap) {
                                eprintln!("[poll] emit failed: {e}");
                            }
                        }
                        None => {
                            eprintln!("[poll] offline");
                            let _ = handle.emit("offline", ());
                        }
                    }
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
        })
        .invoke_handler(tauri::generate_handler![
            snapshot,
            dispatch,
            set_volume,
            connect,
            devices,
            reconnect,
            get_config,
            save_config,
            discover,
            artwork,
            client_error,
            quit
        ])
        .run(tauri::generate_context!())
        .expect("error while running AndroidMusicDeck");
}
