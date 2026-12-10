pub mod adb;
pub mod device;
pub mod parse;

pub use adb::Adb;
pub use device::{Battery, DeviceStatus, Fresh, Plug, Route, RouteKind, Wifi};
pub use parse::{parse_media, parse_snapshot, parse_volume, smart_decode, NowPlaying, Snapshot};

/// 常见 adb 位置猜测（Windows / Linux / macOS）。
pub fn guess_adb() -> std::path::PathBuf {
    let cands = [
        r"D:\platform-tools\adb.exe",
        r"C:\platform-tools\adb.exe",
        r"C:\Android\platform-tools\adb.exe",
        // 在 WSL 里跑时直接调 Windows 的 adb（interop）
        "/mnt/d/platform-tools/adb.exe",
        "/mnt/c/platform-tools/adb.exe",
        "/usr/bin/adb",
        "/usr/local/bin/adb",
        "/opt/homebrew/bin/adb",
    ];
    for c in cands {
        let p = std::path::Path::new(c);
        if p.exists() {
            return p.to_path_buf();
        }
    }
    std::path::PathBuf::from("adb")
}
