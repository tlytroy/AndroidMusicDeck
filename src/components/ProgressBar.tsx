interface Props {
  position: number;
  duration: number;
}

/** 底部 2px 进度线。dumpsys 拿不到时长时 duration=0，整条不渲染。 */
export default function ProgressBar({ position, duration }: Props) {
  if (!duration || duration <= 0) return null;
  const ratio = Math.min(1, Math.max(0, position / duration));
  return (
    <div className="progress">
      <div className="progress-fill" style={{ width: `${ratio * 100}%` }} />
    </div>
  );
}
