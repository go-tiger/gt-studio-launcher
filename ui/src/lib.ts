import { openUrl } from '@tauri-apps/plugin-opener';
import type { ServerListItem } from './api';

export const WEBSITE_URL = 'https://studio.gotiger.dev';
export const SUPPORT_URL = 'https://discord.gg/am48Cvufun';

export const LOADER_NAMES = { fabric: 'Fabric', forge: 'Forge', neoforge: 'NeoForge' };

export function percentOf(size: number, total: number): number | null {
  return total > 0 ? Math.min(100, Math.round((size * 100) / total)) : null;
}

export function versionText(item: ServerListItem): string {
  return `${item.game.minecraftVersion}, ${LOADER_NAMES[item.game.loader.type]}`;
}

export function needsUpdate(item: ServerListItem, synced: Record<string, number>): boolean {
  const known = synced[item.server.slug];
  return known !== undefined && known < item.revision && item.status !== 'closed';
}

export type Theme = { glow: string; bg: string };

const THEMES: Theme[] = [
  {
    glow: '#8fbaff',
    bg: 'radial-gradient(70% 60% at 72% 28%, rgba(100,155,255,.55), transparent 70%), linear-gradient(180deg,#14224a 0%,#0b1330 55%,#070a16 100%)',
  },
  {
    glow: '#7ee0a0',
    bg: 'radial-gradient(70% 60% at 30% 30%, rgba(70,200,130,.45), transparent 70%), linear-gradient(180deg,#0f2a24 0%,#0a1b1a 55%,#060d0e 100%)',
  },
  {
    glow: '#ffbf6b',
    bg: 'radial-gradient(70% 60% at 65% 35%, rgba(255,150,70,.45), transparent 70%), linear-gradient(180deg,#2e1a22 0%,#1a1020 55%,#0b070f 100%)',
  },
  {
    glow: '#e59bff',
    bg: 'radial-gradient(70% 60% at 50% 30%, rgba(190,100,255,.45), transparent 70%), linear-gradient(180deg,#24153f 0%,#150d2a 55%,#09061a 100%)',
  },
];

export function themeFor(slug: string): Theme {
  let hash = 0;
  for (const ch of slug) hash = (hash * 31 + ch.charCodeAt(0)) >>> 0;
  return THEMES[hash % THEMES.length];
}

export function initialOf(name: string): string {
  return Array.from(name.trim())[0]?.toUpperCase() ?? '?';
}

export function webUrl(value: string | null): string | null {
  if (!value) return null;
  try {
    const { protocol } = new URL(value);
    return protocol === 'https:' || protocol === 'http:' ? value : null;
  } catch {
    return null;
  }
}

export function openLink(value: string | null): void {
  const url = webUrl(value);
  if (url) void openUrl(url);
}

export function bytesText(size: number): string {
  if (size < 1024) return `${size}B`;
  if (size < 1024 * 1024) return `${Math.round(size / 1024)}KB`;
  return `${(size / 1024 / 1024).toFixed(1)}MB`;
}

export function dateText(seconds: number): string {
  if (!seconds) return '';
  return new Date(seconds * 1000).toLocaleString('ko-KR', {
    month: 'numeric',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  });
}
