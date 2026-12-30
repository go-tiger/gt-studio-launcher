import { useCallback, useEffect, useRef, useState } from 'react';
import { relaunch } from '@tauri-apps/plugin-process';
import { check, type Update } from '@tauri-apps/plugin-updater';

export type UpdateState =
  | { status: 'idle' }
  | { status: 'checking' }
  | { status: 'uptodate' }
  | { status: 'available'; version: string; notes: string | null }
  | { status: 'downloading'; version: string; percent: number | null }
  | { status: 'error'; message: string };

export function useUpdater() {
  const [state, setState] = useState<UpdateState>({ status: 'idle' });
  const pending = useRef<Update | null>(null);
  const running = useRef(false);

  const checkNow = useCallback(async (silent: boolean) => {
    if (running.current) return;
    running.current = true;
    if (!silent) setState({ status: 'checking' });
    try {
      const update = await check();
      pending.current = update;
      if (update) {
        setState({ status: 'available', version: update.version, notes: update.body ?? null });
      } else if (!silent) {
        setState({ status: 'uptodate' });
      }
    } catch (e) {
      if (!silent) setState({ status: 'error', message: String(e) });
    } finally {
      running.current = false;
    }
  }, []);

  useEffect(() => {
    const timer = window.setTimeout(() => void checkNow(true), 3000);
    return () => window.clearTimeout(timer);
  }, [checkNow]);

  const install = useCallback(async () => {
    const update = pending.current;
    if (!update || running.current) return;
    running.current = true;
    let total = 0;
    let loaded = 0;
    setState({ status: 'downloading', version: update.version, percent: null });
    try {
      await update.downloadAndInstall((event) => {
        if (event.event === 'Started') {
          total = event.data.contentLength ?? 0;
        } else if (event.event === 'Progress') {
          loaded += event.data.chunkLength;
          setState({
            status: 'downloading',
            version: update.version,
            percent: total > 0 ? Math.min(100, Math.round((loaded * 100) / total)) : null,
          });
        }
      });
      await relaunch();
    } catch (e) {
      setState({ status: 'error', message: String(e) });
    } finally {
      running.current = false;
    }
  }, []);

  return { state, checkNow, install };
}
