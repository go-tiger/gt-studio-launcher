import { useCallback, useEffect, useRef, useState } from 'react';
import { api, type StudioUser } from './api';
import { openLink } from './lib';

export type StudioAuth = { status: 'loading' } | { status: 'out' } | { status: 'in'; user: StudioUser };

export type StudioFlow =
  | { phase: 'idle' }
  | { phase: 'starting' }
  | { phase: 'waiting'; code: string; url: string; expiresAt: number }
  | { phase: 'expired' }
  | { phase: 'error'; message: string };

const MAX_POLL_FAILURES = 5;

export function useStudio() {
  const [auth, setAuth] = useState<StudioAuth>({ status: 'loading' });
  const [flow, setFlow] = useState<StudioFlow>({ phase: 'idle' });
  const timer = useRef<number | null>(null);
  const run = useRef(0);

  const stopPolling = useCallback(() => {
    run.current += 1;
    if (timer.current !== null) {
      window.clearTimeout(timer.current);
      timer.current = null;
    }
  }, []);

  useEffect(() => {
    let alive = true;
    api
      .studioState()
      .then((saved) => {
        if (!alive) return;
        if (!saved.logged_in || !saved.user) {
          setAuth({ status: 'out' });
          return;
        }
        setAuth({ status: 'in', user: saved.user });
        api
          .studioVerify()
          .then((checked) => {
            if (!alive) return;
            if (!checked.logged_in || !checked.user) setAuth({ status: 'out' });
            else setAuth({ status: 'in', user: checked.user });
          })
          .catch(() => undefined);
      })
      .catch(() => alive && setAuth({ status: 'out' }));
    return () => {
      alive = false;
    };
  }, []);

  useEffect(() => stopPolling, [stopPolling]);

  const begin = useCallback(async () => {
    stopPolling();
    const mine = run.current;
    setFlow({ phase: 'starting' });
    let started;
    try {
      started = await api.studioBegin();
    } catch (e) {
      if (mine === run.current) setFlow({ phase: 'error', message: String(e) });
      return;
    }
    if (mine !== run.current) return;
    const expiresAt = Date.now() + started.expires_in * 1000;
    setFlow({ phase: 'waiting', code: started.user_code, url: started.url, expiresAt });
    openLink(started.url);

    let failures = 0;
    const tick = async () => {
      if (mine !== run.current) return;
      if (Date.now() >= expiresAt) {
        setFlow({ phase: 'expired' });
        return;
      }
      try {
        const reply = await api.studioPoll(started.device_code);
        if (mine !== run.current) return;
        failures = 0;
        if (reply.status === 'approved' && reply.user) {
          setFlow({ phase: 'idle' });
          setAuth({ status: 'in', user: reply.user });
          return;
        }
        if (reply.status === 'expired') {
          setFlow({ phase: 'expired' });
          return;
        }
      } catch (e) {
        if (mine !== run.current) return;
        failures += 1;
        if (failures >= MAX_POLL_FAILURES) {
          setFlow({ phase: 'error', message: String(e) });
          return;
        }
      }
      timer.current = window.setTimeout(() => void tick(), Math.max(2, started.interval) * 1000);
    };
    timer.current = window.setTimeout(() => void tick(), Math.max(2, started.interval) * 1000);
  }, [stopPolling]);

  const cancel = useCallback(() => {
    stopPolling();
    setFlow({ phase: 'idle' });
  }, [stopPolling]);

  const logout = useCallback(async () => {
    stopPolling();
    await api.studioLogout().catch(() => undefined);
    setFlow({ phase: 'idle' });
    setAuth({ status: 'out' });
  }, [stopPolling]);

  return { auth, flow, begin, cancel, logout };
}
