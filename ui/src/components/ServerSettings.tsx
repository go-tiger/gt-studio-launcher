import { useEffect, useState } from 'react';
import { api, type DisplaySettings, type JavaChoice, type Manifest, type ServerListItem, type Settings, type SystemMemory } from '../api';
import { initialOf, versionText, webUrl } from '../lib';
import { DEFAULT_DISPLAY, DisplayChips, displayText, javaText } from './ChoiceChips';
import JavaPicker from './JavaPicker';
import MemoryChips, { gbText } from './MemoryChips';
import DiagnosticsPanel from './DiagnosticsPanel';

type Props = {
  item: ServerListItem;
  uuid: string;
  settings: Settings | null;
  busy: boolean;
  canReset: boolean;
  onSettings: (settings: Settings) => void;
  onError: (message: string) => void;
  onReset: (slug: string) => void;
  onClose: () => void;
};

type Tab = 'mods' | 'memory' | 'display' | 'java' | 'fix';

const TABS: { id: Tab; label: string }[] = [
  { id: 'mods', label: '모드' },
  { id: 'memory', label: '메모리' },
  { id: 'display', label: '화면' },
  { id: 'java', label: '자바' },
  { id: 'fix', label: '문제 해결' },
];

type State = { status: 'loading' } | { status: 'ready'; manifest: Manifest } | { status: 'error' };

function Switch({ checked, disabled, label, onChange }: { checked: boolean; disabled?: boolean; label: string; onChange: (value: boolean) => void }) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      className="tgl"
      disabled={disabled}
      onClick={() => onChange(!checked)}
    />
  );
}

