//! 真机验证：取一次设备状态并打印。
//!
//! `cargo run -p media-core --example device -- 192.168.1.5:5555`

use media_core::device::split_snapshot;
use media_core::{guess_adb, Adb};

fn main() {
    let serial = std::env::args().nth(1).unwrap_or_default();
    let adb = Adb::new(guess_adb(), serial);
    let t0 = std::time::Instant::now();
    let raw = adb
        .device_snapshot(true, true, true, true)
        .expect("device_snapshot failed");
    let ms = t0.elapsed().as_millis();
    let (st, fresh) = split_snapshot(&raw);
    println!("--- {ms} ms / {} 字节 ---", raw.len());
    println!("fresh: bat={} route={} wifi={}", fresh.battery, fresh.route, fresh.wifi);
    println!("{}", serde_json::to_string_pretty(&st).unwrap());
}
