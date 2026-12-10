import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Cfg, DeviceStatus } from "../types";
import DeviceDiag from "./DeviceDiag";

interface Props {
  cfg: Cfg;
  device: DeviceStatus;
  onBack: () => void;
  onCover: (file: File) => void | Promise<void>;
  onClearCover: () => void;
  hasCover: boolean;
}

/** 设置面板：临时占满卡片，改完点保存写回 exe 同目录的 config.ini */
export default function Settings({ cfg, device, onBack, onCover, onClearCover, hasCover }: Props) {
  const [serial, setSerial] = useState(cfg.serial);
  const [adb, setAdb] = useState(cfg.adb);
  const [discover, setDiscover] = useState(cfg.discover);
  const [onTop, setOnTop] = useState(cfg.always_on_top);
  const [snap, setSnap] = useState(cfg.snap);
  const [autohide, setAutohide] = useState(cfg.autohide);
  const [cands, setCands] = useState<string[]>([]);
  const [note, setNote] = useState("");
  const [busy, setBusy] = useState(false);

  const scan = async () => {
    setNote("扫描中…");
    try {
      const list = await invoke<string[]>("discover");
      setCands(list);
      setNote(list.length ? "" : "没扫到：手机无线调试开着？和电脑同一 Wi-Fi？");
    } catch (e) {
      setNote(`扫描失败：${e}`);
    }
  };

  const save = async () => {
    if (busy) return;
    setBusy(true);
    setNote("保存中…");
    try {
      const r = await invoke<string>("save_config", {
        serial,
        adb,
        discover,
        alwaysOnTop: onTop,
      });
      const ok = String(r).split("|")[1] === "true";
      if (ok) {
        // 连上了就直接退回播放卡片，别让用户再点一次返回
        setNote("已保存，连上了");
        window.setTimeout(onBack, 450);
      } else {
        setNote("已保存，但没连上：地址对吗？手机无线调试开着吗？");
        setBusy(false);
      }
    } catch (e) {
      setNote(`保存失败：${e}`);
      setBusy(false);
    }
  };

  return (
    <div className="shell">
      <div className="card settings" data-tauri-drag-region>
        <div className="s-head" data-tauri-drag-region>
          <button className="s-back" onClick={onBack}>
            ‹ 返回
          </button>
          <span className="s-title" data-tauri-drag-region>
            设置
          </span>
        </div>

        <div className="s-row">
          <span className="s-label">手机地址</span>
          <input
            className="s-input"
            value={serial}
            spellCheck={false}
            placeholder="点「发现」或手填 ip:端口"
            onChange={(e) => setSerial(e.target.value.trim())}
          />
          <button className="s-btn" onClick={scan}>
            发现
          </button>
        </div>

        <div className="s-row">
          <span className="s-label">adb 路径</span>
          <input
            className="s-input"
            value={adb}
            spellCheck={false}
            placeholder="留空自动探测（exe 同目录 adb\\adb.exe）"
            onChange={(e) => setAdb(e.target.value.trim())}
          />
        </div>

        <div className="s-row">
          <span className="s-label">封面</span>
          <label className="s-btn s-file">
            选图片
            <input
              type="file"
              accept="image/*"
              onChange={(e) => {
                const f = e.target.files?.[0];
                if (f) void onCover(f);
                e.currentTarget.value = "";
              }}
            />
          </label>
          <button className="s-btn" disabled={!hasCover} onClick={onClearCover}>
            清除
          </button>
          <span className="s-note">也可以直接把图片拖进窗口，自动裁成正方形</span>
        </div>

        <DeviceDiag device={device} />

        <div className="s-foot">
          <label className="s-check">
            <input type="checkbox" checked={discover} onChange={(e) => setDiscover(e.target.checked)} />
            mDNS
          </label>
          <label className="s-check">
            <input type="checkbox" checked={onTop} onChange={(e) => setOnTop(e.target.checked)} />
            置顶
          </label>
          <label className="s-check" title="拖到屏幕边缘 16px 内自动贴边">
            <input type="checkbox" checked={snap} onChange={(e) => setSnap(e.target.checked)} />
            吸附
          </label>
          <label className="s-check" title="贴边后鼠标移开就缩进屏幕，只留一条边">
            <input type="checkbox" checked={autohide} onChange={(e) => setAutohide(e.target.checked)} />
            贴边隐藏
          </label>
          <span className="s-note">
            {cands.length > 0
              ? cands.map((c) => (
                  <button key={c} className="s-chip" title="点一下填入地址栏" onClick={() => setSerial(c)}>
                    {c}
                  </button>
                ))
              : note}
          </span>
          <button className="s-btn s-primary" disabled={busy} onClick={save}>
            {busy ? "保存中…" : "保存"}
          </button>
        </div>
      </div>
    </div>
  );
}
