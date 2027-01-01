import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { api, type Screenshot, type ServerListItem } from '../api';
import { RefreshIcon } from './icons';

type Props = {
  servers: ServerListItem[];
  names?: Record<string, string>;
  selectedSlug: string | null;
  onError: (message: string) => void;
};

function mimeOf(name: string): string {
  return /\.jpe?g$/i.test(name) ? 'image/jpeg' : 'image/png';
}

const urlCache = new Map<string, string>();

function keyOf(shot: Screenshot): string {
  return `${shot.slug}/${shot.name}/${shot.modified}`;
}

function ShotImage({ shot, eager = false, onFail }: { shot: Screenshot; eager?: boolean; onFail?: () => void }) {
  const holder = useRef<HTMLSpanElement>(null);
  const key = keyOf(shot);
  const [url, setUrl] = useState(urlCache.get(key) ?? '');
  const [failed, setFailed] = useState(false);
  const [visible, setVisible] = useState(eager);

  useEffect(() => {
    if (visible || url) return;
    const node = holder.current;
    if (!node) return;
    const watcher = new IntersectionObserver((entries) => {
      if (entries.some((entry) => entry.isIntersecting)) {
        setVisible(true);
        watcher.disconnect();
      }
    });
    watcher.observe(node);
    return () => watcher.disconnect();
  }, [visible, url]);

  useEffect(() => {
    if (!visible || url) return;
    let alive = true;
    api
      .screenshotImage(shot.slug, shot.name)
      .then((bytes) => {
        const made = URL.createObjectURL(new Blob([bytes], { type: mimeOf(shot.name) }));
        urlCache.set(key, made);
        if (alive) setUrl(made);
      })
      .catch(() => {
        if (alive) setFailed(true);
        onFail?.();
      });
    return () => {
      alive = false;
    };
  }, [visible, url, shot, key, onFail]);

  return (
    <span ref={holder} className="shot-img">
      {url ? <img src={url} alt="" /> : failed ? <span className="note">불러오지 못했어요</span> : null}
    </span>
  );
}

function dayText(seconds: number): string {
  if (!seconds) return '';
  return new Date(seconds * 1000).toLocaleDateString('ko-KR', { month: 'long', day: 'numeric' });
}

function fullText(seconds: number): string {
  if (!seconds) return '';
  return new Date(seconds * 1000).toLocaleString('ko-KR', {
    year: 'numeric',
    month: 'long',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  });
}

export default function ScreenshotsView({ servers, names = {}, selectedSlug, onError }: Props) {
  const [shots, setShots] = useState<Screenshot[] | null>(null);
  const [filter, setFilter] = useState('all');
  const [viewing, setViewing] = useState<number | null>(null);

  const load = useCallback(() => {
    urlCache.forEach((url) => URL.revokeObjectURL(url));
    urlCache.clear();
    api
      .listScreenshots()
      .then(setShots)
      .catch((e) => {
        setShots([]);
        onError(String(e));
      });
  }, [onError]);

  useEffect(() => {
    load();
  }, [load]);

  const nameOf = useCallback(
    (slug: string) => servers.find((item) => item.server.slug === slug)?.server.name ?? names[slug] ?? slug,
    [servers, names],
  );

  const slugs = useMemo(() => [...new Set((shots ?? []).map((shot) => shot.slug))], [shots]);
  const active = filter === 'all' || slugs.includes(filter) ? filter : 'all';
  const visible = useMemo(
    () => (shots ?? []).filter((shot) => active === 'all' || shot.slug === active),
    [shots, active],
  );

  const folderSlug = active !== 'all' ? active : (selectedSlug ?? slugs[0] ?? null);
  const openFolder = () => {
    if (folderSlug) api.openScreenshotsFolder(folderSlug).catch((e) => onError(String(e)));
  };

  useEffect(() => {
    if (viewing === null) return;
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') setViewing(null);
      else if (event.key === 'ArrowRight') setViewing((i) => (i === null ? i : Math.min(visible.length - 1, i + 1)));
      else if (event.key === 'ArrowLeft') setViewing((i) => (i === null ? i : Math.max(0, i - 1)));
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [viewing, visible.length]);

  const current = viewing !== null ? visible[viewing] : null;

  return (
    <div className="page shots-page">
      <div className="page-head">
        <h1>스크린샷</h1>
        <span className="note">게임에서 F2로 찍은 사진이에요</span>
        <div className="grow" />
        <button type="button" className="ghost" onClick={openFolder} disabled={!folderSlug}>
          폴더 열기
        </button>
        <button type="button" className="ghost" onClick={load} aria-label="새로고침">
          <RefreshIcon />
        </button>
      </div>

      {shots !== null && slugs.length > 0 && (
        <div className="shots-filter" role="group" aria-label="서버 선택">
          <button type="button" className={active === 'all' ? 'on' : ''} onClick={() => setFilter('all')}>
            전체
          </button>
          {slugs.map((slug) => (
            <button key={slug} type="button" className={active === slug ? 'on' : ''} onClick={() => setFilter(slug)}>
              {nameOf(slug)}
            </button>
          ))}
        </div>
      )}

      {shots === null && <p className="note">불러오는 중이에요</p>}
      {shots !== null && shots.length === 0 && (
        <p className="note">아직 스크린샷이 없어요. 게임 안에서 F2를 누르면 이곳에 모여요.</p>
      )}

      <div className="shots-grid">
        {visible.map((shot, index) => (
          <button
            key={shot.path}
            type="button"
            className="shot"
            aria-label={`${nameOf(shot.slug)} 스크린샷 ${dayText(shot.modified)}`}
            onClick={() => setViewing(index)}
          >
            <ShotImage shot={shot} />
            <span className="shot-date">{dayText(shot.modified)}</span>
          </button>
        ))}
      </div>

      {current && (
        <div className="shot-view" role="dialog" aria-modal="true" aria-label="스크린샷 보기" onClick={() => setViewing(null)}>
          <div className="shot-full" onClick={(event) => event.stopPropagation()}>
            <ShotImage key={keyOf(current)} shot={current} eager />
          </div>
          <div className="shot-cap" onClick={(event) => event.stopPropagation()}>
            <span>
              {nameOf(current.slug)}, {fullText(current.modified)}
            </span>
            <span className="note">
              {viewing! + 1} / {visible.length}
            </span>
            <button type="button" className="ghost" onClick={() => setViewing(null)}>
              닫기
            </button>
          </div>
        </div>
      )}
    </div>
  );
}
