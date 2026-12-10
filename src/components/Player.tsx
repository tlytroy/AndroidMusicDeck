import { memo } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { DeviceStatus, Snapshot } from "../types";
import { codecLine, routeFull, routeName } from "../types";
import VolumeControl from "./VolumeControl";

interface Props {
  snap: Snapshot;
  /** 贴边状态：贴在哪个方向、是否已缩起来 */
  dock: { edge: string | null; collapsed: boolean };
  device: DeviceStatus;
  online: boolean;
  hint: string;
  onAction: (action: string) => void;
  onVolume: (v: number) => void;
}

const fmt = (ms: number) => {
  if (!ms || ms < 0) return "";
  const total = Math.round(ms / 1000);
  const m = Math.floor(total / 60);
  const s = total % 60;
  return `${m}:${String(s).padStart(2, "0")}`;
};

function Player({ snap, dock, device, online, hint, onAction, onVolume }: Props) {
  const { now } = snap;
  const hasTrack = Boolean(now.title);

  const codecLabel = codecLine(device);
  const title = hasTrack ? now.title : online ? "手机没有在播放" : "未连接";
  const artist = hasTrack ? now.artist : online ? "在手机上按一下播放，这里会跟上" : "检查无线调试是否还连着";


  const bits: string[] = [];
  if (now.app) bits.push(now.app);
  const where = routeName(device);
  if (where && where !== "—") bits.push(where);
  const pos = fmt(now.position_ms);
  if (pos) bits.push(pos);

  return (
    <div className={`shell ${online ? "" : "is-offline"}`}>
      {/* 拖动靠 Tauri 原生的 data-tauri-drag-region：
          走 webview 内的注入脚本，不进 Rust 命令、不触发模态移动循环，
          之前用它时既不卡死也能拖。 */}
      <div className="card" data-tauri-drag-region>
        <div className="row" data-tauri-drag-region>
          <div className="text" data-tauri-drag-region>
            <div className="title" data-tauri-drag-region>{title}</div>
            <div className="artist" data-tauri-drag-region>{artist}</div>
            {now.album && now.album !== now.title && (
              <div className="album" data-tauri-drag-region title={now.album}>
                {now.album}
              </div>
            )}
            <div className="meta" data-tauri-drag-region title={routeFull(device)}>
              {bits.join(" · ")}
            </div>
          </div>
          <div className="corner">
            {device.battery.level != null && (
              <span
                className="bat"
                title={[
                  `电量 ${device.battery.level}%`,
                  device.battery.charging ? "充电中" : "未充电",
                  device.battery.temp_c != null ? `${device.battery.temp_c.toFixed(1)} ℃` : "",
                ]
                  .filter(Boolean)
                  .join(" · ")}
              >
                <svg className="bat-icon" viewBox="0 0 20 12" width="15" height="9" aria-hidden>
                  <rect x="0.6" y="0.6" width="16" height="10.8" rx="2.6" fill="none" stroke="currentColor" strokeWidth="1.1" opacity="0.55" />
                  <rect x="17.4" y="4" width="2" height="4" rx="1" fill="currentColor" opacity="0.45" />
                  <rect
                    x="2.2"
                    y="2.2"
                    width={Math.max(0.5, 12.8 * ((device.battery.level ?? 0) / 100))}
                    height="7.6"
                    rx="1.6"
                    fill="currentColor"
                    opacity={device.battery.charging ? 0.95 : 0.7}
                  />
                </svg>
                {device.battery.charging && <i className="bat-bolt" aria-hidden>⚡</i>}
                {device.battery.level}%
              </span>
            )}

            {/* 窗口没有标题栏，这是唯一的"关闭"：收进托盘，程序继续在后台跑 */}
            <button
              className="close"
              onClick={() => invoke("hide_window")}
              aria-label="隐藏到托盘"
              title="隐藏到托盘（从托盘图标可以再打开）"
            >
              <svg viewBox="0 0 18 18" width="18" height="18" aria-hidden>
                <path
                  d="M6 6l6 6M12 6l-6 6"
                  stroke="currentColor"
                  strokeWidth="1.5"
                  strokeLinecap="round"
                  fill="none"
                />
              </svg>
            </button>
          </div>
        </div>

        <div className="controls">
          <button className="btn" onClick={() => onAction("previous")} aria-label="上一首">
            <svg viewBox="0 0 24 24" width="17" height="17" aria-hidden>
              <path fill="currentColor" d="M7 6h2v12H7V6zm3 6l9 6V6l-9 6z" />
            </svg>
          </button>

          <button
            className="btn btn-primary"
            onClick={() => onAction("play-pause")}
            aria-label={now.playing ? "暂停" : "播放"}
          >
            {now.playing ? (
              <svg viewBox="0 0 24 24" width="17" height="17" aria-hidden>
                <path fill="currentColor" d="M7 5h4v14H7V5zm6 0h4v14h-4V5z" />
              </svg>
            ) : (
              <svg viewBox="0 0 24 24" width="17" height="17" aria-hidden>
                <path fill="currentColor" d="M8 5l12 7-12 7V5z" />
              </svg>
            )}
          </button>

          <button className="btn" onClick={() => onAction("next")} aria-label="下一首">
            <svg viewBox="0 0 24 24" width="17" height="17" aria-hidden>
              <path fill="currentColor" d="M15 6h2v12h-2V6zM5 6l9 6-9 6V6z" />
            </svg>
          </button>

          <div className="gap" />

          {codecLabel && (
            <span className="route" title={routeFull(device)}>
              {codecLabel}
            </span>
          )}

          <VolumeControl value={snap.volume} max={snap.volume_max} onChange={onVolume} />
        </div>

        {/* 缩到屏幕外时，露出来的那条边画一根把手，让用户知道这里能拉回来 */}
        {dock.collapsed && dock.edge && (
          <span className="handle" data-dock={dock.edge} aria-hidden />
        )}
      </div>
      {hint && <div className="hint">{hint}</div>}
    </div>
  );
}

export default memo(Player);
