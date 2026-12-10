import { memo } from "react";

interface Props {
  src: string | null;
  playing: boolean;
  pulse: number;
}

/** 封面：没有图就退化成一块渐变 + 音符，不留空洞。 */
function AlbumArt({ src, playing, pulse }: Props) {
  return (
    <div className={`art ${playing ? "art-playing" : ""}`}>
      {src ? (
        <img src={src} alt="" draggable={false} />
      ) : (
        <div className="art-fallback">
          <svg viewBox="0 0 24 24" width="26" height="26" aria-hidden>
            <path
              fill="currentColor"
              d="M12 3v10.55A4 4 0 1 0 14 17V7h4V3h-6z"
            />
          </svg>
        </div>
      )}
      {playing && (
        <span className="art-glow" style={{ opacity: 0.25 + 0.45 * pulse }} />
      )}
    </div>
  );
}

export default memo(AlbumArt);
