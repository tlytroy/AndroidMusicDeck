import { memo } from "react";

interface Props {
  /** 用户自己拖进来的封面；为空时显示 App 的标记 */
  src: string | null;
  playing: boolean;
  pulse?: number;
}

/**
 * 左侧那块方块：
 * - 用户没设封面时，显示 App 的标记（三道声波），播放时点亮、暂停时熄灭；
 * - 用户设了封面就显示封面（尊重已做的"拖图换封面"功能）。
 */
function AlbumArt({ src, playing, pulse = 0.5 }: Props) {
  if (src) {
    return (
      <div className={`art ${playing ? "art-playing" : ""}`}>
        <img src={src} alt="" draggable={false} />
        {playing && <span className="art-glow" style={{ opacity: 0.22 + 0.4 * pulse }} />}
      </div>
    );
  }

  return (
    <div className={`mark ${playing ? "mark-on" : ""}`} title={playing ? "正在播放" : "已暂停"}>
      <svg viewBox="0 0 32 32" width="26" height="26" aria-hidden>
        {/* 中间一根高、两侧递减，像均衡器 */}
        <rect x="6" y="13" width="3.2" height="6" rx="1.6" fill="currentColor" opacity="0.55" />
        <rect x="12.4" y="9" width="3.2" height="14" rx="1.6" fill="currentColor" />
        <rect x="18.8" y="11.5" width="3.2" height="9" rx="1.6" fill="currentColor" opacity="0.8" />
        <rect x="25.2" y="14.5" width="3.2" height="3" rx="1.5" fill="currentColor" opacity="0.4" />
      </svg>
      <span className="mark-halo" style={{ opacity: playing ? 0.35 + 0.5 * pulse : 0 }} />
    </div>
  );
}

export default memo(AlbumArt);
