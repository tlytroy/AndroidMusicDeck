//! P0/P1 验证工具：对着真机跑一遍，把后端要用的字段全部打出来。
//!
//! 用法：
//!   probe once                      # 取一次，人读
//!   probe once --json               # 取一次，机读
//!   probe once --serial 192.168.1.5:5555
//!   probe watch --interval 1000     # 持续输出
//!   probe dispatch next             # 顺带测一次传输控制

use std::time::Duration;

use media_core::{guess_adb, Adb, Snapshot};

fn help() -> ! {
    eprintln!(
        "用法:\n  probe once [--json] [--serial ADDR] [--dispatch ACTION]\n  probe watch [--interval MS] [--serial ADDR]\n  probe devices"
    );
    std::process::exit(2);
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        help();
    }
    let json = args.iter().any(|a| a == "--json");
    let interval = take_flag(&mut args, "--interval").unwrap_or_else(|| "1000".into());
    let cmd = args.remove(0);
    let dispatch = take_flag(&mut args, "--dispatch");

    let mut adb = Adb::new(guess_adb(), String::new());

    if cmd == "devices" {
        for d in adb.devices() {
            println!("{d}");
        }
        return;
    }

    adb.serial = take_flag(&mut args, "--serial").unwrap_or_else(|| {
        adb.devices().into_iter().next().unwrap_or_default()
    });
    if adb.serial.is_empty() {
        eprintln!("没有在线设备：先 adb connect <IP:PORT>");
        std::process::exit(2);
    }
    println!("# adb = {}", adb.exe.display());
    println!("# serial = {}", adb.serial);

    if let Some(action) = dispatch {
        adb.dispatch(&action).ok();
        std::thread::sleep(Duration::from_millis(700));
    }

    match cmd.as_str() {
        "once" => match snap(&adb) {
            Some(s) => print_snapshot(&s, json),
            None => std::process::exit(1),
        },
        "watch" => {
            let ms: u64 = interval.parse().unwrap_or(1000);
            loop {
                if let Some(s) = snap(&adb) {
                    print_snapshot(&s, json);
                    if !json {
                        let clear = "\x1b[1A\x1b[2K".repeat(11);
                        print!("{clear}");
                    }
                }
                std::thread::sleep(Duration::from_millis(ms));
            }
        }
        _ => help(),
    }
}

fn take_flag(args: &mut Vec<String>, name: &str) -> Option<String> {
    let pos = args.iter().position(|a| a == name)?;
    if pos + 1 >= args.len() {
        args.remove(pos);
        return None;
    }
    let val = args.remove(pos + 1);
    args.remove(pos);
    Some(val)
}

fn snap(adb: &Adb) -> Option<Snapshot> {
    let t0 = std::time::Instant::now();
    match adb.snapshot() {
        Ok(s) => {
            eprintln!("# 单次快照 {} ms", t0.elapsed().as_millis());
            Some(s)
        }
        Err(e) => {
            eprintln!("snapshot 失败: {e}");
            None
        }
    }
}

fn print_snapshot(s: &Snapshot, json: bool) {
    if json {
        println!("{}", serde_json::to_string_pretty(s).unwrap());
        return;
    }
    println!("package    {}", s.now.package);
    println!("app        {}", s.now.app);
    println!("title      {}", s.now.title);
    println!("artist     {}", s.now.artist);
    println!("album      {:?}", s.now.album);
    println!("state      {} (playing={})", s.now.state, s.now.playing);
    println!(
        "position   {} ms → {} ms (换算到现在)",
        s.now.position_ms,
        s.now.live_position_ms(s.uptime_ms)
    );
    println!("volume     {}/{}", s.volume, s.volume_max);
    println!("uptime     {} ms", s.uptime_ms);
    println!("key        {}", s.now.key());
}
