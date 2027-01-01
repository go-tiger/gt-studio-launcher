import type { Fetched, ServerListItem } from '../api';
import { needsUpdate } from '../lib';
import { RefreshIcon } from './icons';
import ServerCard from './ServerCard';

type Props = {
  servers: Fetched<ServerListItem[]> | null;
  selectedSlug: string | null;
  newSlugs?: string[];
  synced?: Record<string, number>;
  loading: boolean;
  onPick: (slug: string) => void;
  onRefresh: () => void;
};

export default function ServersView({ servers, selectedSlug, newSlugs = [], synced = {}, loading, onPick, onRefresh }: Props) {
  const list = servers?.value ?? [];
  return (
    <div className="page">
      <div className="page-head">
        <h1>서버</h1>
        <button type="button" className="ghost" onClick={onRefresh} disabled={loading}>
          <RefreshIcon />
          {loading ? '불러오는 중' : '새로고침'}
        </button>
      </div>
      {servers?.from_cache && <p className="note">오프라인이라 마지막으로 받은 목록을 보여 줍니다.</p>}
      {servers?.warning && <p className="note">{servers.warning}</p>}
      {!loading && list.length === 0 && <p className="note">게시된 서버가 없습니다.</p>}
      <div className="grid" aria-busy={loading && list.length === 0}>
        {loading && list.length === 0 && (
          <>
            <span className="sr-only" role="status">
              서버 목록을 불러오는 중
            </span>
            {[0, 1, 2, 3, 4, 5].map((index) => (
              <div key={index} className="skel skel-card" aria-hidden="true" />
            ))}
          </>
        )}
        {list.map((item) => (
          <ServerCard
            key={item.server.slug}
            item={item}
            large
            isNew={newSlugs.includes(item.server.slug)}
            update={needsUpdate(item, synced)}
            selected={item.server.slug === selectedSlug}
            onPick={() => onPick(item.server.slug)}
          />
        ))}
      </div>
    </div>
  );
}
