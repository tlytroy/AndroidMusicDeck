import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { ExtraInfo } from "./types";
import { listen } from "@tauri-apps/api/event";
import Player from "./components/Player";
import Settings from "./components/Settings";
import { resolveLang, setLang } from "./i18n";
import {
  Cfg,
  DeviceStatus,
  EMPTY_DEVICE,
  EMPTY_SNAPSHOT,
  MOCK_SNAPSHOT,
  Snapshot,
  isTauri,
} from "./types";

export default function App() {
  const [snap, setSnap] = useState<Snapshot>(EMPTY_SNAPSHOT);
  const [online, setOnline] = useState(false);
  const [cfg, setCfg] = useState<Cfg | null>(null);
  // 语言定下来后强制刷一帧：t() 是同步读取的模块状态
  const [, setLangTick] = useState(0);
  const [view, setView] = useState<"player" | "settings">("player");
  // 贴边状态由 Rust 那边推过来：决定要不要画那个小把手
  const [dock, setDock] = useState<{ edge: string | null; collapsed: boolean }>({
    edge: null,
    collapsed: false,
  });
  const [hint] = useState("");
  const [extra, setExtra] = useState<ExtraInfo | null>(null);
  const [device, setDevice] = useState<DeviceStatus>(EMPTY_DEVICE);
  // 拖音量时，别让 500ms 一次的轮询把滑块拽回去
  const volGuard = useRef(0);

  useEffect(() => {
    if (!isTauri()) {
      // 浏览器里调 UI：假数据 + 本地计时推进
      setSnap(MOCK_SNAPSHOT);
      setOnline(true);
      const t = setInterval(
        () => setSnap((s) => ({ ...s, now: { ...s.now, position_ms: s.now.position_ms + 1000 } })),
        1000
      );
      return () => clearInterval(t);
    }

    let stop: (() => void) | undefined;
    listen<Snapshot>("snapshot", (e) => {
      const next = e.payload;
      const holding = Date.now() < volGuard.current;
      setSnap((s) => (holding ? { ...next, volume: s.volume } : next));
      setOnline(true);
    }).then((un) => (stop = un));
    const off = listen("offline", () => setOnline(false));
    // 电量/路由/Wi-Fi：scheduler 每秒最多发一次，且只在字段变化时发
    const offDev = listen<DeviceStatus>("device", (e) => setDevice(e.payload));
    const offExtra = listen<{ key: string; json: string | null; art: string | null }>("extra", (e) => {
      const { key, json, art } = e.payload;
      if (json) {
        try {
          const m = JSON.parse(json) as { duration?: number };
          setExtra({ key, duration: m.duration ?? 0, art: art ?? null });
        } catch {
          setExtra({ key, duration: 0, art: art ?? null });
        }
      }
    });

    const offDock = listen<{ edge: string | null; collapsed: boolean }>("dock", (e) => {
      setDock(e.payload);
    });
    invoke<DeviceStatus>("device_status").then(setDevice).catch(() => {});
    invoke<Snapshot>("snapshot").then(setSnap).catch(() => setOnline(false));

    return () => {
      stop?.();
      off.then((un) => un());
      offDev.then((un) => un());
      offDock.then((un) => un());
      offExtra.then((un) => un());
    };
  }, []);

  const send = useCallback((action: string) => {
    if (!isTauri()) return;
    invoke("dispatch", { action }).catch(() => {});
  }, []);

  const setVolume = useCallback((value: number) => {
    volGuard.current = Date.now() + 900;
    setSnap((s) => ({ ...s, volume: value }));
    if (!isTauri()) return;
    invoke("set_volume", { value }).catch(() => {});
  }, []);

  // 打开设置时才读一次配置，读完再切视图，避免闪一下空表单
  const openSettings = useCallback(() => {
    if (isTauri()) void invoke("resize_for", { view: "settings" }).catch(() => {});
    if (!isTauri()) return;
    invoke<Cfg>("get_config")
      .then((c) => {
        setLang(resolveLang(c.lang));
        setCfg(c);
        setView("settings");
      })
      .catch((e) => {
        invoke("client_error", { msg: `cfg-err ${String(e)}` }).catch(() => {});
      });
  }, []);

  // 首帧就把语言定下来，避免中文界面闪一下英文
  useEffect(() => {
    if (!isTauri()) {
      setLang(resolveLang("auto"));
      setLangTick((v) => v + 1);
      return;
    }
    invoke<Cfg>("get_config")
      .then((c) => {
        setLang(resolveLang(c.lang));
        setCfg(c);
        setLangTick((v) => v + 1);
      })
      .catch(() => {
        setLang(resolveLang("auto"));
        setLangTick((v) => v + 1);
      });
  }, []);

  // 设置入口在托盘右键菜单里（窗口上的齿轮已去掉）
  useEffect(() => {
    if (!isTauri()) return;
    let un: (() => void) | undefined;
    listen("open-settings", () => void openSettings())
      .then((f) => { un = f; })
      .catch(() => {});
    return () => un?.();
  }, [openSettings]);

  // 贴边隐藏需要知道鼠标还在不在窗口上（Rust 侧不看光标，只认这个标记）
  const hoverProps = isTauri()
    ? {
        onMouseEnter: () => void invoke("hover", { on: true }).catch(() => {}),
        onMouseLeave: () => void invoke("hover", { on: false }).catch(() => {}),
      }
    : {};

  if (view === "settings" && cfg) {
    return (
      <div className="hover-wrap" {...hoverProps}>
      <Settings
        cfg={cfg}
        device={device}
        onSaved={(c) => setCfg(c)}
        onBack={() => {
          if (isTauri()) void invoke("resize_for", { view: "player" }).catch(() => {});
          setView("player");
        }}
      />
      </div>
    );
  }

  return (
    <div className="hover-wrap" {...hoverProps}>
    <Player
      dock={dock}
      snap={snap}
      device={device}
      online={online}
      hint={hint}
      onAction={send}
      onVolume={setVolume}
      callEnabled={Boolean(cfg?.call_enabled)}
      extra={extra}
      accent={cfg?.accent ?? "cover"}
    />
    </div>
  );
}