export default function ServerSettings({ item, uuid, settings, busy, canReset, onSettings, onError, onReset, onClose }: Props) {
  const slug = item.server.slug;
  const [tab, setTab] = useState<Tab>('mods');
  const [state, setState] = useState<State>({ status: 'loading' });
  const [system, setSystem] = useState<SystemMemory | null>(null);
  const [reqOpen, setReqOpen] = useState(false);
  const [confirmReset, setConfirmReset] = useState(false);
  const icon = webUrl(item.server.iconUrl);

  useEffect(() => {
    let alive = true;
    api
      .getManifest(slug, uuid || null)
      .then((fetched) => alive && setState({ status: 'ready', manifest: fetched.value }))
      .catch((e) => {
        if (!alive) return;
        setState({ status: 'error' });
        onError(String(e));
      });
    return () => {
      alive = false;
    };
  }, [slug, uuid, onError]);

  useEffect(() => {
    let alive = true;
    api
      .systemMemory()
      .then((value) => alive && setSystem(value))
      .catch(() => alive && setSystem(null));
    return () => {
      alive = false;
    };
  }, []);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [onClose]);

  const isEnabled = (path: string, requirement: string) => settings?.optional[slug]?.[path] ?? requirement === 'optional_on';

  const toggle = async (path: string, enabled: boolean) => {
    try {
      onSettings(await api.setOptional(slug, path, enabled));
    } catch (e) {
      onError(String(e));
    }
  };

  const changeMemory = async (value: number | null) => {
    try {
      onSettings(await api.setMemory(slug, value));
    } catch (e) {
      onError(String(e));
    }
  };

  const changeDisplay = async (value: DisplaySettings | null) => {
    try {
      onSettings(await api.setServerDisplay(slug, value));
    } catch (e) {
      onError(String(e));
    }
  };

  const changeJava = async (value: JavaChoice | null) => {
    try {
      onSettings(await api.setServerJava(slug, value));
    } catch (e) {
      onError(String(e));
    }
  };

  const commonDisplay = settings?.display ?? DEFAULT_DISPLAY;
  const commonJava = settings?.java ?? 'auto';
  const chosen = settings?.memory?.[slug] ?? null;
  const recommended = state.status === 'ready' ? state.manifest.memory.maxMb : null;
  const limit = system?.max_allowed_mb ?? null;
  const common = settings?.default_memory ?? null;
  const followLabel = common
    ? `공통 설정 따르기 (${gbText(common)})`
    : recommended
      ? `공통 설정 따르기 (서버 권장 ${gbText(recommended)})`
      : '공통 설정 따르기 (서버 권장)';

  const files = state.status === 'ready' ? state.manifest.files : [];
  const optional = files.filter((file) => file.requirement !== 'required');
  const required = files.filter((file) => file.requirement === 'required');
  const managed = state.status === 'ready' ? state.manifest.managedDirs : [];

  return (
    <div className="sbackdrop" onMouseDown={(event) => event.target === event.currentTarget && onClose()}>
      <aside className="sdrawer" role="dialog" aria-modal="true" aria-label={`${item.server.name} 서버 설정`}>
        <div className="sd-head">
          {icon ? (
            <img className="sd-icon" src={icon} alt="" />
          ) : (
            <span className="sd-icon sd-fallback">{initialOf(item.server.name)}</span>
          )}
          <div className="sd-title">
            <h2>{item.server.name}</h2>
            <span className="note">{versionText(item)}</span>
          </div>
          <button type="button" className="ghost" onClick={onClose} aria-label="닫기">
            ✕
          </button>
        </div>
        <div className="sd-tabs" role="tablist">
          {TABS.map((entry) => (
            <button
              key={entry.id}
              type="button"
              role="tab"
              aria-selected={tab === entry.id}
              className={tab === entry.id ? 'on' : ''}
              onClick={() => setTab(entry.id)}
            >
              {entry.label}
            </button>
          ))}
        </div>

        <div className="sd-body">
          {tab === 'mods' && (
            <>
              {state.status === 'loading' && <p className="note">불러오는 중이에요</p>}
              {state.status === 'error' && <p className="note">목록을 불러오지 못했어요.</p>}
              {state.status === 'ready' && files.length === 0 && <p className="note">추가 파일이 없어요.</p>}
              {optional.length > 0 && <div className="sd-label">선택 모드</div>}
              {optional.map((file) => (
                <div key={file.path} className="sd-item">
                  <div className="sd-text">
                    <b>{file.fileName}</b>
                    <span className="note">{file.path}</span>
                  </div>
                  <Switch
                    checked={isEnabled(file.path, file.requirement)}
                    label={`${file.fileName} 켜기`}
                    onChange={(value) => void toggle(file.path, value)}
                  />
                </div>
              ))}
              {required.length > 0 && (
                <>
                  <div className="sd-label">필수 파일, 항상 켜져 있어요</div>
                  <button type="button" className="sd-item sd-group" onClick={() => setReqOpen((open) => !open)} aria-expanded={reqOpen}>
                    <div className="sd-text">
                      <b>
                        {required[0].fileName}
                        {required.length > 1 ? ` 외 ${required.length - 1}개` : ''}
                      </b>
                      <span className="note">서버 접속에 필요해요. 눌러서 모두 보기</span>
                    </div>
                    <span className="note">잠김</span>
                  </button>
                  {reqOpen &&
                    required.map((file) => (
                      <div key={file.path} className="sd-item sd-sub">
                        <div className="sd-text">
                          <b>{file.fileName}</b>
                        </div>
                        <span className="note">잠김</span>
                      </div>
                    ))}
                </>
              )}
            </>
          )}

          {tab === 'memory' && (
            <>
              <div className="sd-label">게임 메모리</div>
              <MemoryChips chosen={chosen} defaultLabel={followLabel} system={system} onChange={(v) => void changeMemory(v)} />
              <p className="note">
                {system?.total_mb
                  ? `이 PC의 메모리는 ${gbText(system.total_mb)}이고, 게임에는 최대 ${gbText(limit ?? system.total_mb)}까지 줄 수 있어요. `
                  : ''}
                너무 크게 잡으면 오히려 느려질 수 있어요. 공통 값은 런처 설정에서 바꿔요.
              </p>
            </>
          )}

          {tab === 'display' && (
            <>
              <div className="sd-label">게임 화면</div>
              <DisplayChips
                value={settings?.server_display?.[slug] ?? null}
                base={commonDisplay}
                followLabel={`공통 설정 따르기 (${displayText(commonDisplay)})`}
                onChange={(value) => void changeDisplay(value)}
              />
              <p className="note">다음에 게임을 시작할 때부터 적용돼요. 공통 값은 런처 설정에서 바꿔요.</p>
            </>
          )}

          {tab === 'java' && (
            <>
              <div className="sd-label">자바</div>
              <JavaPicker
                value={settings?.server_java?.[slug] ?? null}
                base={commonJava}
                followLabel={`공통 설정 따르기 (${javaText(commonJava)})`}
                onError={onError}
                onChange={(value) => void changeJava(value)}
              />
              <p className="note">공통 값은 런처 설정에서 바꿔요.</p>
            </>
          )}

          {tab === 'fix' && (
            <>
              <DiagnosticsPanel servers={[item]} fixedSlug={slug} embedded />
              <div className="sd-label">게임 파일</div>
              <div className="sd-item sd-danger">
                <div className="sd-text">
                  <b>게임 파일 초기화</b>
                  <span className="note">
                    {managed.length > 0 ? `${managed.join(', ')} 폴더를 지우고` : '서버가 관리하는 폴더를 지우고'} 서버 파일을 다시 받아요.
                    월드와 스크린샷은 지우지 않아요. 되돌릴 수 없어요.
                  </span>
                </div>
                {!confirmReset && (
                  <button type="button" className="ghost danger" disabled={busy || !canReset || state.status !== 'ready'} onClick={() => setConfirmReset(true)}>
                    초기화
                  </button>
                )}
              </div>
              {confirmReset && (
                <div className="row">
                  <span className="note">정말 초기화할까요?</span>
                  <button
                    type="button"
                    className="ghost danger"
                    onClick={() => {
                      setConfirmReset(false);
                      onReset(slug);
                    }}
                  >
                    지우고 다시 받기
                  </button>
                  <button type="button" className="ghost" onClick={() => setConfirmReset(false)}>
                    취소
                  </button>
                </div>
              )}
              {!canReset && <p className="note">로그인한 계정이 있고 종료되지 않은 서버에서만 초기화할 수 있어요.</p>}
            </>
          )}
        </div>
        <div className="sd-foot">
          <button type="button" className="primary" onClick={onClose}>
            닫기
          </button>
        </div>
      </aside>
    </div>
  );
}
