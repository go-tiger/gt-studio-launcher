import { useEffect, useRef } from 'react';
import type { ServerListItem } from '../api';
import { themeFor, versionText, webUrl } from '../lib';

function badgeOf(item: ServerListItem, isNew: boolean): { text: string; tone: string } | null {
  if (item.status === 'closed') return { text: '종료', tone: 'closed' };
  if (item.status === 'preparing') return { text: '준비 중', tone: 'preparing' };
  if (isNew) return { text: '새 서버', tone: 'new' };
  return null;
}

type Props = {
  item: ServerListItem;
  selected: boolean;
  large?: boolean;
  isNew?: boolean;
  onPick: () => void;
};

export default function ServerCard({ item, selected, large = false, isNew = false, onPick }: Props) {
  const theme = themeFor(item.server.slug);
  const ref = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (selected) ref.current?.scrollIntoView({ inline: 'nearest', block: 'nearest' });
  }, [selected]);
  const icon = webUrl(item.server.iconUrl);
  const image = webUrl(item.server.backgroundUrl);
  const background = image ? `url("${image.replace(/["\\]/g, encodeURIComponent)}") center / cover, ${theme.bg}` : theme.bg;
  return (
    <button
      ref={ref}
      type="button"
      className={`card${large ? ' large' : ''}${selected ? ' sel' : ''}`}
      style={{ background }}
      aria-pressed={selected}
      onClick={onPick}
    >
      {icon && <img className="card-icon" src={icon} alt="" onError={(e) => (e.currentTarget.style.display = 'none')} />}
      <span className="card-name">{item.server.name}</span>
      {badgeOf(item, isNew) && <span className={`card-badge ${badgeOf(item, isNew)?.tone}`}>{badgeOf(item, isNew)?.text}</span>}
      <span className="card-ver">{versionText(item)}</span>
      {large && item.server.description && <span className="card-desc">{item.server.description}</span>}
    </button>
  );
}
