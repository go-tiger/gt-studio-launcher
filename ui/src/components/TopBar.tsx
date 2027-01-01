import { getCurrentWindow } from '@tauri-apps/api/window';
import { useEffect, useRef, useState } from 'react';
import logo from '../assets/logo.png';
import type { AccountInfo } from '../api';
import PlayerHead from './PlayerHead';
import { openLink, SUPPORT_URL, WEBSITE_URL } from '../lib';

export type View = 'home' | 'servers' | 'shots' | 'skins' | 'account' | 'settings';

type Controls = ReturnType<typeof getCurrentWindow>;

type Props = {
  view: View;
  onView: (view: View) => void;
  accounts: AccountInfo[];
  uuid: string;
  playing: boolean;
  appVersion: string;
  onSelectAccount: (uuid: string) => void;
  onAddAccount: () => void;
  onLogout: (uuid: string) => void;
  onOpenSettings: () => void;
  studioName?: string;
  onStudioLogout?: () => void;
};

const TABS: { view: View; label: string }[] = [
  { view: 'home', label: '플레이' },
  { view: 'servers', label: '서버 목록' },
  { view: 'shots', label: '스크린샷' },
  { view: 'skins', label: '스킨' },
];

function currentWindow(): Controls | null {
  try {
    return getCurrentWindow();
  } catch {
    return null;
  }
}

function useMaximized() {
  const [maximized, setMaximized] = useState(false);
  useEffect(() => {
    const win = currentWindow();
    if (!win) return;
    let unlisten: (() => void) | undefined;
    let alive = true;
    const sync = () => {
      win
        .isMaximized()
        .then((value) => alive && setMaximized(value))
        .catch(() => undefined);
    };
    sync();
    win
      .onResized(sync)
      .then((off) => {
        if (alive) unlisten = off;
        else off();
      })
      .catch(() => undefined);
    return () => {
      alive = false;
      unlisten?.();
    };
  }, []);
  return maximized;
}

function AccountMenu({
  accounts,
  uuid,
  playing,
  appVersion,
  onSelectAccount,
  onAddAccount,
  onLogout,
  onOpenSettings,
  studioName,
  onStudioLogout,
}: Omit<Props, 'view' | 'onView'>) {
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  const current = accounts.find((a) => a.uuid === uuid) ?? null;

  useEffect(() => {
    if (!open) return;
    const onDown = (event: MouseEvent) => {
      if (box.current && !box.current.contains(event.target as Node)) setOpen(false);
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') setOpen(false);
    };
    document.addEventListener('mousedown', onDown);
    document.addEventListener('keydown', onKey);
    return () => {
      document.removeEventListener('mousedown', onDown);
      document.removeEventListener('keydown', onKey);
    };
  }, [open]);

  const pick = (action: () => void) => () => {
    setOpen(false);
    action();
  };

  const quit = () => {
    const win = currentWindow();
    if (win) void win.close().catch(() => undefined);
  };

  return (
    <div className="topbar-account" ref={box}>
      <button
        type="button"
        className="topbar-me"
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen((value) => !value)}
      >
        {current ? (
          <>
            <PlayerHead uuid={current.uuid} name={current.username} className="topbar-avatar" size={64} />
            <span className="topbar-me-name">{current.username}</span>
          </>
        ) : (
          <span className="topbar-me-name topbar-me-guest">로그인 안 됨</span>
        )}
        <svg viewBox="0 0 10 10" aria-hidden="true" className="topbar-caret">
          <path d="M2 3.5l3 3 3-3" />
        </svg>
      </button>
      {open && (
        <div className="topbar-menu" role="menu">
          {accounts.map((account) => (
            <div key={account.uuid} className="topbar-menu-row">
              <button
                type="button"
                role="menuitem"
                className="topbar-menu-pick"
                disabled={playing && account.uuid !== uuid}
                onClick={pick(() => onSelectAccount(account.uuid))}
              >
                <PlayerHead uuid={account.uuid} name={account.username} className="topbar-avatar" size={64} />
                <span className="topbar-menu-name">{account.username}</span>
                {account.uuid === uuid && <span className="topbar-using">사용 중</span>}
              </button>
              <button
                type="button"
                className="topbar-menu-remove"
                aria-label={`${account.username} 계정 삭제`}
                disabled={playing}
                onClick={pick(() => onLogout(account.uuid))}
              >
                ✕
              </button>
            </div>
          ))}
          <button type="button" role="menuitem" className="topbar-menu-item" onClick={pick(onAddAccount)}>
            <span className="topbar-menu-ic" aria-hidden="true">
              +
            </span>
            {current ? '계정 추가' : '로그인'}
          </button>
          <div className="topbar-menu-sep" />
          <button type="button" role="menuitem" className="topbar-menu-item" onClick={pick(() => openLink(WEBSITE_URL))}>
            웹사이트 프로필<span className="topbar-menu-ext" aria-hidden="true">&#8599;</span>
          </button>
          <button type="button" role="menuitem" className="topbar-menu-item" onClick={pick(() => openLink(SUPPORT_URL))}>
            지원<span className="topbar-menu-ext" aria-hidden="true">&#8599;</span>
          </button>
          <div className="topbar-menu-sep" />
          <button type="button" role="menuitem" className="topbar-menu-item" onClick={pick(onOpenSettings)}>
            런처 설정
          </button>
          {current && (
            <button
              type="button"
              role="menuitem"
              className="topbar-menu-item"
              disabled={playing}
              onClick={pick(() => onLogout(uuid))}
            >
              마인크래프트 로그아웃
            </button>
          )}
          {onStudioLogout && (
            <button
              type="button"
              role="menuitem"
              className="topbar-menu-item"
              disabled={playing}
              onClick={pick(onStudioLogout)}
            >
              Discord 로그아웃{studioName ? ` (${studioName})` : ''}
            </button>
          )}
          <button type="button" role="menuitem" className="topbar-menu-item danger" onClick={pick(quit)}>
            닫기
          </button>
          <div className="topbar-menu-ver">
            <span>런처 버전</span>
            <span>{appVersion || '-'}</span>
          </div>
        </div>
      )}
    </div>
  );
}

