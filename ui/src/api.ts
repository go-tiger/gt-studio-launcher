import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

export type DisplaySettings = { fullscreen: boolean; width: number; height: number };

export type JavaChoice = 'auto' | 'bundled' | 'system' | { path: string };

export type JavaInstall = {
  path: string;
  home: string;
  major: number;
  version: string;
  vendor: string;
};

export type Settings = {
  api_base: string;
  optional: Record<string, Record<string, boolean>>;
  memory: Record<string, number>;
  default_memory?: number | null;
  display?: DisplaySettings;
  java?: JavaChoice;
  server_display?: Record<string, DisplaySettings>;
  server_java?: Record<string, JavaChoice>;
};

export type Skin = { url: string; slim: boolean };
export type Cape = { id: string; name: string; url: string; active: boolean };
export type SkinProfile = { name: string; skin: Skin | null; capes: Cape[] };

export type LibrarySkin = { id: string; name: string; slim: boolean; cape?: string | null };

export type StudioUser = { name: string; avatarUrl: string };
export type StudioState = { logged_in: boolean; user: StudioUser | null; offline: boolean };
export type StudioBegin = {
  device_code: string;
  user_code: string;
  url: string;
  expires_in: number;
  interval: number;
};
export type StudioPoll = { status: 'pending' | 'approved' | 'expired'; user: StudioUser | null };

export type Screenshot = { slug: string; name: string; path: string; size: number; modified: number };

export type SystemMemory = { total_mb: number | null; max_allowed_mb: number | null };

export type ManifestServer = {
  slug: string;
  name: string;
  description: string | null;
  notice: string | null;
  iconUrl: string | null;
  backgroundUrl: string | null;
  address: string | null;
  discordUrl: string | null;
  homepageUrl: string | null;
};

export type ManifestGame = {
  minecraftVersion: string;
  loader: { type: 'fabric' | 'forge' | 'neoforge'; version: string };
};

export type ServerStatus = 'open' | 'preparing' | 'closed';

export type ServerListItem = {
  server: ManifestServer;
  game: ManifestGame;
  revision: number;
  publishedAt: string;
  status?: ServerStatus;
  statusMessage?: string | null;
};

export type ManifestFile = {
  path: string;
  storePath: string;
  fileName: string;
  size: number;
  sha1: string;
  url: string;
  requirement: 'required' | 'optional_on' | 'optional_off';
  overwrite: 'always' | 'once';
};

export type Manifest = {
  formatVersion: number;
  revision: number;
  publishedAt: string;
  server: ManifestServer;
  game: ManifestGame;
  memory: { minMb: number | null; maxMb: number | null };
  managedDirs: string[];
  files: ManifestFile[];
};

export type ServerList = Fetched<ServerListItem[]> & { new_slugs: string[]; synced: Record<string, number>; names: Record<string, string> };

export type Fetched<T> = {
  value: T;
  from_cache: boolean;
  warning: string | null;
};
export type AccountInfo = { uuid: string; username: string };
export type LoginPrompt = {
  user_code: string;
  verification_uri: string;
  message: string;
};

export type SyncEvent =
  | { kind: 'verifying'; done: number; total: number }
  | {
      kind: 'download';
      count: number;
      total_count: number;
      size: number;
      total_size: number;
    }
  | { kind: 'placing'; done: number; total: number }
  | { kind: 'cleaning' };

export type GameEvent =
  | { kind: 'step'; name: string }
  | {
      kind: 'download';
      count: number;
      total_count: number;
      size: number;
      total_size: number;
    };

export type PlayEvent =
  | { kind: 'phase'; name: string }
  | { kind: 'sync'; event: SyncEvent }
  | { kind: 'game'; event: GameEvent }
  | { kind: 'started'; pid: number }
  | { kind: 'exited'; success: boolean; code: number | null };

export type LogKind = 'crash' | 'game' | 'run';
export type LogFile = {
  kind: LogKind;
  name: string;
  size: number;
  modified: number;
};

export type UiEvent =
  | { kind: 'play'; event: PlayEvent }
  | { kind: 'login'; account: AccountInfo | null; error: string | null }
  | { kind: 'idle'; error: string | null };

