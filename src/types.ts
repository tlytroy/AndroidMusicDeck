export interface NowPlaying {
  connected: boolean;
  package: string;
  app: string;
  title: string;
  artist: string;
  album: string;
  playing: boolean;
  state: string;
  position_ms: number;
  updated_ms: number;
  speed: number;
}

export interface Snapshot {
  now: NowPlaying;
  volume: number;
  volume_max: number;
  uptime_ms: number;
  /** 在线补出来的时长（毫秒）；0 = 还不知道，进度条不渲染 */
  duration_ms?: number;
}

export const EMPTY_SNAPSHOT: Snapshot = {
  now: {
    connected: false,
    package: "",
    app: "",
    title: "",
    artist: "",
    album: "",
    playing: false,
    state: "NONE",
    position_ms: 0,
    updated_ms: 0,
    speed: 1,
  },
  volume: 0,
  volume_max: 150,
  uptime_ms: 0,
};

/** 浏览器里跑 `pnpm dev` 时的假数据，方便调 UI。 */
export const MOCK_SNAPSHOT: Snapshot = {
  now: {
    connected: true,
    package: "com.netease.cloudmusic",
    app: "网易云音乐",
    title: "茫",
    artist: "李润祺",
    album: "茫",
    playing: true,
    state: "PLAYING",
    position_ms: 106000,
    updated_ms: 0,
    speed: 1,
  },
  volume: 38,
  volume_max: 150,
  uptime_ms: 0,
};

export const isTauri = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export interface Cfg {
  serial: string;
  adb: string;
  discover: boolean;
  poll_ms: number;
  always_on_top: boolean;
  ini: string;
}
