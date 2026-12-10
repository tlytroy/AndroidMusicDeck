//! Tauri 外壳：把 media-core 的 ADB 能力暴露成命令，并定时把状态推给前端。
//!
//! 关键约定：**所有命令都是 `async` + `spawn_blocking`**。
//! Tauri v2 里同步命令跑在主线程上，而一次 adb 往返要 150~600ms，
//! 放主线程上就是「点一下卡一下、拖动卡死」。异步命令丢到线程池，UI 线程永不阻塞。
//!
//! 另外把 adb 句柄拆成两个：`adb` 给控制用、`poll` 给轮询线程用，
//! 两者各自一把锁，点击不必等轮询跑完。

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use media_core::{guess_adb, Adb, Snapshot};
use serde::{Deserialize, Serialize};
use tauri::{Emitter, Manager};

#[derive(Debug, Default, Serialize, Deserialize)]
struct Config {
    /// 无线调试地址，如 192.168.1.5:5555
    serial: String,
    /// 可选：自定义 adb 路径
    adb: Option<String>,
}

fn config_path(app: &tauri::AppHandle) -> PathBuf {
    app.path()
        .app_config_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("config.json")
}

fn load_config(app: &tauri::AppHandle) -> Config {
    std::fs::read_to_string(config_path(app))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_config(app: &tauri::AppHandle, cfg: &Config) {
    let path = config_path(app);
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(s) = serde_json::to_string_pretty(cfg) {
        let _ = std::fs::write(path, s);
    }
}

struct AppState {
    /// 控制通道（按键、音量、连接）
    adb: Mutex<Adb>,
    /// 轮询通道，独占一把锁，避免点击被 500ms 一轮的快照堵住
    poll: Mutex<Adb>,
    /// 最近一次成功快照
    last: Mutex<Option<Snapshot>>,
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
    app: tauri::AppHandle,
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
    let mut cfg = load_config(&app);
    cfg.serial = serial;
    save_config(&app, &cfg);

    let st = state.inner().clone();
    blocking(move || st.adb.lock().unwrap().ensure()).await
}

#[tauri::command]
async fn devices(state: tauri::State<'_, Arc<AppState>>) -> Result<Vec<String>, String> {
    let st = state.inner().clone();
    blocking(move || st.adb.lock().unwrap().devices()).await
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

#[tauri::command]
fn quit(window: tauri::Window) {
    let _ = window.close();
}

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let cfg = load_config(app.handle());

            let exe = cfg
                .adb
                .map(PathBuf::from)
                .unwrap_or_else(guess_adb);

            let mut adb = Adb::new(exe.clone(), cfg.serial.clone());
            if adb.serial.is_empty() {
                // 没配就从在线设备里挑一个
                adb.serial = adb.devices().into_iter().next().unwrap_or_default();
            }
            // 轮询用独立句柄：同一个 serial，不同的进程调用，互不抢锁
            let poll_adb = Adb::new(exe, adb.serial.clone());

            let state = Arc::new(AppState {
                adb: Mutex::new(adb),
                poll: Mutex::new(poll_adb),
                last: Mutex::new(None),
            });
            app.manage(state.clone());

            // 状态轮询线程（在自己的线程里，不碰 UI 线程）
            let handle = app.handle().clone();
            std::thread::spawn(move || loop {
                // 单次快照出错、甚至 panic，都不许把整条轮询线程带走
                let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    let mut adb = state.poll.lock().unwrap();
                    if adb.ensure() {
                        adb.snapshot().ok()
                    } else {
                        None
                    }
                }))
                .ok()
                .flatten();

                match out {
                    Some(snap) => {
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
                std::thread::sleep(Duration::from_millis(500));
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            snapshot,
            dispatch,
            set_volume,
            connect,
            devices,
            artwork,
            client_error,
            quit
        ])
        .run(tauri::generate_context!())
        .expect("error while running PhoneDeck");
}
