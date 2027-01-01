import { useEffect, useRef, useState, type ReactNode } from 'react';

type Props = {
  kind: 'info' | 'error';
  duration: number;
  onClose: () => void;
  children: ReactNode;
};

export default function Toast({ kind, duration, onClose, children }: Props) {
  const [paused, setPaused] = useState(false);
  const close = useRef(onClose);
  close.current = onClose;

  useEffect(() => {
    if (paused) return;
    const timer = window.setTimeout(() => close.current(), duration);
    return () => window.clearTimeout(timer);
  }, [paused, duration]);

  return (
    <div
      className={kind === 'error' ? 'toast auto' : 'toast info auto'}
      role={kind === 'error' ? 'alert' : 'status'}
      title="클릭하면 바로 닫혀요"
      onMouseEnter={() => setPaused(true)}
      onMouseLeave={() => setPaused(false)}
      onClick={() => close.current()}
    >
      {children}
    </div>
  );
}
