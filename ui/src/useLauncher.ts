import { useCallback, useEffect, useRef, useState } from 'react';
import {
  api,
  onLauncherEvent,
  type AccountInfo,
  type ServerList,
  type LoginPrompt,
  type Settings,
  type UiEvent,
} from './api';
import { forgetSkins } from './components/skinStore';
import { needsUpdate, percentOf } from './lib';

export type PlayState =
  | { phase: 'idle' }
  | { phase: 'preparing' | 'running'; slug: string; label: string; percent: number | null };

const SELECTED_KEY = 'gt-launcher:selected';

function savedSlug(): string {
  try {
    return localStorage.getItem(SELECTED_KEY) ?? '';
  } catch {
    return '';
  }
}

export function useLauncher() {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [defaultApiBase, setDefaultApiBase] = useState('');
  const [servers, setServers] = useState<ServerList | null>(null);
  const [loadingServers, setLoadingServers] = useState(true);
  const [newSlugs, setNewSlugs] = useState<string[]>([]);
  const [accounts, setAccounts] = useState<AccountInfo[]>([]);
  const [accountsReady, setAccountsReady] = useState(false);
  const [uuid, setUuid] = useState('');
  const [slug, setSlug] = useState(savedSlug);
  const [prompt, setPrompt] = useState<LoginPrompt | null>(null);
  const [play, setPlay] = useState<PlayState>({ phase: 'idle' });
  const [logs, setLogs] = useState<string[]>([]);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const [preview, setPreview] = useState(false);
  const request = useRef(0);
  const playing = useRef('');

  const log = useCallback((line: string) => {
    setLogs((prev) => [...prev.slice(-199), line]);
  }, []);

  const loadAccounts = useCallback(async () => {
    try {
      const list = await api.accounts();
      setAccounts(list);
      setUuid((current) => (list.some((a) => a.uuid === current) ? current : (list[0]?.uuid ?? '')));
    } catch (e) {
      setError(String(e));
    } finally {
      setAccountsReady(true);
    }
  }, []);

  const loadServers = useCallback(async (forUuid: string): Promise<ServerList | null> => {
    const id = ++request.current;
    setLoadingServers(true);
    let done = false;
    if (forUuid) {
      api
        .listPublicServers()
        .then((preview) => {
          if (done || id !== request.current) return;
          setServers(preview);
          setPreview(true);
        })
        .catch(() => undefined);
    }
    try {
      const fetched = await api.listServers(forUuid || null);
      done = true;
      if (id !== request.current) return null;
      setServers(fetched);
      setPreview(false);
      if (fetched.new_slugs.length > 0) setNewSlugs(fetched.new_slugs);
      setError('');
      return fetched;
    } catch (e) {
      done = true;
      if (id !== request.current) return null;
      setServers(null);
      setPreview(false);
      setError(String(e));
      return null;
    } finally {
      if (id === request.current) setLoadingServers(false);
    }
  }, []);

  useEffect(() => {
    api.getSettings().then(setSettings).catch((e) => setError(String(e)));
    api.defaultApiBase().then(setDefaultApiBase).catch(() => undefined);
    void loadAccounts();
  }, [loadAccounts]);

  useEffect(() => {
    if (!accountsReady) return;
    void loadServers(uuid);
  }, [accountsReady, uuid, loadServers]);

  useEffect(() => {
    if (!notice) return;
    const timer = setTimeout(() => setNotice(''), 4000);
    return () => clearTimeout(timer);
  }, [notice]);

  const lastPhase = useRef<PlayState['phase']>('idle');
  useEffect(() => {
    if (lastPhase.current !== 'idle' && play.phase === 'idle' && accountsReady) void loadServers(uuid);
    lastPhase.current = play.phase;
  }, [play.phase, accountsReady, uuid, loadServers]);

  useEffect(() => {
    const handle = (event: UiEvent) => {
      if (event.kind === 'login') {
        setPrompt(null);
        if (event.error) setError(event.error);
        else log(`로그인: ${event.account?.username ?? ''}`);
        void loadAccounts();
      } else if (event.kind === 'idle') {
        playing.current = '';
        setPlay({ phase: 'idle' });
        if (event.error) {
          setError(event.error);
          log(`오류: ${event.error}`);
        }
      } else {
        const ev = event.event;
        const current = playing.current;
        const next = (label: string, percent: number | null, phase: 'preparing' | 'running' = 'preparing') =>
          setPlay({ phase, slug: current, label, percent });
        if (ev.kind === 'phase') {
          next(ev.name, null);
          log(ev.name);
          if (ev.name.startsWith('파일 검사를 마쳤습니다') || ev.name.startsWith('게임 파일을 초기화했습니다')) setNotice(ev.name);
        } else if (ev.kind === 'sync') {
          const sync = ev.event;
          if (sync.kind === 'download') {
            next(`모드 받는 중 ${sync.count}/${sync.total_count}`, percentOf(sync.size, sync.total_size));
          } else if (sync.kind === 'verifying') {
            next('파일 확인 중', percentOf(sync.done, sync.total));
          }
        } else if (ev.kind === 'game') {
          const game = ev.event;
          if (game.kind === 'step') {
            next(game.name, null);
            log(game.name);
          } else {
            next(`게임 파일 ${game.count}/${game.total_count}`, percentOf(game.size, game.total_size));
          }
        } else if (ev.kind === 'started') {
          next('게임 실행 중', null, 'running');
          log(`게임 시작 (pid ${ev.pid})`);
        } else {
          log(ev.success ? '게임이 종료되었습니다' : `게임이 비정상 종료되었습니다 (${ev.code ?? '?'}). 설정의 문제 해결에서 로그를 볼 수 있습니다`);
        }
      }
    };
    const unlisten = onLauncherEvent(handle);
    return () => {
      void unlisten.then((fn) => fn());
    };
  }, [log, loadAccounts]);

  const synced = servers?.synced ?? {};
  const list = servers?.value ?? [];
  const found = list.find((item) => item.server.slug === slug);
  const selected = found ?? (preview && slug ? null : (list[0] ?? null));

  const selectSlug = useCallback((next: string) => {
    setSlug(next);
    try {
      localStorage.setItem(SELECTED_KEY, next);
    } catch {
      return;
    }
  }, []);

  const startPlay = useCallback(
    async (target: string, mode: 'play' | 'update' | 'verify' | 'reset' = 'play') => {
      setError('');
      setLogs([]);
      playing.current = target;
      setPlay({ phase: 'preparing', slug: target, label: '준비 중', percent: null });
      try {
        await (mode === 'update'
          ? api.updateServer(target, uuid)
          : mode === 'verify'
            ? api.verifyServer(target, uuid)
            : mode === 'reset'
              ? api.resetServer(target, uuid)
              : api.play(target, uuid));
      } catch (e) {
        playing.current = '';
        setPlay({ phase: 'idle' });
        setError(String(e));
      }
    },
    [uuid],
  );

  const checkUpdate = useCallback(
    async (target: string) => {
      setNotice('');
      const fetched = await loadServers(uuid);
      if (!fetched) return;
      if (fetched.from_cache || fetched.warning) {
        setNotice('서버에 연결하지 못했어요. 마지막으로 받은 정보를 보여 줘요');
        return;
      }
      const item = fetched.value.find((entry) => entry.server.slug === target);
      setNotice(item && needsUpdate(item, fetched.synced) ? '새 업데이트가 있어요' : '최신 상태예요');
    },
    [loadServers, uuid],
  );

  const clearCaches = useCallback(async () => {
    try {
      const count = await api.clearCaches();
      setNotice(count > 0 ? '캐시를 지웠어요. 다음 실행에서 파일을 다시 확인해요' : '지울 캐시가 없어요');
    } catch (e) {
      setError(String(e));
    }
  }, []);

  const startLogin = useCallback(async () => {
    setError('');
    try {
      setPrompt(await api.beginLogin());
    } catch (e) {
      setError(String(e));
    }
  }, []);

  const logout = useCallback(
    async (target: string) => {
      try {
        await api.logout(target);
        forgetSkins(target);
      } catch (e) {
        setError(String(e));
      }
      await loadAccounts();
    },
    [loadAccounts],
  );

  const saveApiBase = useCallback(
    async (base: string) => {
      try {
        setSettings(await api.setApiBase(base));
        await loadServers(uuid);
      } catch (e) {
        setError(String(e));
      }
    },
    [loadServers, uuid],
  );

  const resetApiBase = useCallback(async () => {
    try {
      setSettings(await api.resetApiBase());
      await loadServers(uuid);
    } catch (e) {
      setError(String(e));
    }
  }, [loadServers, uuid]);

  return {
    settings,
    defaultApiBase,
    resetApiBase,
    setSettings,
    servers,
    list,
    selected,
    loadingServers,
    newSlugs,
    synced,
    dismissNew: () => setNewSlugs([]),
    accounts,
    uuid,
    setUuid,
    prompt,
    dismissPrompt: () => setPrompt(null),
    play,
    logs,
    clearLogs: () => setLogs([]),
    error,
    setError,
    setNotice,
    selectSlug,
    startPlay,
    startUpdate: (target: string) => startPlay(target, 'update'),
    startVerify: (target: string) => startPlay(target, 'verify'),
    startReset: (target: string) => startPlay(target, 'reset'),
    checkUpdate,
    clearCaches,
    notice,
    dismissNotice: () => setNotice(''),
    stop: () => void api.stop(),
    startLogin,
    logout,
    saveApiBase,
    refresh: () => loadServers(uuid),
  };
}

export type Launcher = ReturnType<typeof useLauncher>;
