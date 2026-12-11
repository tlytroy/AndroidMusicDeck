import { DeviceStatus, routeFull, routeShort } from "../types";
import { t } from "../i18n";

interface Props {
  device: DeviceStatus;
}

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

  const plug =
    b.plug === "ac" || b.plug === "usb" || b.plug === "wireless" || b.plug === "multiple"
      ? t(`plug.${b.plug}`)
      : t("plug.none");

  return (
    <section className="diag">
      <div className="d-head">
        {t("diag.title")}
        <span className="d-hint">
          {b.level != null ? `${b.level}%` : `${t("diag.battery")} —`} · {routeShort(device)}
          {w.connected && w.ssid ? ` · ${w.ssid}` : ""}
        </span>
      </div>

      <Row
        k={t("diag.battery")}
        v={
          b.level != null ? (
            <>
              {b.level}%
              {b.charging ? ` · ${t("player.charging")}` : ""}
              {b.plug !== "none" ? ` (${plug})` : ""}
            </>
          ) : (
            t("diag.fail")
          )
        }
      />
      <Row
        k={t("diag.temp")}
        v={b.temp_c != null ? `${b.temp_c.toFixed(1)} ℃` : "—"}
      />
      <Row
        k={t("diag.voltage")}
        v={b.voltage_mv != null ? `${(b.voltage_mv / 1000).toFixed(2)} V` : "—"}
      />

      <Row k={t("diag.model")} v={device.model ?? "—"} />
      <Row k={t("diag.output")} v={routeFull(device)} />
      <Row
        k={t("diag.codec")}
        v={
          r.a2dp?.codec ??
          (r.kind === "bt_a2dp" || r.kind === "ble" ? t("diag.noCodec") : "—")
        }
      />
      <Row
        k={t("diag.rate")}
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
        k={t("diag.channels")}
        v={
          r.a2dp?.channels === 2
            ? t("diag.stereo")
            : r.a2dp?.channels === 1
              ? t("diag.mono")
              : "—"
        }
      />
      {r.bt_active_but_not_routing && (
        <Row k="!" v={<span className="d-warn">{t("diag.warn")}</span>} />
      )}

      <Row
        k={t("diag.wifi")}
        v={w.connected ? w.ssid ?? t("diag.connected") : t("diag.disconnected")}
      />
      {w.connected && (
        <>
          <Row
            k={t("diag.signal")}
            v={`${w.rssi ?? "—"} dBm · ${w.freq_mhz ?? "—"} MHz`}
          />
          <Row
            k={t("diag.link")}
            v={`${w.link_mbps ?? "—"} Mbps · ${w.standard ?? "—"}`}
          />
        </>
      )}
    </section>
  );
}
