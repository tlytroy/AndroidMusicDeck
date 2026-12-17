//! 开机自启：不引第三方 crate，直接写系统原生位置。
//!
//! - Windows：HKCU\Software\Microsoft\Windows\CurrentVersion\Run 里放一个 REG_SZ，
//!   值是 `"exe 路径" --hidden`。只用 HKCU，不需要管理员权限。
//! - Linux：写 `~/.config/autostart/androidmusicdeck.desktop`（XDG 规范）
//! - macOS：还没环境验证，`apply` 直接返回 Ok，等有 Mac 再补 LaunchAgent。

const NAME: &str = "AndroidMusicDeck";

#[cfg(windows)]
fn quiet(exe: &str) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    let mut cmd = std::process::Command::new(exe);
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    cmd
}

/// 打开/关闭开机自启。返回 Err 时把原因原样给前端展示。
pub fn apply(enabled: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        win_apply(enabled)
    }
    #[cfg(target_os = "linux")]
    {
        linux_apply(enabled)
    }
    #[cfg(all(not(windows), not(target_os = "linux")))]
    {
        let _ = enabled;
        Ok(())
    }
}

/// 当前是否已经设了自启（不读配置，只查系统实际状态）
pub fn is_enabled() -> bool {
    #[cfg(windows)]
    {
        quiet("reg")
            .args([
                "query",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                "/v",
                NAME,
            ])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }
    #[cfg(target_os = "linux")]
    {
        linux_desktop_path().map(|p| p.exists()).unwrap_or(false)
    }
    #[cfg(all(not(windows), not(target_os = "linux")))]
    {
        false
    }
}

#[cfg(windows)]
fn command_line() -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    Ok(format!("\"{}\" --hidden", exe.display()))
}

#[cfg(windows)]
fn win_apply(enabled: bool) -> Result<(), String> {
    if enabled {
        let value = command_line()?;
        let out = quiet("reg")
            .args([
                "add",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                "/v",
                NAME,
                "/t",
                "REG_SZ",
                "/d",
                &value,
                "/f",
            ])
            .output()
            .map_err(|e| format!("调用 reg 失败：{e}"))?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
        }
    } else {
        // 不存在算成功：删一个本来就没有的值不该报错
        let _ = quiet("reg")
            .args([
                "delete",
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                "/v",
                NAME,
                "/f",
            ])
            .output();
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn linux_desktop_path() -> Option<std::path::PathBuf> {
    let home = std::env::var_os("HOME")?;
    Some(
        std::path::PathBuf::from(home)
            .join(".config/autostart")
            .join("androidmusicdeck.desktop"),
    )
}

#[cfg(target_os = "linux")]
fn linux_apply(enabled: bool) -> Result<(), String> {
    let path = linux_desktop_path().ok_or_else(|| "读不到 HOME".to_string())?;
    if !enabled {
        if path.exists() {
            std::fs::remove_file(&path).map_err(|e| e.to_string())?;
        }
        return Ok(());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let body = format!(
        "[Desktop Entry]\nType=Application\nName=AndroidMusicDeck\nComment=控制手机上的音乐\nExec=\"{}\" --hidden\nTerminal=false\nX-GNOME-Autostart-enabled=true\n",
        exe.display()
    );
    std::fs::write(&path, body).map_err(|e| e.to_string())
}
