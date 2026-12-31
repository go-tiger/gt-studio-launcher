import { useEffect, useState } from 'react';
import { api, type AccountInfo, type JavaChoice, type ServerListItem, type Settings, type SystemMemory } from '../api';
import { openLink, SUPPORT_URL, WEBSITE_URL } from '../lib';
import MemoryChips, { gbText } from './MemoryChips';
import DiagnosticsPanel from './DiagnosticsPanel';
import type { UpdateState } from '../useUpdater';

type Props = {
  settings: Settings | null;
  servers: ServerListItem[];
  defaultApiBase: string;
  appVersion: string;
  update: UpdateState;
  updateBlocked: boolean;
  accounts: AccountInfo[];
  onLogoutAll: () => void;
  onSettings: (settings: Settings) => void;
  onError: (message: string) => void;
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

const WINDOW_SIZES: [number, number][] = [
  [1280, 720],
  [1600, 900],
  [1920, 1080],
  [2560, 1440],
];

const JAVA_CHOICES: [JavaChoice, string][] = [
  ['auto', '자동'],
  ['bundled', '런처가 받는 자바'],
  ['system', '이 PC의 자바'],
];

export default function SettingsView(props: Props) {
  const { settings, defaultApiBase, appVersion, update, updateBlocked, accounts } = props;
  const onSave = props.onSave;
  const current = settings?.api_base ?? '';
  const [dataPath, setDataPath] = useState('');
  const [system, setSystem] = useState<SystemMemory | null>(null);
  const [confirmWipe, setConfirmWipe] = useState(false);

  const display = settings?.display ?? { fullscreen: false, width: 1280, height: 720 };
  const changeDisplay = (fullscreen: boolean, width: number, height: number) =>
    void api.setDisplay(fullscreen, width, height).then(props.onSettings).catch((e) => props.onError(String(e)));

  useEffect(() => {
    api.dataFolder().then(setDataPath).catch(() => undefined);
    api.systemMemory().then(setSystem).catch(() => undefined);
  }, []);

  return (
    <div className="page cfg">
      <div className="page-head">
        <h1>런처 설정</h1>
        <span className="note">런처 전체에 적용돼요. 서버별 값은 서버 설정에서 바꿔요.</span>
      </div>
      <div className="cfg-grid">
        <section className="cfg-card">
          <h2>런처 업데이트</h2>
          <div className="cfg-kv">
            <span>현재 버전</span>
            <code>{appVersion || '-'}</code>
          </div>
          {update.status !== 'idle' && <p className="note">{updateText(update)}</p>}
          {update.status === 'available' && updateBlocked && (
            <p className="note">게임을 끄거나 받기를 마친 뒤에 업데이트할 수 있어요.</p>
          )}
          <div className="row">
            <button
              type="button"
              className="ghost"
              onClick={props.onCheckUpdate}
              disabled={update.status === 'checking' || update.status === 'downloading'}
            >
              지금 확인
            </button>
            {update.status === 'available' && (
              <button type="button" className="primary" onClick={props.onInstallUpdate} disabled={updateBlocked}>
                지금 업데이트
              </button>
            )}
          </div>
        </section>

        <section className="cfg-card">
          <h2>저장 위치</h2>
          <code className="cfg-path">{dataPath || '-'}</code>
          <p className="note">게임 폴더, 모드 보관소, 로그가 모두 이 아래에 있어요.</p>
          <div className="row">
            <button
              type="button"
              className="ghost"
              onClick={() => void api.openDataFolder().catch(() => undefined)}
              disabled={!dataPath}
            >
              폴더 열기
            </button>
          </div>
        </section>

        <section className="cfg-card cfg-wide">
          <h2>게임 메모리</h2>
          <p className="note">
            서버 설정에서 따로 고르지 않은 서버에 적용돼요.
            {system?.total_mb ? ` 이 PC의 메모리는 ${gbText(system.total_mb)}예요.` : ''}
          </p>
          <MemoryChips
            chosen={settings?.default_memory ?? null}
            defaultLabel="서버 권장"
            system={system}
            onChange={(value) =>
              void api.setDefaultMemory(value).then(props.onSettings).catch((e) => props.onError(String(e)))
            }
          />
        </section>

        <section className="cfg-card cfg-wide">
          <h2>게임 화면</h2>
          <p className="note">다음에 게임을 시작할 때부터 적용돼요.</p>
          <div className="sd-chips" role="group" aria-label="게임 화면">
            {WINDOW_SIZES.map(([w, h]) => (
              <button
                key={w}
                type="button"
                className={!display.fullscreen && display.width === w && display.height === h ? 'on' : ''}
                onClick={() => changeDisplay(false, w, h)}
              >
                {w} x {h}
              </button>
            ))}
            <button
              type="button"
              className={display.fullscreen ? 'on' : ''}
              onClick={() => changeDisplay(true, display.width, display.height)}
            >
              전체 화면
            </button>
          </div>
        </section>

        <section className="cfg-card cfg-wide">
          <h2>자바</h2>
          <p className="note">게임을 실행할 자바를 정해요. 잘 모르면 자동이 가장 무난해요.</p>
          <div className="sd-chips" role="group" aria-label="자바">
            {JAVA_CHOICES.map(([id, label]) => (
              <button
                key={id}
                type="button"
                className={(settings?.java ?? 'auto') === id ? 'on' : ''}
                onClick={() =>
                  void api.setJava(id).then(props.onSettings).catch((e) => props.onError(String(e)))
                }
              >
                {label}
              </button>
            ))}
          </div>
          <p className="note">자동은 런처가 받는 자바를 먼저 쓰고, 안 되면 이 PC에 설치된 자바를 써요.</p>
        </section>

        <section className="cfg-card cfg-wide">
          <h2>서버 연결</h2>
          <p className="note">서버 목록과 모드 정보를 받아 오는 주소예요. 바꾸면 목록을 다시 불러와요.</p>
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

        <section className="cfg-card">
          <h2>계정 보안</h2>
          <p className="note">
            로그인 정보는 파일이 아니라 Windows 자격 증명 관리자에 보관해요. 계정 목록 파일에는 이름만 남아요.
          </p>
          {accounts.length === 0 ? (
            <p className="note">로그인한 계정이 없어요.</p>
          ) : confirmWipe ? (
            <div className="row">
              <span className="note">{accounts.length}개 계정에서 모두 로그아웃할까요?</span>
              <button
                type="button"
                className="ghost danger"
                onClick={() => {
                  setConfirmWipe(false);
                  props.onLogoutAll();
                }}
              >
                로그아웃
              </button>
              <button type="button" className="ghost" onClick={() => setConfirmWipe(false)}>
                취소
              </button>
            </div>
          ) : (
            <div className="row">
              <button type="button" className="ghost danger" onClick={() => setConfirmWipe(true)} disabled={updateBlocked}>
                모든 계정에서 로그아웃
              </button>
            </div>
          )}
        </section>

        <section className="cfg-card">
          <h2>정보</h2>
          <div className="cfg-kv">
            <span>라이선스</span>
            <code>Apache-2.0</code>
          </div>
          <div className="row">
            <button type="button" className="ghost" onClick={() => openLink(WEBSITE_URL)}>
              웹사이트
            </button>
            <button type="button" className="ghost" onClick={() => openLink(SUPPORT_URL)}>
              지원
            </button>
          </div>
        </section>

        <div className="cfg-wide">
          <DiagnosticsPanel servers={props.servers} />
        </div>
      </div>
    </div>
  );
}
