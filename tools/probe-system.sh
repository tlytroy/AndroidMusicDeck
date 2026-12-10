#!/usr/bin/env bash
# 系统信息普查脚本（只读，不改手机、不改播放器项目）
#
#   bash tools/probe-system.sh [serial] [输出目录]
#
# 输出目录默认 .tmp/probe-<时间戳>/，每个服务一个文件，外加 timings.txt。
# 注意：原始 dump 里可能含 Wi-Fi SSID、蓝牙设备名、内网 IP、BSSID。
# 对外发布报告前请只摘关键字段，不要整份贴出去。

set -u
ADB="${ADB:-/d/platform-tools/adb.exe}"
SERIAL="${1:-}"
OUT="${2:-.tmp/probe-$(date +%Y%m%d-%H%M%S)}"
mkdir -p "$OUT"

S=()
[ -n "$SERIAL" ] && S=(-s "$SERIAL")

run() {                       # run <名字> <命令>
  local name="$1"; shift
  local t0 t1
  t0=$(date +%s%N)
  "$ADB" "${S[@]}" shell "$@" > "$OUT/$name.txt" 2>&1
  t1=$(date +%s%N)
  printf '%-22s %5s ms  %8s B\n' "$name" "$(( (t1 - t0) / 1000000 ))" "$(wc -c < "$OUT/$name.txt")" | tee -a "$OUT/timings.txt"
}

echo "设备：$("$ADB" "${S[@]}" get-serialno)"
echo "输出：$OUT"
echo

run audio          dumpsys audio
run battery        dumpsys battery
run bluetooth      dumpsys bluetooth_manager
run power          dumpsys power
run connectivity   dumpsys connectivity
run wifi           dumpsys wifi
run media_session  dumpsys media_session
run notification   dumpsys notification --noredact
run window_policy  dumpsys window policy
run wifi_status    cmd wifi status
run bt_active      "dumpsys bluetooth_manager | grep -m1 '^    Active: '"
run roundtrip      "echo x"

echo
echo "--- 关键字段速览 ---"
echo "音频输出 : $(grep -A8 '^- STREAM_MUSIC:' "$OUT/audio.txt" | grep -m1 'Devices:' | sed 's/^ *//')"
echo "音量     : $(grep -A8 '^- STREAM_MUSIC:' "$OUT/audio.txt" | grep -m1 'streamVolume:' | sed 's/^ *//')"
echo "蓝牙设备 : $(sed 's/^ *//' "$OUT/bt_active.txt" 2>/dev/null | head -1)"
echo "电量     : $(grep -m1 'level:' "$OUT/battery.txt" | sed 's/^ *//')  温度:$(grep -m1 'temperature:' "$OUT/battery.txt" | sed 's/^ *//')"
echo "充电     : AC=$(grep -m1 'AC powered:' "$OUT/battery.txt" | sed 's/^ *AC powered: //') USB=$(grep -m1 'USB powered:' "$OUT/battery.txt" | sed 's/^ *USB powered: //') 无线=$(grep -m1 'Wireless powered:' "$OUT/battery.txt" | sed 's/^ *Wireless powered: //')"
echo "Wi-Fi    : $(grep -m1 -E 'Wifi is connected|WifiInfo: SSID' "$OUT/wifi_status.txt" | cut -c1-110)"
echo "屏幕     : $(grep -m1 'mWakefulness=' "$OUT/power.txt" | sed 's/^ *//')"
echo "锁屏     : $(grep -m1 'showing=' "$OUT/window_policy.txt" | sed 's/^ *//')"
