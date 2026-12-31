import { api, type SkinProfile } from '../api';
import { loadImage, toNumbers } from './skinDraw';

export type Loaded = { image: HTMLImageElement; bytes: Uint8Array };

export type Cached = {
  profile: SkinProfile;
  textures: Map<string, Loaded>;
  at: number;
};

export const cache = new Map<string, Cached>();
export const libraryImages = new Map<string, Loaded>();
export const CACHE_MS = 5 * 60 * 1000;

export function pixelKey(image: HTMLImageElement): string {
  const canvas = document.createElement('canvas');
  canvas.width = image.width;
  canvas.height = image.height;
  const ctx = canvas.getContext('2d');
  if (!ctx) return '';
  ctx.drawImage(image, 0, 0);
  const data = ctx.getImageData(0, 0, image.width, image.height).data;
  let hash = 2166136261;
  for (let i = 0; i < data.length; i += 1) {
    hash = Math.imul(hash ^ data[i], 16777619) >>> 0;
  }
  return `${image.width}x${image.height}:${hash}`;
}

export async function fetchTexture(url: string): Promise<Loaded> {
  const buffer = await api.skinTexture(url);
  return { image: await loadImage(buffer), bytes: new Uint8Array(buffer) };
}

export async function loadLibraryImage(uuid: string, id: string): Promise<Loaded | null> {
  const key = `${uuid}/${id}`;
  const known = libraryImages.get(key);
  if (known) return known;
  try {
    const buffer = await api.librarySkinImage(uuid, id);
    const loaded = { image: await loadImage(buffer), bytes: new Uint8Array(buffer) };
    libraryImages.set(key, loaded);
    return loaded;
  } catch {
    return null;
  }
}

const checked = new Set<string>();

export function forgetSkins(uuid: string) {
  checked.delete(uuid);
  cache.delete(uuid);
  for (const key of [...libraryImages.keys()]) {
    if (key.startsWith(`${uuid}/`)) libraryImages.delete(key);
  }
}

export async function addWornSkinOnce(uuid: string): Promise<boolean> {
  if (checked.has(uuid)) return false;
  checked.add(uuid);
  const profile = await api.skinProfile(uuid);
  const textures = new Map<string, Loaded>();
  cache.set(uuid, { profile, textures, at: Date.now() });
  if (!profile.skin) return false;
  const worn = await fetchTexture(profile.skin.url);
  textures.set(profile.skin.url, worn);
  const key = pixelKey(worn.image);
  const list = await api.listLibrarySkins(uuid);
  for (const entry of list) {
    if (entry.slim !== profile.skin.slim) continue;
    const loaded = await loadLibraryImage(uuid, entry.id);
    if (loaded && pixelKey(loaded.image) === key) return false;
  }
  const cape = profile.capes.find((item) => item.active)?.id ?? null;
  await api.saveLibrarySkin(uuid, null, '', profile.skin.slim, cape, toNumbers(worn.bytes));
  return true;
}