export const api = {
  getSettings: () => invoke<Settings>('get_settings'),
  setApiBase: (base: string) => invoke<Settings>('set_api_base', { base }),
  defaultApiBase: () => invoke<string>('default_api_base'),
  resetApiBase: () => invoke<Settings>('reset_api_base'),
  setOptional: (slug: string, path: string, enabled: boolean) =>
    invoke<Settings>('set_optional', { slug, path, enabled }),
  listServers: (uuid: string | null) =>
    invoke<ServerList>('list_servers', { uuid }),
  listPublicServers: () => invoke<ServerList>('list_public_servers'),
  getManifest: (slug: string, uuid: string | null) =>
    invoke<Fetched<Manifest>>('get_manifest', { slug, uuid }),
  setMemory: (slug: string, maxMb: number | null) =>
    invoke<Settings>('set_memory', { slug, maxMb }),
  setDefaultMemory: (maxMb: number | null) =>
    invoke<Settings>('set_default_memory', { maxMb }),
  setDisplay: (fullscreen: boolean, width: number, height: number) =>
    invoke<Settings>('set_display', { fullscreen, width, height }),
  listJava: () => invoke<JavaInstall[]>('list_java'),
  checkJava: (path: string) => invoke<JavaInstall>('check_java', { path }),
  setJava: (choice: JavaChoice) => invoke<Settings>('set_java', { choice }),
  setServerDisplay: (slug: string, display: DisplaySettings | null) =>
    invoke<Settings>('set_server_display', { slug, display }),
  setServerJava: (slug: string, choice: JavaChoice | null) =>
    invoke<Settings>('set_server_java', { slug, choice }),
  skinProfile: (uuid: string) => invoke<SkinProfile>('skin_profile', { uuid }),
  skinTexture: (url: string) => invoke<ArrayBuffer>('skin_texture', { url }),
  uploadSkin: (uuid: string, slim: boolean, png: number[]) =>
    invoke<SkinProfile>('upload_skin', { uuid, slim, png }),
  resetSkin: (uuid: string) => invoke<SkinProfile>('reset_skin', { uuid }),
  setCape: (uuid: string, capeId: string | null) => invoke<SkinProfile>('set_cape', { uuid, capeId }),
  listLibrarySkins: (uuid: string) => invoke<LibrarySkin[]>('list_library_skins', { uuid }),
  librarySkinImage: (uuid: string, id: string) =>
    invoke<ArrayBuffer>('library_skin_image', { uuid, id }),
  saveLibrarySkin: (
    uuid: string,
    id: string | null,
    name: string,
    slim: boolean,
    cape: string | null,
    png: number[] | null,
  ) => invoke<LibrarySkin>('save_library_skin', { uuid, id, name, slim, cape, png }),
  deleteLibrarySkin: (uuid: string, id: string) =>
    invoke<void>('delete_library_skin', { uuid, id }),
  studioState: () => invoke<StudioState>('studio_state'),
  studioVerify: () => invoke<StudioState>('studio_verify'),
  studioBegin: () => invoke<StudioBegin>('studio_begin'),
  studioPoll: (deviceCode: string) => invoke<StudioPoll>('studio_poll', { deviceCode }),
  studioLogout: () => invoke<void>('studio_logout'),
  systemMemory: () => invoke<SystemMemory>('system_memory'),
  accounts: () => invoke<AccountInfo[]>('accounts'),
  logout: (uuid: string) => invoke<void>('logout', { uuid }),
  beginLogin: () => invoke<LoginPrompt>('begin_login'),
  play: (slug: string, uuid: string) =>
    invoke<void>('play_server', { slug, uuid }),
  updateServer: (slug: string, uuid: string) =>
    invoke<void>('update_server', { slug, uuid }),
  resetServer: (slug: string, uuid: string) =>
    invoke<void>('reset_server', { slug, uuid }),
  verifyServer: (slug: string, uuid: string) =>
    invoke<void>('verify_server', { slug, uuid }),
  stop: () => invoke<void>('stop_game'),
  listLogs: (slug: string) => invoke<LogFile[]>('list_logs', { slug }),
  readLog: (slug: string, kind: LogKind, name: string) =>
    invoke<string>('read_log', { slug, kind, name }),
  openLogsFolder: (slug: string) => invoke<void>('open_logs_folder', { slug }),
  openScreenshotsFolder: (slug: string) => invoke<void>('open_screenshots_folder', { slug }),
  clearCaches: () => invoke<number>('clear_caches'),
  listScreenshots: () => invoke<Screenshot[]>('list_screenshots'),
  screenshotImage: (slug: string, name: string) => invoke<ArrayBuffer>('screenshot_image', { slug, name }),
  dataFolder: () => invoke<string>('data_folder'),
  openDataFolder: () => invoke<void>('open_data_folder'),
};

export function onLauncherEvent(
  handler: (event: UiEvent) => void,
): Promise<UnlistenFn> {
  return listen<UiEvent>('launcher', (event) => handler(event.payload));
}