export function WindowControls() {
  const maximized = useMaximized();

  const run = (action: (win: Controls) => Promise<void>) => () => {
    const win = currentWindow();
    if (win) action(win).catch(() => undefined);
  };

  return (
    <div className="titlebar-controls">
      <button type="button" aria-label="최소화" onClick={run((win) => win.minimize())}>
        <svg viewBox="0 0 10 10" aria-hidden="true">
          <path d="M0 5h10" />
        </svg>
      </button>
      <button
        type="button"
        aria-label={maximized ? '이전 크기로' : '최대화'}
        onClick={run((win) => win.toggleMaximize())}
      >
        {maximized ? (
          <svg viewBox="0 0 10 10" aria-hidden="true">
            <path d="M2.5 2.5h6v6h-6zM4 2.5V1h5v5H8" />
          </svg>
        ) : (
          <svg viewBox="0 0 10 10" aria-hidden="true">
            <path d="M1 1h8v8H1z" />
          </svg>
        )}
      </button>
      <button type="button" className="close" aria-label="닫기" onClick={run((win) => win.close())}>
        <svg viewBox="0 0 10 10" aria-hidden="true">
          <path d="M1 1l8 8M9 1L1 9" />
        </svg>
      </button>
    </div>
  );
}

export default function TopBar({ view, onView, ...account }: Props) {
  return (
    <header className="topbar" data-tauri-drag-region>
      <img className="topbar-logo" src={logo} alt="" draggable={false} />
      <nav className="topbar-tabs" aria-label="주 메뉴">
        {TABS.map((tab) => (
          <button
            key={tab.view}
            type="button"
            className={view === tab.view ? 'topbar-tab on' : 'topbar-tab'}
            aria-current={view === tab.view ? 'page' : undefined}
            onClick={() => onView(tab.view)}
          >
            {tab.label}
          </button>
        ))}
      </nav>
      <div className="topbar-fill" data-tauri-drag-region />
      <AccountMenu {...account} />
      <WindowControls />
    </header>
  );
}
