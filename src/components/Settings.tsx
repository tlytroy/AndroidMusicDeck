import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import type { Cfg, DeviceEntry, DeviceStatus } from "../types";
import DeviceDiag from "./DeviceDiag";
import { t } from "../i18n";

interface Props {
  cfg: Cfg;
  device: DeviceStatus;
  onBack: () => void;
  /** 保存成功后把最新配置立即交给上层（来电开关等要马上生效） */
  onSaved: (cfg: Cfg) => void;
}

/** 设置面板：临时占满卡片，改完点保存写回 exe 同目录的 config.ini */
export default function Settings({ cfg, device, onBack, onSaved }: Props) {
  const [serial, setSerial] = useState(cfg.serial);
  const [adb, setAdb] = useState(cfg.adb);
  const [discover, setDiscover] = useState(cfg.discover);
  const [onTop, setOnTop] = useState(cfg.always_on_top);
  const [snap, setSnap] = useState(cfg.snap);
  const [autohide, setAutohide] = useState(cfg.autohide);
  const [autostart, setAutostart] = useState(cfg.autostart);
  const [lang, setLang] = useState(cfg.lang || "auto");
  // 主题色：cover = 跟封面主色；#rrggbb = 自定义
  const customAccent =
    cfg.accent && /^#[0-9a-fA-F]{6}$/.test(cfg.accent) ? cfg.accent : null;
  const [accentMode, setAccentMode] = useState(customAccent ? "custom" : "cover");
  const [accentColor, setAccentColor] = useState(customAccent ?? "#ff375f");
  const [callOn, setCallOn] = useState(Boolean(cfg.call_enabled));
  const [autoAns, setAutoAns] = useState(Boolean(cfg.auto_answer));
  const [delay, setDelay] = useState<number>(cfg.answer_delay ?? 3);
  const [quiet, setQuiet] = useState(cfg.call_quiet !== false);
  const [popCenter, setPopCenter] = useState(Boolean(cfg.pop_center));
  const [devs, setDevs] = useState<DeviceEntry[]>([]);
  const [note, setNote] = useState("");
  const [busy, setBusy] = useState(false);
  const cardRef = useRef<HTMLDivElement>(null);

  // 设置页不滚动：量一次内容高度，让窗口长到正好装下
  useEffect(() => {
    const el = cardRef.current;
    if (!el) return;
    const id = window.setTimeout(() => {
      const h = Math.ceil(el.scrollHeight) + 14;
      invoke("fit_height", { height: h }).catch(() => {});
    }, 30);
    return () => window.clearTimeout(id);
  }, [device, devs, note, lang]);

  const scan = async () => {
    setNote(t("set.scanning"));
    try {
      const list = await invoke<DeviceEntry[]>("devices_list");
      setDevs(list);
      setNote(list.length ? "" : t("set.scanNone"));
    } catch (e) {
      setNote(t("set.scanErr", { e: String(e) }));
    }
  };

  // 进设置页就自动扫一次，省得每次都要点「发现」
  useEffect(() => {
    scan();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const save = async () => {
    if (busy) return;
    setBusy(true);
    setNote(t("set.saving"));
    try {
      const r = await invoke<string>("save_config", {
        serial,
        adb,
        discover,
        alwaysOnTop: onTop,
        snap,
        autohide,
        autostart,
        lang,
        accent: accentMode === "custom" ? accentColor : "cover",
        callEnabled: callOn,
        autoAnswer: autoAns,
        answerDelay: Number(delay) || 0,
        callQuiet: quiet,
        popCenter,
      });
      const ok = String(r).split("|")[1] === "true";
      if (ok) {
        setNote(t("set.savedOk"));
        // 后端 state.cfg 已更新；前端这份旧 cfg 也要换掉，否则返回播放器还是旧开关
        try {
          onSaved(await invoke<Cfg>("get_config"));
        } catch {
          /* 读失败不影响已写盘的保存，返回后下次打开会重新读 */
        }
        // 语言改了要整页重来才生效，交给调用方刷新
        if (lang !== cfg.lang) {
          window.setTimeout(() => window.location.reload(), 350);
          return;
        }
        window.setTimeout(onBack, 450);
      } else {
        setNote(t("set.savedFail"));
        setBusy(false);
      }
    } catch (e) {
      setNote(t("set.saveErr", { e: String(e) }));
      setBusy(false);
    }
  };

  const srcLabel = (s: string) =>
    s === "usb"
      ? t("set.devices.usb")
      : s === "mdns"
        ? t("set.devices.mdns")
        : t("set.devices.wifi");

  return (
    <div className="shell">
      <div className="card settings" data-tauri-drag-region ref={cardRef}>
        <div className="s-head" data-tauri-drag-region>
          <button className="s-back" onClick={onBack}>
            {t("set.back")}
          </button>
          <span className="s-title" data-tauri-drag-region>
            {t("set.title")}
          </span>
        </div>

        <div className="s-row">
          <span className="s-label">{t("set.serial")}</span>
          <input
            className="s-input"
            value={serial}
            spellCheck={false}
            placeholder={t("set.serial.ph")}
            onChange={(e) => setSerial(e.target.value.trim())}
          />
          <button className="s-btn" onClick={scan}>
            {t("set.discover")}
          </button>
        </div>

        {/* 设备列表：USB / 无线 / mDNS 合并成一个下拉，点一行就切过去 */}
        <div className="s-row">
          <span className="s-label">{t("set.devices")}</span>
          <select
            className="s-select"
            value={devs.some((d) => d.serial === serial) ? serial : ""}
            onChange={(e) => e.target.value && setSerial(e.target.value)}
          >
            <option value="">
              {devs.length ? "—" : t("set.devices.empty")}
            </option>
            {devs.map((d) => (
              <option key={`${d.source}:${d.serial}`} value={d.serial}>
                {d.label} · {srcLabel(d.source)}
                {d.current ? ` (${t("set.devices.cur")})` : ""}
              </option>
            ))}
          </select>
        </div>

        <div className="s-row">
          <span className="s-label">{t("set.adb")}</span>
          <input
            className="s-input"
            value={adb}
            spellCheck={false}
            placeholder={t("set.adb.ph")}
            onChange={(e) => setAdb(e.target.value.trim())}
          />
        </div>

        <div className="s-row">
          <span className="s-label">{t("set.lang")}</span>
          <select className="s-select" value={lang} onChange={(e) => setLang(e.target.value)}>
            <option value="auto">{t("set.lang.auto")}</option>
            <option value="zh">中文</option>
            <option value="en">English</option>
          </select>
        </div>

        <div className="s-row">
          <span className="s-label">{t("set.accent")}</span>
          <div className="s-accent">
            <select
              className="s-select"
              value={accentMode}
              onChange={(e) => setAccentMode(e.target.value)}
            >
              <option value="cover">{t("set.accent.cover")}</option>
              <option value="custom">{t("set.accent.custom")}</option>
            </select>
            {accentMode === "custom" && (
              <input
                className="s-color"
                type="color"
                value={accentColor}
                onChange={(e) => setAccentColor(e.target.value)}
                aria-label={t("set.accent.custom")}
              />
            )}
          </div>
        </div>

        {/* 来电：默认关，开了才在来电时弹出绿接听/红拒接 */}
        <div className="s-row s-row-call">
          <label className="s-check">
            <input
              type="checkbox"
              checked={callOn}
              onChange={(e) => setCallOn(e.target.checked)}
            />
            {t("set.call.enable")}
          </label>
          <label className={`s-check ${callOn ? "" : "is-dim"}`}>
            <input
              type="checkbox"
              disabled={!callOn}
              checked={autoAns}
              onChange={(e) => setAutoAns(e.target.checked)}
            />
            {t("set.call.auto")}
          </label>
          <span className={`s-label s-inline ${callOn && autoAns ? "" : "is-dim"}`}>
            {t("set.call.delay")}
          </span>
          <input
            className="s-num"
            type="number"
            min={0}
            max={60}
            disabled={!callOn || !autoAns}
            value={delay}
            onChange={(e) => setDelay(Number(e.target.value))}
          />
          <span className={`s-unit ${callOn && autoAns ? "" : "is-dim"}`}>
            {t("set.call.delay.unit")}
          </span>
          <label className={`s-check ${callOn ? "" : "is-dim"}`}>
            <input
              type="checkbox"
              disabled={!callOn}
              checked={quiet}
              onChange={(e) => setQuiet(e.target.checked)}
            />
            {t("set.call.quiet")}
          </label>
          <label className={`s-check ${callOn ? "" : "is-dim"}`}>
            <input
              type="checkbox"
              disabled={!callOn}
              checked={popCenter}
              onChange={(e) => setPopCenter(e.target.checked)}
            />
            {t("set.call.pop")}
          </label>
        </div>

        <DeviceDiag device={device} />

        <div className="s-foot">
          <label className="s-check">
            <input type="checkbox" checked={discover} onChange={(e) => setDiscover(e.target.checked)} />
            {t("set.mdns")}
          </label>
          <label className="s-check">
            <input type="checkbox" checked={onTop} onChange={(e) => setOnTop(e.target.checked)} />
            {t("set.onTop")}
          </label>
          <label className="s-check" title={t("set.snap.tip")}>
            <input type="checkbox" checked={snap} onChange={(e) => setSnap(e.target.checked)} />
            {t("set.snap")}
          </label>
          <label className="s-check" title={t("set.autohide.tip")}>
            <input type="checkbox" checked={autohide} onChange={(e) => setAutohide(e.target.checked)} />
            {t("set.autohide")}
          </label>
          <label className="s-check" title={t("set.autostart.tip")}>
            <input type="checkbox" checked={autostart} onChange={(e) => setAutostart(e.target.checked)} />
            {t("set.autostart")}
          </label>
          <span className="s-note">{note}</span>
          <button className="s-btn s-primary" disabled={busy} onClick={save}>
            {busy ? t("set.saving") : t("set.save")}
          </button>
        </div>
      </div>
    </div>
  );
}
