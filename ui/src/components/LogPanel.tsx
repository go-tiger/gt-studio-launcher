import { useEffect, useRef } from 'react';

type Props = {
  logs: string[];
  onClear: () => void;
  onClose: () => void;
};

export default function LogPanel({ logs, onClear, onClose }: Props) {
  const end = useRef<HTMLDivElement>(null);

  useEffect(() => {
    end.current?.scrollIntoView({ block: 'end' });
  }, [logs]);

  return (
    <aside className="log-panel" aria-label="로그">
      <div className="page-head">
        <h2>로그</h2>
        <div className="row">
          <button type="button" className="ghost" onClick={onClear} disabled={logs.length === 0}>
            비우기
          </button>
          <button type="button" className="ghost" onClick={onClose}>
            닫기
          </button>
        </div>
      </div>
      <pre>
        {logs.length === 0 ? '아직 기록이 없습니다.' : logs.join('\n')}
        <div ref={end} />
      </pre>
    </aside>
  );
}
