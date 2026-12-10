import { memo } from "react";
import type { Snapshot } from "../types";
import AlbumArt from "./AlbumArt";
import ProgressBar from "./ProgressBar";
import VolumeControl from "./VolumeControl";

interface Props {
  snap: Snapshot;
  online: boolean;
  cover: string | null;
  onAction: (action: string) => void;
  onVolume: (v: number) => void;
  onSettings: () => void;
}

const fmt = (ms: number) => {
  if (!ms || ms < 0) return "";
  const total = Math.round(ms / 1000);
  const m = Math.floor(total / 60);
  const s = total % 60;
  return `${m}:${String(s).padStart(2, "0")}`;
};

function Player({ snap, online, cover, onAction, onVolume, onSettings }: Props) {
  const { now } = snap;
  const hasTrack = Boolean(now.title);

  const title = hasTrack ? now.title : online ? "手机没有在播放" : "未连接";
  const artist = hasTrack ? now.artist : online ? "在手机上按一下播放，这里会跟上" : "检查无线调试是否还连着";

  const bits: string[] = [];
  if (now.app) bits.push(now.app);
  if (now.album && now.album !== now.title) bits.push(now.album);
  const pos = fmt(now.position_ms);
  if (pos) bits.push(pos);

  return (
    <div className={`shell ${online ? "" : "is-offline"}`}>
      {/* 拖动靠 Tauri 原生的 data-tauri-drag-region：
          走 webview 内的注入脚本，不进 Rust 命令、不触发模态移动循环，
          之前用它时既不卡死也能拖。 */}
      <div className="card" data-tauri-drag-region>
        <div className="row" data-tauri-drag-region>
          <AlbumArt src={cover} playing={now.playing} pulse={0.5} />
          <div className="text" data-tauri-drag-region>
            <div className="title" data-tauri-drag-region>{title}</div>
            <div className="artist" data-tauri-drag-region>{artist}</div>
            <div className="meta" data-tauri-drag-region>{bits.join(" · ")}</div>
          </div>
          <div className="corner">
            <span
              className={`dot ${now.playing ? "dot-playing" : ""}`}
              title={now.state}
            />
            <button className="gear" onClick={onSettings} aria-label="设置" title="设置">
              <svg viewBox="0 0 24 24" width="12" height="12" aria-hidden>
                <path
                  fill="currentColor"
                  d="M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8zm9 4c0-.4 0-.8-.1-1.2l2-1.6-2-3.4-2.4 1a8 8 0 0 0-2-1.2L16 3H8l-.5 2.6a8 8 0 0 0-2 1.2l-2.4-1-2 3.4 2 1.6a8.6 8.6 0 0 0 0 2.4l-2 1.6 2 3.4 2.4-1a8 8 0 0 0 2 1.2L8 21h8l.5-2.6a8 8 0 0 0 2-1.2l2.4 1 2-3.4-2-1.6c.1-.4.1-.8.1-1.2z"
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

          <VolumeControl value={snap.volume} max={snap.volume_max} onChange={onVolume} />
        </div>

        <ProgressBar position={now.position_ms} duration={snap.duration_ms ?? 0} />
      </div>
    </div>
  );
}

export default memo(Player);
