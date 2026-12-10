import { DeviceStatus, routeFull, routeShort } from "../types";

interface Props {
  device: DeviceStatus;
}

const plugText: Record<string, string> = {
  none: "未充电",
  ac: "充电器",
  usb: "USB 供电",
  wireless: "无线充电",
  multiple: "多路供电",
};

function Row({ k, v }: { k: string; v: React.ReactNode }) {
  return (
    <div className="d-row">
      <span className="d-k">{k}</span>
      <span className="d-v">{v}</span>
    </div>
  );
}

/** 手机本机状态诊断（`docs/PRD.md` 4.1）：只在设置页展示，主窗口不打扰。 */
export default function DeviceDiag({ device }: Props) {
  const b = device.battery;
  const r = device.route;
  const w = device.wifi;

  return (
    <section className="diag">
      <div className="d-head">
        设备诊断
        <span className="d-hint">
          {b.level != null ? `${b.level}%` : "电量 —"} · {routeShort(device)}
          {w.connected && w.ssid ? ` · ${w.ssid}` : ""}
        </span>
      </div>

      <Row
        k="电量"
        v={
          b.level != null ? (
            <>
              {b.level}%
              {b.charging ? " · 充电中" : ""}
              {b.plug !== "none" ? `（${plugText[b.plug]}）` : ""}
            </>
          ) : (
            "读取失败"
          )
        }
      />
      <Row k="电池温度" v={b.temp_c != null ? `${b.temp_c.toFixed(1)} ℃` : "—"} />
      <Row k="电池电压" v={b.voltage_mv != null ? `${(b.voltage_mv / 1000).toFixed(2)} V` : "—"} />

      <Row k="手机型号" v={device.model ?? "—"} />
      <Row k="输出设备" v={routeFull(device)} />
      <Row k="蓝牙编码" v={r.a2dp?.codec ?? (r.kind === "bt_a2dp" || r.kind === "ble" ? "未协商" : "—")} />
      <Row
        k="采样 / 位深"
        v={
          r.a2dp?.sample_rate || r.a2dp?.bits
            ? [
                r.a2dp?.sample_rate ? `${(r.a2dp.sample_rate / 1000).toFixed(1)} kHz` : null,
                r.a2dp?.bits ? `${r.a2dp.bits} bit` : null,
              ]
                .filter(Boolean)
                .join(" / ")
            : "—"
        }
      />
      <Row
        k="声道"
        v={r.a2dp?.channels === 2 ? "立体声" : r.a2dp?.channels === 1 ? "单声道" : "—"}
      />
      {r.bt_active_but_not_routing && (
        <Row k="提示" v={<span className="d-warn">正在播放，但声音没走蓝牙</span>} />
      )}

      <Row k="Wi-Fi" v={w.connected ? w.ssid ?? "已连接" : "未连接"} />
      {w.connected && (
        <>
          <Row k="信号 / 频段" v={`${w.rssi ?? "—"} dBm · ${w.freq_mhz ?? "—"} MHz`} />
          <Row k="速率 / 标准" v={`${w.link_mbps ?? "—"} Mbps · ${w.standard ?? "—"}`} />
        </>
      )}
    </section>
  );
}
