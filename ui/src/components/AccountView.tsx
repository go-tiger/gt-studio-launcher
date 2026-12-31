import type { AccountInfo, LoginPrompt } from '../api';
import PlayerHead from './PlayerHead';
import { openUrl } from '@tauri-apps/plugin-opener';

type Props = {
  accounts: AccountInfo[];
  uuid: string;
  prompt: LoginPrompt | null;
  playing: boolean;
  onSelect: (uuid: string) => void;
  onLogin: () => void;
  onDismiss: () => void;
  onLogout: (uuid: string) => void;
};

export default function AccountView({ accounts, uuid, prompt, playing, onSelect, onLogin, onDismiss, onLogout }: Props) {
  return (
    <div className="page">
      <div className="page-head">
        <h1>계정</h1>
        <button type="button" className="primary" onClick={onLogin} disabled={prompt !== null}>
          Microsoft 로그인
        </button>
      </div>

      {prompt && (
        <section className="panel" role="status">
          <h2>로그인 코드</h2>
          <p>브라우저에서 아래 주소를 열고 코드를 입력하세요. 로그인이 끝나면 이 창이 자동으로 바뀝니다.</p>
          <div className="code">{prompt.user_code}</div>
          <div className="row">
            <button type="button" className="ghost" onClick={() => void navigator.clipboard.writeText(prompt.user_code)}>
              코드 복사
            </button>
            <button type="button" className="ghost" onClick={() => void openUrl(prompt.verification_uri)}>
              브라우저에서 열기
            </button>
            <button type="button" className="ghost" onClick={onDismiss}>
              닫기
            </button>
          </div>
          <p className="note">{prompt.verification_uri}</p>
        </section>
      )}

      {accounts.length === 0 && !prompt && (
        <p className="note">로그인한 계정이 없습니다. 멤버 전용 서버는 로그인해야 목록에 나타납니다.</p>
      )}
      <ul className="accounts">
        {accounts.map((account) => (
          <li key={account.uuid} className={account.uuid === uuid ? 'account on' : 'account'}>
            <PlayerHead uuid={account.uuid} name={account.username} className="avatar" size={96} />
            <div className="account-main">
              <strong>{account.username}</strong>
              <span className="note">{account.uuid}</span>
            </div>
            {account.uuid === uuid ? (
              <span className="chip">사용 중</span>
            ) : (
              <button type="button" className="ghost" onClick={() => onSelect(account.uuid)} disabled={playing}>
                사용
              </button>
            )}
            <button type="button" className="ghost" onClick={() => onLogout(account.uuid)} disabled={playing}>
              로그아웃
            </button>
          </li>
        ))}
      </ul>
    </div>
  );
}
