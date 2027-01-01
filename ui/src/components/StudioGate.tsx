import { useEffect, useState } from 'react';
import logo from '../assets/logo.png';
import { openLink } from '../lib';
import type { StudioFlow } from '../useStudio';
import { WindowControls } from './TopBar';

type Props = {
  flow: StudioFlow;
  onBegin: () => void;
  onCancel: () => void;
};

function remainingText(expiresAt: number, now: number): string {
  const seconds = Math.max(0, Math.ceil((expiresAt - now) / 1000));
  const minutes = Math.floor(seconds / 60);
  return `${minutes}분 ${String(seconds % 60).padStart(2, '0')}초`;
}

export default function StudioGate({ flow, onBegin, onCancel }: Props) {
  const [now, setNow] = useState(() => Date.now());

  useEffect(() => {
    if (flow.phase !== 'waiting') return;
    const timer = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(timer);
  }, [flow.phase]);

  return (
    <div className="frame">
      <header className="topbar" data-tauri-drag-region>
        <img className="topbar-logo" src={logo} alt="" draggable={false} />
        <div className="topbar-fill" data-tauri-drag-region />
        <WindowControls />
      </header>
      <main className="gate" aria-live="polite">
        <div className="gate-card">
          <img className="gate-logo" src={logo} alt="" draggable={false} />
          <h1>GT Studio 로그인</h1>

          {(flow.phase === 'idle' || flow.phase === 'expired' || flow.phase === 'error') && (
            <>
              <p className="gate-note">
                런처를 쓰려면 Discord 계정으로 로그인해야 해요. 이름과 프로필 사진만 받아요.
                {flow.phase === 'expired' && ' 코드가 만료됐어요. 다시 시작해 주세요.'}
              </p>
              {flow.phase === 'error' && <p className="gate-error">로그인을 시작하지 못했어요. {flow.message}</p>}
              <button type="button" className="primary gate-button" onClick={onBegin}>
                Discord로 로그인
              </button>
            </>
          )}

          {flow.phase === 'starting' && <p className="gate-note">로그인 코드를 받는 중</p>}

          {flow.phase === 'waiting' && (
            <>
              <p className="gate-note">브라우저가 열렸어요. 아래 코드가 같은지 확인하고 Discord로 로그인한 뒤 승인해 주세요.</p>
              <p className="gate-code" aria-label={`로그인 코드 ${flow.code}`}>
                {flow.code}
              </p>
              <p className="gate-wait">승인을 기다리는 중 ({remainingText(flow.expiresAt, now)} 남음)</p>
              <div className="gate-actions">
                <button type="button" className="ghost" onClick={() => openLink(flow.url)}>
                  브라우저 다시 열기
                </button>
                <button type="button" className="ghost" onClick={onCancel}>
                  취소
                </button>
              </div>
            </>
          )}
        </div>
      </main>
    </div>
  );
}
