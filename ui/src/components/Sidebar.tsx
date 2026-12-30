import type { ReactNode } from 'react';
import { initialOf } from '../lib';
import { HomeIcon, ServersIcon, SettingsIcon, UserIcon } from './icons';

export type View = 'home' | 'servers' | 'account' | 'settings';

type Props = {
  view: View;
  onView: (view: View) => void;
  username: string | null;
};

function NavButton({
  active,
  label,
  onClick,
  children,
}: {
  active: boolean;
  label: string;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <button type="button" className={active ? 'nav on' : 'nav'} aria-current={active ? 'page' : undefined} onClick={onClick}>
      {children}
      {label}
    </button>
  );
}

export default function Sidebar({ view, onView, username }: Props) {
  return (
    <nav className="sidebar" aria-label="주 메뉴">
      <div className="logo" aria-hidden="true">
        GT
      </div>
      <NavButton active={view === 'home'} label="홈" onClick={() => onView('home')}>
        <HomeIcon />
      </NavButton>
      <NavButton active={view === 'servers'} label="서버" onClick={() => onView('servers')}>
        <ServersIcon />
      </NavButton>
      <div className="grow" />
      <NavButton active={view === 'account'} label="계정" onClick={() => onView('account')}>
        <UserIcon />
      </NavButton>
      <NavButton active={view === 'settings'} label="설정" onClick={() => onView('settings')}>
        <SettingsIcon />
      </NavButton>
      <div className="me" title={username ?? '로그인하지 않음'}>
        {username ? initialOf(username) : '?'}
      </div>
    </nav>
  );
}
