import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Cfg } from "../types";

interface Props {
  cfg: Cfg;
  onBack: () => void;
}

/** 设置面板：临时占满卡片，改完点保存写回 exe 同目录的 config.ini */
export default function Settings({ cfg, onBack }: Props) {
  const [serial, setSerial] = useState(cfg.serial);
  const [adb, setAdb] = useState(cfg.adb);
  const [discover, setDiscover] = useState(cfg.discover);
  const [onTop, setOnTop] = useState(cfg.always_on_top);
  const [cands, setCands] = useState<string[]>([]);
  const [note, setNote] = useState("");

  const scan = async () => {
    setNote("扫描中…");
    try {
      const list = await invoke<string[]>("discover");
      setCands(list);
      setNote(
        list.length
          ? `找到 ${list.length} 个，点一下填进地址栏`
          : "没扫到：确认手机无线调试开着、和电脑同一个 Wi-Fi"
      );
    } catch (e) {
      setNote(`扫描失败：${e}`);
    }
  };

  const save = async () => {
    setNote("保存中…");
    try {
      const r = await invoke<string>("save_config", {
        serial,
        adb,
        discover,
        alwaysOnTop: onTop,
      });
      const ok = String(r).split("|")[1] === "true";
      setNote(ok ? "已保存，连上了" : "已保存，暂时没连上");
    } catch (e) {
      setNote(`保存失败：${e}`);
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
            placeholder="192.168.31.20:41234"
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
            placeholder="留空自动探测"
            onChange={(e) => setAdb(e.target.value.trim())}
          />
        </div>

        <div className="s-foot">
          <label className="s-check">
            <input type="checkbox" checked={discover} onChange={(e) => setDiscover(e.target.checked)} />
            mDNS
          </label>
          <label className="s-check">
            <input type="checkbox" checked={onTop} onChange={(e) => setOnTop(e.target.checked)} />
            置顶
          </label>
          <span className="s-note" title={cands.join("\n")}>
            {note ||
              (cands.length
                ? cands.map((c) => (
                    <button key={c} className="s-chip" onClick={() => setSerial(c)}>
                      {c}
                    </button>
                  ))
                : "")}
          </span>
          <button className="s-btn s-primary" onClick={save}>
            保存
          </button>
        </div>
      </div>
    </div>
  );
}
