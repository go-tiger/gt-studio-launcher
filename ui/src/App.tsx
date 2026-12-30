import { useCallback, useEffect, useRef, useState } from 'react';
import {
  api,
  onLauncherEvent,
  type AccountInfo,
  type Fetched,
  type LoginPrompt,
  type Manifest,
  type ServerListItem,
  type Settings,
  type UiEvent,
} from './api';

type Progress = { label: string; percent: number | null };

const LOADER_NAMES = { fabric: 'Fabric', forge: 'Forge', neoforge: 'NeoForge' };

function percentOf(size: number, total: number): number | null {
  return total > 0 ? Math.min(100, Math.round((size * 100) / total)) : null;
}

export function App() {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [apiInput, setApiInput] = useState('');
  const [servers, setServers] = useState<Fetched<ServerListItem[]> | null>(null);
  const [accounts, setAccounts] = useState<AccountInfo[]>([]);
  const [selected, setSelected] = useState('');
  const [prompt, setPrompt] = useState<LoginPrompt | null>(null);
  const [busy, setBusy] = useState(false);
  const [progress, setProgress] = useState<Progress | null>(null);
  const [logs, setLogs] = useState<string[]>([]);
  const [error, setError] = useState('');
  const [openSlug, setOpenSlug] = useState('');
  const [manifest, setManifest] = useState<Manifest | null>(null);
  const logEnd = useRef<HTMLDivElement>(null);

  const log = useCallback((line: string) => {
    setLogs((prev) => [...prev.slice(-199), line]);
  }, []);

  const loadAccounts = useCallback(async () => {
    const list = await api.accounts();
    setAccounts(list);
    setSelected((current) =>
      list.some((a) => a.uuid === current) ? current : (list[0]?.uuid ?? ''),
    );
  }, []);

  const loadServers = useCallback(async (uuid: string | null) => {
    setError('');
    try {
      setServers(await api.listServers(uuid));
    } catch (e) {
      setServers(null);
      setError(String(e));
    }
  }, []);

  useEffect(() => {
    api.getSettings().then((s) => {
      setSettings(s);
      setApiInput(s.api_base);
    });
    loadAccounts();
  }, [loadAccounts]);

  useEffect(() => {
    loadServers(selected || null);
  }, [loadServers, selected]);

  useEffect(() => {
    const handle = (event: UiEvent) => {
      if (event.kind === 'login') {
        setPrompt(null);
        if (event.error) setError(event.error);
        else log(`로그인: ${event.account?.username ?? ''}`);
        loadAccounts();
      } else if (event.kind === 'idle') {
        setBusy(false);
        setProgress(null);
        if (event.error) {
          setError(event.error);
          log(`오류: ${event.error}`);
        }
      } else {
        const play = event.event;
        if (play.kind === 'phase') {
          setProgress({ label: play.name, percent: null });
          log(play.name);
        } else if (play.kind === 'sync') {
          const sync = play.event;
          if (sync.kind === 'download') {
            setProgress({
              label: `모드 받는 중 ${sync.count}/${sync.total_count}`,
              percent: percentOf(sync.size, sync.total_size),
            });
          } else if (sync.kind === 'verifying') {
            setProgress({ label: '파일 확인 중', percent: percentOf(sync.done, sync.total) });
          }
        } else if (play.kind === 'game') {
          const game = play.event;
          if (game.kind === 'step') {
            setProgress({ label: game.name, percent: null });
            log(game.name);
          } else {
            setProgress({
              label: `게임 파일 ${game.count}/${game.total_count}`,
              percent: percentOf(game.size, game.total_size),
            });
          }
        } else if (play.kind === 'started') {
          setProgress({ label: '게임 실행 중', percent: null });
          log(`게임 시작 (pid ${play.pid})`);
        } else {
          log(play.success ? '게임이 종료되었습니다' : `게임이 비정상 종료되었습니다 (${play.code ?? '?'})`);
        }
      }
    };
    const unlisten = onLauncherEvent(handle);
    return () => {
      unlisten.then((fn) => fn());
    };
  }, [log, loadAccounts]);

  useEffect(() => {
    logEnd.current?.scrollIntoView({ block: 'end' });
  }, [logs]);

  const saveApi = async () => {
    try {
      setSettings(await api.setApiBase(apiInput));
      await loadServers(selected || null);
    } catch (e) {
      setError(String(e));
    }
  };

  const login = async () => {
    setError('');
    try {
      setPrompt(await api.beginLogin());
    } catch (e) {
      setError(String(e));
    }
  };

  const play = async (slug: string) => {
    setError('');
    setBusy(true);
    setLogs([]);
    try {
      await api.play(slug, selected);
    } catch (e) {
      setBusy(false);
      setError(String(e));
    }
  };

  const toggleDetails = async (slug: string) => {
    if (openSlug === slug) {
      setOpenSlug('');
      return;
    }
    try {
      const fetched = await api.getManifest(slug, selected || null);
      setManifest(fetched.value);
      setOpenSlug(slug);
    } catch (e) {
      setError(String(e));
    }
  };

  const setOptional = async (slug: string, path: string, enabled: boolean) => {
    setSettings(await api.setOptional(slug, path, enabled));
  };

  const isEnabled = (slug: string, file: Manifest['files'][number]) =>
    settings?.optional[slug]?.[file.path] ?? file.requirement === 'optional_on';

  return (
    <main>
      <header>
        <h1>GT Launcher</h1>
        <div className="row">
          <input value={apiInput} onChange={(e) => setApiInput(e.target.value)} spellCheck={false} />
          <button onClick={saveApi} disabled={apiInput === settings?.api_base}>
            서버 주소 저장
          </button>
        </div>
      </header>

      {error && <div className="error">{error}</div>}

      <section>
        <h2>계정</h2>
        <div className="row">
          {accounts.length > 0 && (
            <select value={selected} onChange={(e) => setSelected(e.target.value)}>
              {accounts.map((a) => (
                <option key={a.uuid} value={a.uuid}>
                  {a.username}
                </option>
              ))}
            </select>
          )}
          <button onClick={login} disabled={prompt !== null}>
            Microsoft 로그인
          </button>
          {selected && (
            <button
              onClick={async () => {
                await api.logout(selected);
                await loadAccounts();
              }}
              disabled={busy}
            >
              로그아웃
            </button>
          )}
        </div>
        {prompt && (
          <div className="prompt">
            <div>
              브라우저에서 <b>{prompt.verification_uri}</b> 를 열고 아래 코드를 입력하세요.
            </div>
            <div className="code">{prompt.user_code}</div>
            <button onClick={() => navigator.clipboard.writeText(prompt.user_code)}>코드 복사</button>
          </div>
        )}
      </section>

      <section>
        <h2>
          서버 <button onClick={() => loadServers(selected || null)}>새로고침</button>
          {servers?.from_cache && <span className="note">오프라인: 마지막으로 받은 목록</span>}
          {servers?.warning && <span className="note">{servers.warning}</span>}
        </h2>
        {servers?.value.length === 0 && <p>게시된 서버가 없습니다.</p>}
        {servers?.value.map((item) => (
          <article key={item.server.slug}>
            <div className="row between">
              <div>
                <strong>{item.server.name}</strong>
                <span className="note">
                  {item.game.minecraftVersion} {LOADER_NAMES[item.game.loader.type]} 리비전 {item.revision}
                </span>
                {item.server.description && <div>{item.server.description}</div>}
              </div>
              <div className="row">
                <button onClick={() => toggleDetails(item.server.slug)}>모드</button>
                <button onClick={() => play(item.server.slug)} disabled={busy || !selected}>
                  플레이
                </button>
              </div>
            </div>
            {openSlug === item.server.slug && manifest && (
              <ul>
                {manifest.files.map((file) => (
                  <li key={file.path}>
                    <label>
                      <input
                        type="checkbox"
                        checked={file.requirement === 'required' || isEnabled(item.server.slug, file)}
                        disabled={file.requirement === 'required'}
                        onChange={(e) => setOptional(item.server.slug, file.path, e.target.checked)}
                      />
                      {file.fileName}
                      {file.requirement !== 'required' && <span className="note">선택</span>}
                    </label>
                  </li>
                ))}
                {manifest.files.length === 0 && <li>추가 파일이 없습니다.</li>}
              </ul>
            )}
          </article>
        ))}
      </section>

      {(busy || progress) && (
        <section>
          <div className="row between">
            <span>{progress?.label ?? '준비 중'}</span>
            <button onClick={() => api.stop()}>{progress?.label === '게임 실행 중' ? '게임 끄기' : '취소'}</button>
          </div>
          <div className="bar">
            <div style={{ width: `${progress?.percent ?? 0}%` }} />
          </div>
        </section>
      )}

      {logs.length > 0 && (
        <pre className="log">
          {logs.join('\n')}
          <div ref={logEnd} />
        </pre>
      )}
    </main>
  );
}
