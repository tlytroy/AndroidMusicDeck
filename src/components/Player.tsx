import {
  memo,
  useEffect,
  useRef,
  useState,
  type KeyboardEvent as ReactKeyboardEvent,
  type PointerEvent as ReactPointerEvent,
} from "react";
import { invoke } from "@tauri-apps/api/core";
import type { DeviceStatus, ExtraInfo, Snapshot } from "../types";
import { codecLine, routeFull, routeName } from "../types";
import VolumeControl from "./VolumeControl";
import AlbumArt from "./AlbumArt";
import { t } from "../i18n";
import { DEFAULT_ACCENT, applyAccent, extractAccent } from "../color";

interface Props {
  snap: Snapshot;
  /** 贴边状态：贴在哪个方向、是否已缩起来 */
  dock: { edge: string | null; collapsed: boolean };
  device: DeviceStatus;
  online: boolean;
  hint: string;
  onAction: (action: string) => void;
  onVolume: (v: number) => void;
  /** 设置里开了「显示接听/拒接」才会弹来电面板 */
  callEnabled: boolean;
  /** 桥接补回来的总时长 + 封面（按曲目 key 对齐，可能为 null） */
  extra: ExtraInfo | null;
  /** 主题色：cover = 跟封面主色；#rrggbb = 用户指定 */
  accent: string;
}

const fmt = (ms: number) => {
  if (!ms || ms < 0) return "";
  const total = Math.round(ms / 1000);
  const m = Math.floor(total / 60);
  const s = total % 60;
  return `${m}:${String(s).padStart(2, "0")}`;
};

