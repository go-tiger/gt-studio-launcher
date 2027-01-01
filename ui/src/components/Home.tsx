import { useEffect, useRef, useState } from 'react';
import { api, type ServerListItem } from '../api';
import type { PlayState } from '../useLauncher';
import { needsUpdate, openLink, webUrl } from '../lib';
import HeroArt from './HeroArt';

type Props = {
  list: ServerListItem[];
  selected: ServerListItem | null;
  loading: boolean;
  failed: boolean;
  notes: string[];
  play: PlayState;
  hasAccount: boolean;
  logOpen: boolean;
  synced: Record<string, number>;
  onPlay: (slug: string) => void;
  onUpdate: (slug: string) => void;
  onCheckUpdate: (slug: string) => void;
  onVerify: (slug: string) => void;
  onClearCache: () => void;
  onError: (message: string) => void;
  onStop: () => void;
  onLogin: () => void;
  onRefresh: () => void;
  onToggleLog: () => void;
  onMods: () => void;
};

export default function Home(props: Props) {
  const { list, selected, loading, failed, notes, play, hasAccount, logOpen } = props;
  const [iconFailed, setIconFailed] = useState<string | null>(null);
  const [menuOpen, setMenuOpen] = useState(false);
  const menuBox = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!menuOpen) return;
    const onDown = (event: MouseEvent) => {
      if (menuBox.current && !menuBox.current.contains(event.target as Node)) setMenuOpen(false);
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') setMenuOpen(false);
    };
    document.addEventListener('mousedown', onDown);
    document.addEventListener('keydown', onKey);
    return () => {
      document.removeEventListener('mousedown', onDown);
      document.removeEventListener('keydown', onKey);
    };
  }, [menuOpen]);

  if (!selected) {
    return (
      <div className="home empty-home">
        <HeroArt slug="empty" backgroundUrl={null} />
        <div className="hero-text">
          {loading ? (
            <div className="skel-hero" role="status" aria-live="polite">
              <span className="sr-only">서버 목록을 불러오는 중</span>
              <div className="skel skel-title" aria-hidden="true" />
              <div className="skel skel-line" aria-hidden="true" />
              <div className="skel skel-button" aria-hidden="true" />
            </div>
          ) : (
            <h1>{failed ? '서버 목록을 불러오지 못했습니다' : '게시된 서버가 없습니다'}</h1>
          )}
          {!loading && !failed && <p className="sub">서버가 게시되면 이곳에 나타납니다.</p>}
          {!loading && failed && <p className="sub">연결 상태나 설정의 서버 주소를 확인해 주세요.</p>}
          {notes.map((note) => (
            <p key={note} className="sub">
              {note}
            </p>
          ))}
          <div className="links">
            <button type="button" className="link" onClick={props.onRefresh} disabled={loading}>
              새로고침
            </button>
          </div>
        </div>
      </div>
    );
  }

  const { server } = selected;
  const icon = webUrl(server.iconUrl);
  const busy = play.phase !== 'idle';
  const mine = busy && play.slug === server.slug;
  const otherBusy = busy && !mine;
  const playingName = busy ? (list.find((item) => item.server.slug === play.slug)?.server.name ?? '') : '';

  let action: { label: string; onClick: () => void; disabled?: boolean; stop?: boolean };
  if (mine) {
    action = { label: play.phase === 'running' ? '게임 끄기' : '취소', onClick: props.onStop, stop: true };
  } else if (otherBusy) {
    action = {
      label: `${playingName} ${play.phase === 'running' ? '끄기' : '취소'}`,
      onClick: props.onStop,
      stop: true,
    };
  } else if (!hasAccount) {
    action = { label: '로그인', onClick: props.onLogin };
  } else if (selected.status === 'closed') {
    action = { label: '종료된 서버', onClick: () => undefined, disabled: true };
  } else if (needsUpdate(selected, props.synced)) {
    action = { label: '업데이트', onClick: () => props.onUpdate(server.slug) };
  } else {
    action = { label: '플레이', onClick: () => props.onPlay(server.slug) };
  }

  const kicker = selected.status === 'closed' ? '종료' : selected.status === 'preparing' ? '준비 중' : '';
  const pick = (action: () => void) => () => {
    setMenuOpen(false);
    action();
  };
  const openFolder = () => {
    api.openLogsFolder(server.slug).catch((e) => props.onError(String(e)));
  };
  const openScreenshots = () => {
    api.openScreenshotsFolder(server.slug).catch((e) => props.onError(String(e)));
  };

  return (
    <div className="home">
      <HeroArt slug={server.slug} backgroundUrl={server.backgroundUrl} />
      <div className="shade" />

      {server.notice && (
        <aside className="notice" aria-label="서버 공지">
          <h2>공지</h2>
          <p>{server.notice}</p>
        </aside>
      )}

      <div className="hero-text">
        {kicker && <div className="kicker">{kicker}</div>}
        {notes.length > 0 && (
          <div className="chips">
            {notes.map((note) => (
              <span key={note} className="chip warn">
                {note}
              </span>
            ))}
          </div>
        )}
        <div className="title-row">
          {icon && iconFailed !== icon && (
            <img className="title-icon" src={icon} alt="" onError={() => setIconFailed(icon)} />
          )}
          <h1 className={server.name.length > 16 ? 'long' : undefined} title={server.name}>{server.name}</h1>
        </div>
        {selected.status === 'closed' && (
          <p className="status-line closed">
            이 서버는 종료되었습니다.{selected.statusMessage ? ` ${selected.statusMessage}` : ''}
          </p>
        )}
        {selected.status === 'preparing' && (
          <p className="status-line preparing">
            준비 중인 서버입니다. 운영자 계정에게만 보입니다.{selected.statusMessage ? ` ${selected.statusMessage}` : ''}
          </p>
        )}
        {server.description && <p className="sub">{server.description}</p>}
        {(server.discordUrl || server.homepageUrl) && (
          <div className="links">
            {server.discordUrl && (
              <button type="button" className="link" onClick={() => openLink(server.discordUrl)}>
                디스코드
              </button>
            )}
            {server.homepageUrl && (
              <button type="button" className="link" onClick={() => openLink(server.homepageUrl)}>
                홈페이지
              </button>
            )}
          </div>
        )}
        {busy && (
          <div className="progress" role="status">
            <div className="progress-label">
              <span>{otherBusy ? `${playingName}, ${play.label}` : play.label}</span>
              {play.percent !== null && <span>{play.percent}%</span>}
            </div>
            <div className="bar">
              <div style={{ width: `${play.percent ?? (play.phase === 'running' ? 100 : 0)}%` }} />
            </div>
          </div>
        )}
        <div className="actions">
          <button
            type="button"
            className={action.stop ? 'play stop' : 'play'}
            disabled={action.disabled}
            onClick={action.onClick}
          >
            {action.label}
          </button>
          <div className="more" ref={menuBox}>
            <button
              type="button"
              className="round"
              aria-label="더 보기"
              aria-haspopup="menu"
              aria-expanded={menuOpen}
              onClick={() => setMenuOpen((open) => !open)}
            >
              <span aria-hidden="true">&#8943;</span>
            </button>
            {menuOpen && (
              <div className="pop" role="menu">
                <button type="button" role="menuitem" className="pop-item" onClick={pick(props.onMods)}>
                  서버 설정
                </button>
                <div className="pop-sep" />
                <button
                  type="button"
                  role="menuitem"
                  className="pop-item"
                  disabled={busy}
                  onClick={pick(() => props.onCheckUpdate(server.slug))}
                >
                  업데이트 확인
                </button>
                <button
                  type="button"
                  role="menuitem"
                  className="pop-item"
                  disabled={busy || !hasAccount || selected.status === 'closed'}
                  onClick={pick(() => props.onVerify(server.slug))}
                >
                  파일 검사
                </button>
                <button
                  type="button"
                  role="menuitem"
                  className="pop-item"
                  disabled={busy}
                  onClick={pick(props.onClearCache)}
                >
                  캐시 지우기
                </button>
                <div className="pop-sep" />
                <button type="button" role="menuitem" className="pop-item" onClick={pick(props.onToggleLog)}>
                  {logOpen ? '실행 기록 닫기' : '실행 기록 보기'}
                </button>
                <button type="button" role="menuitem" className="pop-item" onClick={pick(openScreenshots)}>
                  스크린샷 폴더
                </button>
                <button type="button" role="menuitem" className="pop-item" onClick={pick(openFolder)}>
                  게임 폴더 열기
                </button>
                <div className="pop-sep" />
                <button
                  type="button"
                  role="menuitem"
                  className="pop-item"
                  disabled={!server.discordUrl}
                  title={server.discordUrl ? undefined : '이 서버에 문의 채널이 등록되어 있지 않아요'}
                  onClick={pick(() => openLink(server.discordUrl))}
                >
                  문제 신고<span className="pop-ext" aria-hidden="true">&#8599;</span>
                </button>
              </div>
            )}
          </div>
        </div>
      </div>

    </div>
  );
}
