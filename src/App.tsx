import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import Player from "./components/Player";
import Settings from "./components/Settings";
import { Cfg, EMPTY_SNAPSHOT, MOCK_SNAPSHOT, Snapshot, isTauri } from "./types";

export default function App() {
  const [snap, setSnap] = useState<Snapshot>(EMPTY_SNAPSHOT);
  const [online, setOnline] = useState(false);
  const [cover, setCover] = useState<string | null>(null);
  const [cfg, setCfg] = useState<Cfg | null>(null);
  const [view, setView] = useState<"player" | "settings">("player");
  const keyRef = useRef("");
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
    invoke<Snapshot>("snapshot").then(setSnap).catch(() => setOnline(false));

    return () => {
      stop?.();
      off.then((un) => un());
    };
  }, []);

  // 换歌才去取封面，避免每次轮询都打网络
  useEffect(() => {
    const key = `${snap.now.package}|${snap.now.title}|${snap.now.artist}`;
    if (key === keyRef.current) return;
    keyRef.current = key;
    setCover(null);
    if (!snap.now.title) return;
    if (!isTauri()) return;
    invoke("client_error", { msg: `art-try ${key}` }).catch(() => {});
    invoke<{ cover: string | null; duration_ms: number } | null>("artwork", {
      title: snap.now.title,
      artist: snap.now.artist,
    })
      .then((art) => {
        setCover(art?.cover ? `data:image/jpeg;base64,${art.cover}` : null);
        setSnap((s) => ({ ...s, duration_ms: art?.duration_ms ?? 0 }));
      })
      .catch((e) => {
        invoke("client_error", { msg: `art-err ${String(e)}` }).catch(() => {});
        setCover(null);
      });
  }, [snap.now.package, snap.now.title, snap.now.artist]);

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

  if (view === "settings" && cfg) {
    return <Settings cfg={cfg} onBack={() => setView("player")} />;
  }

  return (
    <Player
      snap={snap}
      online={online}
      cover={cover}
      onAction={send}
      onVolume={setVolume}
      onSettings={openSettings}
    />
  );
}