function Player({ snap, dock, device, online, hint, onAction, onVolume, callEnabled, extra, accent }: Props) {
  const { now } = snap;

  // 桥接程序的曲目 key（和 Rust 侧一致），对上了才用它的时长和封面
  const trackKey = `${now.package}\u0001${now.title}\u0001${now.artist}`;
  const matched = extra && extra.key === trackKey ? extra : null;
  const cover = matched?.art ?? null;
  const duration = matched?.duration ?? 0;

  // 主题色：封面主色（取不到就用默认粉）或用户自定义
  useEffect(() => {
    let alive = true;
    if (accent && accent !== "cover") {
      applyAccent(accent);
      return;
    }
    if (!cover) {
      applyAccent(DEFAULT_ACCENT);
      return;
    }
    extractAccent(cover).then((c) => {
      if (alive) applyAccent(c);
    });
    return () => {
      alive = false;
    };
  }, [accent, cover]);
  // 只有真的在播时才用 uptime 往前推；暂停/停止就停在它上报的位置
  const lived =
    now.position_ms +
    (now.playing ? Math.max(0, snap.uptime_ms - now.updated_ms) * (now.speed || 1) : 0);
  const hasTrack = Boolean(now.title);
  const inCall = callEnabled && (snap.call?.state ?? 0) > 0;
  const seekSupported = hasTrack && duration > 0 && online && matched !== null && !inCall;
  const clampPos = (ms: number) => Math.min(duration, Math.max(0, ms));
  const realPos = duration > 0 ? clampPos(lived) : Math.max(0, lived);

  // ===== 喜欢（目前只有网易云有可靠信号：liked 为 boolean 时才显示爱心） =====
  const [likePending, setLikePending] = useState<{ key: string; target: boolean } | null>(null);
  const [likeInFlight, setLikeInFlight] = useState(false);
  const likeToken = useRef<{ key: string; target: boolean } | null>(null);
  // 换歌就把未确认的乐观状态清掉
  useEffect(() => {
    setLikePending(null);
    setLikeInFlight(false);
    likeToken.current = null;
  }, [trackKey]);
  // 快照确认了新状态，乐观层可以退场
  useEffect(() => {
    if (likePending && now.liked === likePending.target) setLikePending(null);
  }, [now.liked, likePending]);
  const likedShown = likePending ? likePending.target : now.liked;
  const showLike = hasTrack && typeof likedShown === "boolean";
  const likeLocked = likeInFlight || likePending !== null;
  const onToggleLike = async () => {
    if (!showLike || likeLocked || typeof now.liked !== "boolean") return;
    const target = !likedShown;
    const token = { key: trackKey, target };
    likeToken.current = token;
    setLikePending(token);
    setLikeInFlight(true);
    try {
      await invoke<string>("toggle_like");
      // 网易云处理动作是异步的：给快照一点时间；超时还没变就回到真实状态
      window.setTimeout(() => {
        setLikePending((p) => (p === token ? null : p));
      }, 3500);
    } catch (e) {
      if (likeToken.current === token) {
        setLikePending(null);
        setLikeInFlight(false);
      }
      void invoke("client_error", { msg: `like failed: ${String(e)}` }).catch(() => {});
    } finally {
      if (likeToken.current === token) {
        likeToken.current = null;
        setLikeInFlight(false);
      }
    }
  };

  // ===== 进度条拖动：本地预览 + 松手只发一次 seek；快照确认前保留乐观位置 =====
  const barRef = useRef<HTMLDivElement | null>(null);
  const seekSeq = useRef(0);
  const seekBusyRef = useRef(false);
  const [dragMs, setDragMs] = useState<number | null>(null);
  const [seekPending, setSeekPending] = useState<{
    key: string;
    target: number;
    at: number;
  } | null>(null);

  // 换歌：清掉上一首的拖动/乐观定位
  useEffect(() => {
    seekSeq.current += 1;
    seekBusyRef.current = false;
    setDragMs(null);
    setSeekPending(null);
  }, [trackKey]);

  let shownPos = realPos;
  if (dragMs !== null && duration > 0) {
    shownPos = clampPos(dragMs);
  } else if (seekPending && seekPending.key === trackKey && duration > 0) {
    const extraMs = now.playing
      ? Math.max(0, performance.now() - seekPending.at) * (now.speed || 1)
      : 0;
    shownPos = clampPos(seekPending.target + extraMs);
  }
  const position = shownPos;
  const pct = duration > 0 ? Math.min(100, Math.max(0, (position / duration) * 100)) : 0;
  const dragging = dragMs !== null;

  // 新快照和乐观位置对上了就退场；一直对不上，5 秒后回到真实位置
  useEffect(() => {
    if (!seekPending) return;
    if (seekPending.key !== trackKey || duration <= 0) {
      setSeekPending(null);
      return;
    }
    const predicted = Math.min(
      duration,
      Math.max(
        0,
        seekPending.target +
          (now.playing ? Math.max(0, performance.now() - seekPending.at) * (now.speed || 1) : 0),
      ),
    );
    if (Math.abs(lived - predicted) <= 1500) {
      setSeekPending(null);
      return;
    }
    const timer = window.setTimeout(() => {
      setSeekPending((p) => (p === seekPending ? null : p));
    }, 5000);
    return () => window.clearTimeout(timer);
  }, [snap, seekPending, trackKey, duration, lived, now.playing, now.speed]);

  const runSeek = async (ms: number) => {
    if (!seekSupported || seekBusyRef.current) return;
    const target = Math.round(clampPos(ms));
    const seq = ++seekSeq.current;
    seekBusyRef.current = true;
    setSeekPending({ key: trackKey, target, at: performance.now() });
    try {
      await invoke<string>("seek", { position: target });
    } catch (e) {
      if (seq === seekSeq.current) {
        setSeekPending(null);
        void invoke("client_error", { msg: `seek failed: ${String(e)}` }).catch(() => {});
      }
    } finally {
      if (seq === seekSeq.current) seekBusyRef.current = false;
    }
  };

  const msFromX = (clientX: number) => {
    const el = barRef.current;
    if (!el || duration <= 0) return 0;
    const r = el.getBoundingClientRect();
    const ratio = Math.min(1, Math.max(0, (clientX - r.left) / Math.max(1, r.width)));
    return Math.round(ratio * duration);
  };
  const onBarDown = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (!seekSupported || seekBusyRef.current || e.button !== 0) return;
    e.preventDefault();
    e.stopPropagation();
    try {
      e.currentTarget.setPointerCapture(e.pointerId);
    } catch {
      /* 指针已释放等情况忽略，后续 move/up 仍可工作 */
    }
    setDragMs(msFromX(e.clientX));
  };
  const onBarMove = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (dragMs === null) return;
    e.preventDefault();
    e.stopPropagation();
    setDragMs(msFromX(e.clientX));
  };
  const onBarUp = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (dragMs === null) return;
    e.preventDefault();
    e.stopPropagation();
    const finalMs = msFromX(e.clientX);
    try {
      e.currentTarget.releasePointerCapture(e.pointerId);
    } catch {
      /* 同上 */
    }
    setDragMs(null);
    void runSeek(finalMs);
  };
  const onBarCancel = () => {
    if (dragMs !== null) setDragMs(null);
  };
  const onBarKey = (e: ReactKeyboardEvent<HTMLDivElement>) => {
    if (!seekSupported || seekBusyRef.current) return;
    const step = e.shiftKey ? 30000 : 5000;
    if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
      e.preventDefault();
      void runSeek(shownPos + (e.key === "ArrowRight" ? step : -step));
    } else if (e.key === "Home") {
      e.preventDefault();
      void runSeek(0);
    } else if (e.key === "End") {
      e.preventDefault();
      void runSeek(duration);
    }
  };

  const codecLabel = codecLine(device);
  const title = hasTrack ? now.title : online ? t("player.nothing") : t("player.offline");
  const artist = hasTrack
    ? now.artist
    : online
      ? t("player.hint.play")
      : t("player.hint.reconnect");


  const bits: string[] = [];
  if (now.app) bits.push(now.app);
  const where = routeName(device);
  if (where && where !== "—") bits.push(where);


  const ringing = callEnabled && (snap.call?.state ?? 0) === 1;
  const [shake, setShake] = useState(false);
  useEffect(() => {
    if (!ringing) {
      setShake(false);
      return;
    }
    setShake(true);
    const id = window.setTimeout(() => setShake(false), 620);
    return () => window.clearTimeout(id);
  }, [ringing]);

  return (
    <div className={`shell ${online ? "" : "is-offline"}`}>
      {/* 拖动靠 Tauri 原生的 data-tauri-drag-region：
          走 webview 内的注入脚本，不进 Rust 命令、不触发模态移动循环，
          之前用它时既不卡死也能拖。 */}
      <div
        className={`card ${ringing ? "is-ringing" : ""} ${ringing && shake ? "is-shake" : ""}`}
        data-tauri-drag-region
      >
        {/* 整张卡片铺一块模糊封面，再盖一层自上而下的黑色渐变，保证文字压得住 */}
        {cover && (
          <div className="backdrop" aria-hidden>
            <img src={cover} alt="" draggable={false} />
            <span className="backdrop-veil" />
          </div>
        )}
        {callEnabled && (snap.call?.state ?? 0) > 0 && (
          <div className={`call ${snap.call.state === 1 ? "is-ringing" : "is-busy"}`}>
            <div className="call-info">
              <span className="call-what">
                {snap.call.state === 1 ? t("call.incoming") : t("call.inCall")}
              </span>
              <span className="call-who">{snap.call.number || t("call.unknown")}</span>
              {snap.call.countdown >= 0 && (
                <span className="call-cd">{t("call.autoIn", { n: snap.call.countdown })}</span>
              )}
            </div>
            <div className="call-acts">
              {snap.call.state === 1 && (
                <button
                  className="ca is-accept"
                  title={t("call.accept")}
                  aria-label={t("call.accept")}
                  onClick={() => invoke("call_action", { action: "accept" })}
                >
                  <svg viewBox="0 0 24 24" width="20" height="20" fill="none"
                       stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                    <path d="M22 16.9v3a2 2 0 0 1-2.2 2 19.8 19.8 0 0 1-8.6-3.1 19.5 19.5 0 0 1-6-6A19.8 19.8 0 0 1 2.1 4.2 2 2 0 0 1 4.1 2h3a2 2 0 0 1 2 1.7c.1.9.3 1.8.6 2.6a2 2 0 0 1-.5 2.1L8 9.6a16 16 0 0 0 6 6l1.2-1.2a2 2 0 0 1 2.1-.5c.8.3 1.7.5 2.6.6a2 2 0 0 1 1.7 2Z" />
                  </svg>
                </button>
              )}
              <button
                className="ca is-end"
                title={t("call.end")}
                aria-label={t("call.end")}
                onClick={() => invoke("call_action", { action: "end" })}
              >
                <svg viewBox="0 0 24 24" width="20" height="20" fill="none"
                     stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                  <path d="M2 8.5c6-4 14-4 20 0v3a1.5 1.5 0 0 1-1.9 1.4c-1.5-.5-3-1.1-4.4-1.9a1.6 1.6 0 0 1-.8-1.6l.1-1.4c-2-.5-4-.5-6 0l.1 1.4c.1.7-.3 1.3-.8 1.6-1.4.8-2.9 1.4-4.4 1.9A1.5 1.5 0 0 1 2 11.5v-3Z" />
                  <path d="M3 21l18-18" />
                </svg>
              </button>
            </div>
          </div>
        )}
        <div className="row" data-tauri-drag-region>
          {cover && <AlbumArt src={cover} playing={now.playing} />}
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
                  </div>

<div className="corner">
            {device.battery.level != null && (
              <span
                className="bat"
                title={[
                  t("player.battery", { level: device.battery.level ?? 0 }),
                  device.battery.charging ? t("player.charging") : t("player.notCharging"),
                  device.battery.temp_c != null
                    ? t("player.temp", { v: device.battery.temp_c.toFixed(1) })
                    : "",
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
                {device.battery.charging && (
                  <svg className="bat-bolt" viewBox="0 0 10 14" width="7" height="10" aria-hidden>
                    <path d="M6 0.5 1 8h2.6L4 13.5 9 6H6.4z" fill="currentColor" />
                  </svg>
                )}
                {device.battery.level}%
              </span>
            )}

            {/* 窗口没有标题栏，这是唯一的"关闭"：收进托盘，程序继续在后台跑 */}
            <button
              className="close"
              onClick={() => invoke("hide_window")}
              aria-label={t("player.close")}
              title={t("player.close.tip")}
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

        {/* 进度行：左边细条，右边时间（总时长来自桥接程序） */}
        <div className="progress-row">
          <div
            ref={barRef}
            className={`progress ${seekSupported ? "is-seekable" : ""} ${dragging ? "is-dragging" : ""}`}
            role={seekSupported ? "slider" : undefined}
            tabIndex={seekSupported ? 0 : undefined}
            aria-label={seekSupported ? t("player.seek") : undefined}
            aria-valuemin={seekSupported ? 0 : undefined}
            aria-valuemax={seekSupported ? Math.round(duration) : undefined}
            aria-valuenow={seekSupported ? Math.round(shownPos) : undefined}
            onPointerDown={onBarDown}
            onPointerMove={onBarMove}
            onPointerUp={onBarUp}
            onPointerCancel={onBarCancel}
            onKeyDown={onBarKey}
            onMouseDown={(e) => e.stopPropagation()}
          >
            <span className="progress-track">
              <i style={{ width: `${pct}%` }} />
              {seekSupported && (
                <b className="progress-thumb" style={{ left: `${pct}%` }} aria-hidden />
              )}
            </span>
          </div>
          <span className="progress-time">
            {duration > 0 ? `${fmt(position)} / ${fmt(duration)}` : ""}
          </span>
        </div>

        <div className="controls">
          <button className="btn" onClick={() => onAction("previous")} aria-label={t("player.prev")}>
            <svg viewBox="0 0 24 24" width="17" height="17" aria-hidden>
              <path fill="currentColor" d="M7 6h2v12H7V6zm3 6l9 6V6l-9 6z" />
            </svg>
          </button>

          <button
            className="btn btn-primary"
            onClick={() => onAction("play-pause")}
            aria-label={now.playing ? t("player.pause") : t("player.play")}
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

          <button className="btn" onClick={() => onAction("next")} aria-label={t("player.next")}>
            <svg viewBox="0 0 24 24" width="17" height="17" aria-hidden>
              <path fill="currentColor" d="M15 6h2v12h-2V6zM5 6l9 6-9 6V6z" />
            </svg>
          </button>

          {showLike && (
            <button
              className={`btn btn-like ${likedShown ? "is-liked" : ""}`}
              onClick={() => void onToggleLike()}
              disabled={likeLocked}
              aria-label={likedShown ? t("player.liked") : t("player.like")}
              aria-pressed={likedShown}
              title={likedShown ? t("player.liked") : t("player.like")}
            >
              <svg viewBox="0 0 24 24" width="17" height="17" aria-hidden>
                <path
                  d="M12 20.8l-1.4-1.3C5.6 15 2.4 12 2.4 8.4 2.4 5.4 4.8 3 7.8 3c1.7 0 3.4.8 4.2 2.1C12.8 3.8 14.5 3 16.2 3c3 0 5.4 2.4 5.4 5.4 0 3.6-3.2 6.6-8.2 11.1L12 20.8z"
                  fill={likedShown ? "currentColor" : "none"}
                  stroke="currentColor"
                  strokeWidth={likedShown ? 0 : 1.7}
                  strokeLinejoin="round"
                />
              </svg>
            </button>
          )}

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
