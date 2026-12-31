import { useCallback, useEffect, useState } from 'react';
import { api, type LibrarySkin, type SkinProfile } from '../api';
import SkinViewer from './SkinViewer';
import SkinEditor, { type SkinDraft } from './SkinEditor';
import { SkinCanvas, toNumbers } from './skinDraw';
import { CACHE_MS, cache, fetchTexture, libraryImages, loadLibraryImage, pixelKey, type Loaded } from './skinStore';

type Props = {
  uuid: string | null;
  onError: (message: string) => void;
  onNotice: (message: string) => void;
};

type Editing = { id: string | null; draft: SkinDraft };

export default function SkinsView({ uuid, onError, onNotice }: Props) {
  const [profile, setProfile] = useState<SkinProfile | null>(null);
  const [current, setCurrent] = useState<Loaded | null>(null);
  const [capeImages, setCapeImages] = useState<Record<string, HTMLImageElement>>({});
  const [library, setLibrary] = useState<LibrarySkin[]>([]);
  const [thumbs, setThumbs] = useState<Record<string, Loaded>>({});
  const [editing, setEditing] = useState<Editing | null>(null);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState('');

  const apply = useCallback(async (next: SkinProfile, key: string) => {
    setProfile(next);
    const old = cache.get(key)?.textures;
    const textures = new Map<string, Loaded>();
    const grab = async (url: string): Promise<Loaded | null> => {
      const known = old?.get(url) ?? textures.get(url);
      const loaded = known ?? (await fetchTexture(url).catch(() => null));
      if (loaded) textures.set(url, loaded);
      return loaded;
    };
    setCurrent(next.skin ? await grab(next.skin.url) : null);
    const capes: Record<string, HTMLImageElement> = {};
    await Promise.all(
      next.capes.map(async (cape) => {
        const loaded = await grab(cape.url);
        if (loaded) capes[cape.id] = loaded.image;
      }),
    );
    setCapeImages(capes);
    cache.set(key, { profile: next, textures, at: Date.now() });
  }, []);

  const loadLibrary = useCallback(async () => {
    if (!uuid) return;
    try {
      const list = await api.listLibrarySkins(uuid);
      setLibrary(list);
      const next: Record<string, Loaded> = {};
      await Promise.all(
        list.map(async (entry) => {
          const loaded = await loadLibraryImage(uuid, entry.id);
          if (!loaded) return;
          next[entry.id] = loaded;
        }),
      );
      setThumbs(next);
    } catch (e) {
      onError(String(e));
    }
  }, [uuid, onError]);

  const load = useCallback(
    async (force = false) => {
      if (!uuid) return;
      const cached = cache.get(uuid);
      if (!force && cached && Date.now() - cached.at < CACHE_MS) {
        await apply(cached.profile, uuid);
        return;
      }
      setLoading(true);
      setFailed('');
      try {
        await apply(await api.skinProfile(uuid), uuid);
      } catch (e) {
        setFailed(String(e));
      } finally {
        setLoading(false);
      }
    },
    [uuid, apply],
  );

  useEffect(() => {
    setProfile(null);
    setCurrent(null);
    setLibrary([]);
    setThumbs({});
    setEditing(null);
    setSelectedId(null);
    void load();
    void loadLibrary();
  }, [load, loadLibrary]);

  const guard = async (work: () => Promise<void>) => {
    setBusy(true);
    try {
      await work();
    } catch (e) {
      onError(String(e));
    } finally {
      setBusy(false);
    }
  };

  const activeCapeId = profile?.capes.find((cape) => cape.active)?.id ?? null;

  const useSkin = async (bytes: Uint8Array, slim: boolean, cape: string | null) => {
    if (!uuid) return;
    let next = await api.uploadSkin(uuid, slim, toNumbers(bytes));
    const owned = cape === null || next.capes.some((entry) => entry.id === cape);
    const wanted = owned ? cape : null;
    const nowCape = next.capes.find((entry) => entry.active)?.id ?? null;
    if (wanted !== nowCape) next = await api.setCape(uuid, wanted);
    await apply(next, uuid);
  };

  const inLibrary = (() => {
    if (!current || !profile?.skin) return true;
    const key = pixelKey(current.image);
    return library.some((entry) => {
      const thumb = thumbs[entry.id];
      return thumb && entry.slim === profile.skin?.slim && pixelKey(thumb.image) === key;
    });
  })();

  const addCurrent = () =>
    guard(async () => {
      if (!uuid || !current || !profile?.skin) return;
      await api.saveLibrarySkin(uuid, null, '', profile.skin.slim, activeCapeId, toNumbers(current.bytes));
      await loadLibrary();
      onNotice('라이브러리에 추가했습니다');
    });

  const openNew = () =>
    setEditing({
      id: null,
      draft: { name: '', slim: false, cape: activeCapeId, bytes: null, image: null },
    });

  const openEdit = (entry: LibrarySkin) => {
    const thumb = thumbs[entry.id];
    setEditing({
      id: entry.id,
      draft: {
        name: entry.name,
        slim: entry.slim,
        cape: entry.cape ?? null,
        bytes: thumb?.bytes ?? null,
        image: thumb?.image ?? null,
      },
    });
  };

  const saveDraft = (draft: SkinDraft, use: boolean) =>
    guard(async () => {
      if (!uuid || !editing || !draft.image || !draft.bytes) return;
      const changedFile = draft.bytes !== thumbs[editing.id ?? '']?.bytes;
      const saved = await api.saveLibrarySkin(
        uuid,
        editing.id,
        draft.name,
        draft.slim,
        draft.cape,
        editing.id === null || changedFile ? toNumbers(draft.bytes) : null,
      );
      if (editing.id) libraryImages.delete(`${uuid}/${editing.id}`);
      if (use) await useSkin(draft.bytes, saved.slim, saved.cape ?? null);
      await loadLibrary();
      setEditing(null);
      onNotice(use ? '저장하고 스킨을 바꿨습니다' : '라이브러리에 저장했습니다');
    });

  const useEntry = (entry: LibrarySkin) =>
    guard(async () => {
      const thumb = thumbs[entry.id];
      if (!thumb) return;
      await useSkin(thumb.bytes, entry.slim, entry.cape ?? null);
      setSelectedId(null);
      onNotice(`${entry.name} 스킨으로 바꿨습니다`);
    });

  const removeEntry = (entry: LibrarySkin) =>
    guard(async () => {
      if (!uuid) return;
      await api.deleteLibrarySkin(uuid, entry.id);
      libraryImages.delete(`${uuid}/${entry.id}`);
      if (selectedId === entry.id) setSelectedId(null);
      await loadLibrary();
      onNotice('라이브러리에서 지웠습니다');
    });

  const resetSkin = () =>
    guard(async () => {
      if (!uuid) return;
      await apply(await api.resetSkin(uuid), uuid);
      onNotice('기본 스킨으로 되돌렸습니다');
    });

  if (!uuid) {
    return (
      <div className="page">
        <div className="page-head">
          <h1>스킨</h1>
        </div>
        <p className="note">계정으로 로그인하면 스킨과 망토를 바꿀 수 있어요.</p>
      </div>
    );
  }

  return (
    <div className="page">
      {failed && (
        <div className="row">
          <span className="note">스킨 정보를 불러오지 못했습니다. {failed}</span>
          <button type="button" className="ghost" onClick={() => void load(true)}>
            다시 시도
          </button>
        </div>
      )}

      <div className="skin-page">
        <section className="skin-current">
          <h2>현재 스킨</h2>
          {current ? (
            <SkinViewer
              image={current.image}
              slim={profile?.skin?.slim ?? false}
              cape={activeCapeId ? (capeImages[activeCapeId] ?? null) : null}
              width={240}
              height={380}
            />
          ) : (
            <div className="skin-empty big">{loading ? '불러오는 중' : '스킨 없음'}</div>
          )}
          {profile && <span className="note">{profile.name}</span>}
          {!inLibrary && (
            <button type="button" className="primary" onClick={() => void addCurrent()} disabled={busy}>
              라이브러리에 추가
            </button>
          )}
          <button type="button" className="ghost" onClick={() => void resetSkin()} disabled={busy || !profile}>
            기본 스킨으로 되돌리기
          </button>
        </section>

        <section className="skin-library">
          <h2>라이브러리</h2>
          <div className="skin-grid">
            <button type="button" className="skin-tile skin-new" onClick={openNew} disabled={busy || !profile}>
              <span className="skin-plus">+</span>
              <span>새 스킨</span>
            </button>
            {library.map((entry) => (
              <div key={entry.id} className="skin-tile">
                <span className="skin-tile-name" title={entry.name}>
                  {entry.name}
                </span>
                <button
                  type="button"
                  className={selectedId === entry.id ? 'skin-tile-art on' : 'skin-tile-art'}
                  onClick={() => setSelectedId(selectedId === entry.id ? null : entry.id)}
                  disabled={busy || !thumbs[entry.id]}
                  aria-pressed={selectedId === entry.id}
                  aria-label={`${entry.name} 선택`}
                >
                  <SkinCanvas image={thumbs[entry.id]?.image ?? null} slim={entry.slim} className="skin-canvas thumb" />
                </button>
                <span className="skin-tile-actions">
                  {selectedId === entry.id && (
                    <button type="button" className="primary" onClick={() => void useEntry(entry)} disabled={busy}>
                      사용
                    </button>
                  )}
                  <button type="button" className="ghost" onClick={() => openEdit(entry)} disabled={busy}>
                    편집
                  </button>
                  <button type="button" className="ghost" onClick={() => void removeEntry(entry)} disabled={busy}>
                    삭제
                  </button>
                </span>
              </div>
            ))}
          </div>
          {library.length === 0 && <p className="note">저장한 스킨이 없어요. 새 스킨을 추가해 보세요.</p>}
        </section>
      </div>

      {editing && profile && (
        <SkinEditor
          title={editing.id ? '스킨 편집' : '새 스킨 추가'}
          initial={editing.draft}
          capes={profile.capes}
          capeImages={capeImages}
          busy={busy}
          onError={onError}
          onCancel={() => setEditing(null)}
          onSave={(draft, use) => void saveDraft(draft, use)}
        />
      )}
    </div>
  );
}
