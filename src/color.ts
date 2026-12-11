// 从封面里取"强调色"，规则刻意做得很笨，但结果是稳定的：
//   1) 只看有颜色的像素（饱和度够、亮度不过曝）
//   2) 按色相分 12 桶投票，取票数 × 饱和度 最高的那一桶 → 主色相
//   3) 色相照抄封面，饱和度/亮度固定在深色卡片上好看的值（0.72 / 0.58）
// 这样封面再白、再灰、再黑，取出来的都是一个鲜艳可用的颜色；
// 只有封面真的是纯灰（几乎没有彩色像素）时才退回默认粉。

const FALLBACK = "#ff375f";

function rgbToHsl(r: number, g: number, b: number): [number, number, number] {
  const R = r / 255;
  const G = g / 255;
  const B = b / 255;
  const max = Math.max(R, G, B);
  const min = Math.min(R, G, B);
  const l = (max + min) / 2;
  if (max === min) return [0, 0, l];
  const d = max - min;
  const s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
  let h: number;
  if (max === R) h = ((G - B) / d + (G < B ? 6 : 0)) / 6;
  else if (max === G) h = ((B - R) / d + 2) / 6;
  else h = ((R - G) / d + 4) / 6;
  return [h, s, l];
}

function hslToRgb(h: number, s: number, l: number): [number, number, number] {
  const hue2rgb = (p1: number, q1: number, t1: number) => {
    let t = t1;
    if (t < 0) t += 1;
    if (t > 1) t -= 1;
    if (t < 1 / 6) return p1 + (q1 - p1) * 6 * t;
    if (t < 1 / 2) return q1;
    if (t < 2 / 3) return p1 + (q1 - p1) * (2 / 3 - t) * 6;
    return p1;
  };
  const q = l < 0.5 ? l * (1 + s) : l + s - l * s;
  const p1 = 2 * l - q;
  const to255 = (v: number) => Math.max(0, Math.min(255, Math.round(v * 255)));
  return [to255(hue2rgb(p1, q, h + 1 / 3)), to255(hue2rgb(p1, q, h)), to255(hue2rgb(p1, q, h - 1 / 3))];
}

export function extractAccent(src: string): Promise<string> {
  return new Promise((resolve) => {
    const img = new Image();
    img.onload = () => {
      try {
        const size = 48;
        const canvas = document.createElement("canvas");
        canvas.width = canvas.height = size;
        const ctx = canvas.getContext("2d", { willReadFrequently: true });
        if (!ctx) return resolve(FALLBACK);
        ctx.drawImage(img, 0, 0, size, size);
        const { data } = ctx.getImageData(0, 0, size, size);

        const BUCKETS = 12;
        const weight = new Array<number>(BUCKETS).fill(0);
        const sumH = new Array<number>(BUCKETS).fill(0);
        let counted = 0;

        for (let i = 0; i < data.length; i += 4) {
          if (data[i + 3] < 200) continue;
          const [h, s, l] = rgbToHsl(data[i], data[i + 1], data[i + 2]);
          // 太灰的、太黑太白的都不投票
          if (s < 0.2 || l < 0.12 || l > 0.88) continue;
          const k = Math.floor(h * BUCKETS) % BUCKETS;
          weight[k] += 0.4 + s * s;
          sumH[k] += h * (0.4 + s * s);
          counted += 1;
        }

        // 彩色像素太少 = 封面基本是灰的，不硬凑
        if (counted < 60) return resolve(FALLBACK);

        let best = 0;
        for (let i = 1; i < BUCKETS; i += 1) if (weight[i] > weight[best]) best = i;
        if (weight[best] <= 0) return resolve(FALLBACK);

        const hue = sumH[best] / weight[best];
        // 输出 rgb()：WebView2 对空格分隔的 hsl() 支持不稳，rgb 最保险
        const [r, g, b] = hslToRgb(hue, 0.72, 0.58);
        resolve(`rgb(${r}, ${g}, ${b})`);
      } catch {
        resolve(FALLBACK);
      }
    };
    img.onerror = () => resolve(FALLBACK);
    img.src = src;
  });
}

/** 把任意 CSS 颜色解析成 [r,g,b]，失败返回 null */
function toRgb(color: string): [number, number, number] | null {
  try {
    const probe = document.createElement("span");
    probe.style.color = color;
    probe.style.display = "none";
    document.body.appendChild(probe);
    const resolved = getComputedStyle(probe).color;
    probe.remove();
    const m = resolved.match(/rgba?\(([^)]+)\)/);
    if (!m) return null;
    const [r, g, b] = m[1].split(",").map((v) => parseFloat(v));
    return [r, g, b];
  } catch {
    return null;
  }
}

export function applyAccent(color: string) {
  const root = document.documentElement;
  if (!toRgb(color)) {
    root.style.setProperty("--accent", FALLBACK);
    return;
  }
  root.style.setProperty("--accent", color);
}

export const DEFAULT_ACCENT = FALLBACK;
