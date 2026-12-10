import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import Player from "./components/Player";
import Settings from "./components/Settings";
import {
  Cfg,
  DeviceStatus,
  EMPTY_DEVICE,
  EMPTY_SNAPSHOT,
  MOCK_SNAPSHOT,
  Snapshot,
  isTauri,
} from "./types";
import { cropToSquare } from "./lib/cover";

export default function App() {
  const [snap, setSnap] = useState<Snapshot>(EMPTY_SNAPSHOT);
  const [online, setOnline] = useState(false);
  const [cfg, setCfg] = useState<Cfg | null>(null);
  const [view, setView] = useState<"player" | "settings">("player");
  const [cover, setCover] = useState<string | null>(null);
  const [hint, setHint] = useState("");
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
    invoke<DeviceStatus>("device_status").then(setDevice).catch(() => {});
    invoke<string | null>("cover").then(setCover).catch(() => {});
    invoke<Snapshot>("snapshot").then(setSnap).catch(() => setOnline(false));

    return () => {
      stop?.();
      off.then((un) => un());
      offDev.then((un) => un());
    };
  }, []);

  // 把图片拖进窗口 = 换封面（前端裁正方形，后端只存文件）
  const applyCover = useCallback(async (file: File) => {
    if (!isTauri()) return;
    try {
      const dataUrl = await cropToSquare(file);
      await invoke("set_cover", { dataUrl });
      setCover(dataUrl);
      setHint("封面已换");
    } catch (e) {
      invoke("client_error", { msg: `cover-err ${String(e)}` }).catch(() => {});
      setHint("这张图不行，换一张试试");
    }
    window.setTimeout(() => setHint(""), 1800);
  }, []);

  useEffect(() => {
    if (!isTauri()) return;
    const over = (e: DragEvent) => {
      e.preventDefault();
      if (e.dataTransfer) e.dataTransfer.dropEffect = "copy";
      setHint("松手就换封面");
    };
    const leave = () => setHint((h) => (h === "松手就换封面" ? "" : h));
    const drop = (e: DragEvent) => {
      e.preventDefault();
      const f = e.dataTransfer?.files?.[0];
      if (f && f.type.startsWith("image/")) void applyCover(f);
      else setHint("拖一张图片进来");
    };
    window.addEventListener("dragover", over);
    window.addEventListener("dragleave", leave);
    window.addEventListener("drop", drop);
    return () => {
      window.removeEventListener("dragover", over);
      window.removeEventListener("dragleave", leave);
      window.removeEventListener("drop", drop);
    };
  }, [applyCover]);

  const clearCover = useCallback(() => {
    setCover(null);
    if (isTauri()) invoke("clear_cover").catch(() => {});
    setHint("已恢复默认封面");
    window.setTimeout(() => setHint(""), 1500);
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
        setCfg(c);
        setView("settings");
      })
      .catch((e) => {
        invoke("client_error", { msg: `cfg-err ${String(e)}` }).catch(() => {});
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
        onBack={() => {
          if (isTauri()) void invoke("resize_for", { view: "player" }).catch(() => {});
          setView("player");
        }}
        onCover={applyCover}
        onClearCover={clearCover}
        hasCover={Boolean(cover)}
      />
      </div>
    );
  }

  return (
    <div className="hover-wrap" {...hoverProps}>
    <Player
      snap={snap}
      device={device}
      online={online}
      cover={cover}
      hint={hint}
      onAction={send}
      onVolume={setVolume}
    />
    </div>
  );
}
