import { useState } from 'react';
import type { ServerListItem, Settings } from '../api';
import DiagnosticsPanel from './DiagnosticsPanel';
import type { UpdateState } from '../useUpdater';

type Props = {
  settings: Settings | null;
  servers: ServerListItem[];
  defaultApiBase: string;
  appVersion: string;
  update: UpdateState;
  updateBlocked: boolean;
  onSave: (base: string) => void;
  onReset: () => void;
  onCheckUpdate: () => void;
  onInstallUpdate: () => void;
};

function updateText(update: UpdateState): string {
  switch (update.status) {
    case 'checking':
      return '확인하는 중';
    case 'uptodate':
      return '최신 버전입니다.';
    case 'available':
      return `새 버전 ${update.version}이 있습니다.`;
    case 'downloading':
      return `${update.version} 받는 중${update.percent !== null ? ` ${update.percent}%` : ''}`;
    case 'error':
      return `확인하지 못했습니다. ${update.message}`;
    default:
      return '';
  }
}

function ApiAddressForm({ current, onSave }: { current: string; onSave: (base: string) => void }) {
  const [value, setValue] = useState(current);
  return (
    <form
      className="row"
      onSubmit={(event) => {
        event.preventDefault();
        onSave(value.trim());
      }}
    >
      <input
        className="input"
        value={value}
        onChange={(event) => setValue(event.target.value)}
        spellCheck={false}
        aria-label="서버 주소"
      />
      <button type="submit" className="primary" disabled={value.trim() === current || value.trim() === ''}>
        저장
      </button>
    </form>
  );
}

export default function SettingsView(props: Props) {
  const { settings, defaultApiBase, appVersion, update, updateBlocked } = props;
  const onSave = props.onSave;
  const current = settings?.api_base ?? '';

  return (
    <div className="page">
      <div className="page-head">
        <h1>설정</h1>
      </div>
      <section className="panel">
        <h2>런처 버전</h2>
        <p>
          GT Studio Launcher {appVersion}
        </p>
        <div className="row">
          <button
            type="button"
            className="ghost"
            onClick={props.onCheckUpdate}
            disabled={update.status === 'checking' || update.status === 'downloading'}
          >
            업데이트 확인
          </button>
          {update.status === 'available' && (
            <button type="button" className="primary" onClick={props.onInstallUpdate} disabled={updateBlocked}>
              지금 업데이트
            </button>
          )}
        </div>
        {update.status !== 'idle' && <p className="note">{updateText(update)}</p>}
        {update.status === 'available' && updateBlocked && (
          <p className="note">게임을 끄거나 받기를 마친 뒤에 업데이트할 수 있습니다.</p>
        )}
      </section>
      <section className="panel">
        <h2>서버 주소</h2>
        <p className="note">서버 목록과 모드 정보를 받아 오는 GT Studio 주소입니다.</p>
        <ApiAddressForm key={current} current={current} onSave={onSave} />
        {defaultApiBase && current !== defaultApiBase && (
          <div className="row">
            <button type="button" className="ghost" onClick={props.onReset}>
              기본 주소로 되돌리기
            </button>
            <span className="note">{defaultApiBase}</span>
          </div>
        )}
      </section>
      <DiagnosticsPanel servers={props.servers} />
    </div>
  );
}
