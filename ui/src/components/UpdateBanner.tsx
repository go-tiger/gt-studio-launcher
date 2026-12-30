import type { UpdateState } from '../useUpdater';

type Props = {
  state: UpdateState;
  blocked: boolean;
  onInstall: () => void;
};

export default function UpdateBanner({ state, blocked, onInstall }: Props) {
  if (state.status !== 'available' && state.status !== 'downloading') return null;

  return (
    <div className="update-banner" role="status">
      {state.status === 'available' ? (
        <>
          <span>
            새 버전 {state.version}이 있습니다.
            {blocked && ' 게임을 끄거나 받기를 마친 뒤에 업데이트할 수 있습니다.'}
          </span>
          <button type="button" className="primary" onClick={onInstall} disabled={blocked}>
            지금 업데이트
          </button>
        </>
      ) : (
        <span>
          {state.version} 받는 중{state.percent !== null ? ` ${state.percent}%` : ''}. 끝나면 런처가 다시 시작됩니다.
        </span>
      )}
    </div>
  );
}
