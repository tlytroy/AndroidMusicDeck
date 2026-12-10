import { useCallback, useRef } from "react";

interface Props {
  value: number;
  max: number;
  onChange: (v: number) => void;
}

export default function VolumeControl({ value, max, onChange }: Props) {
  const timer = useRef<number | null>(null);
  const pending = useRef<number | null>(null);

  // 限流但补发：拖动过程中每 80ms 一次，松手前最后那个值一定会送出去
  const push = useCallback(
    (v: number) => {
      pending.current = v;
      if (timer.current !== null) return;
      onChange(v);
      pending.current = null;
      timer.current = window.setTimeout(() => {
        timer.current = null;
        if (pending.current !== null) push(pending.current);
      }, 80);
    },
    [onChange]
  );

  return (
    <div className="volume">
      <svg className="volume-icon" viewBox="0 0 24 24" width="15" height="15" aria-hidden>
        <path
          fill="currentColor"
          d="M4 9v6h4l5 4V5L8 9H4zm12.5 3a4.5 4.5 0 0 0-2.5-4v8a4.5 4.5 0 0 0 2.5-4z"
        />
      </svg>
      <input
        className="volume-slider"
        type="range"
        min={0}
        max={max || 150}
        value={value}
        onChange={(e) => push(Number(e.target.value))}
        style={
          {
            "--pct": `${(value / (max || 150)) * 100}%`,
          } as React.CSSProperties
        }
      />
    </div>
  );
}
