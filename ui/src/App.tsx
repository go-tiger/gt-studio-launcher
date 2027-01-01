import { useEffect, useState } from 'react';
import { getVersion } from '@tauri-apps/api/app';
import AccountView from './components/AccountView';
import Home from './components/Home';
import LogPanel from './components/LogPanel';
import ServerSettings from './components/ServerSettings';
import ScreenshotsView from './components/ScreenshotsView';
import ServersView from './components/ServersView';
import SkinsView from './components/SkinsView';
import SettingsView from './components/SettingsView';
import StudioGate from './components/StudioGate';
import Toast from './components/Toast';
import TopBar, { type View } from './components/TopBar';
import UpdateBanner from './components/UpdateBanner';
import { addWornSkinOnce } from './components/skinStore';
import { useLauncher } from './useLauncher';
import { useStudio } from './useStudio';
import { useUpdater } from './useUpdater';

function Launcher({ studioName, onStudioLogout }: { studioName: string; onStudioLogout: () => void }) {
  const launcher = useLauncher();
  const updater = useUpdater();
  const [appVersion, setAppVersion] = useState('');
  const [view, setView] = useState<View>('home');
  const [logOpen, setLogOpen] = useState(false);
  const [modsOpen, setModsOpen] = useState(false);

  const { servers, selected, accounts, uuid, play, error } = launcher;

  useEffect(() => {
    getVersion().then(setAppVersion).catch(() => undefined);
  }, []);
  useEffect(() => {
    if (!uuid) return;
    const timer = setTimeout(() => {
      addWornSkinOnce(uuid).catch(() => undefined);
    }, 3000);
    return () => clearTimeout(timer);
  }, [uuid]);

  const notes = [servers?.from_cache ? '오프라인, 마지막으로 받은 목록' : '', servers?.warning ?? ''].filter(Boolean);

  const login = () => {
    setView('account');
    if (!launcher.prompt) void launcher.startLogin();
  };

  return (
    <div className="frame">
      <TopBar
        view={view}
        onView={setView}
        accounts={accounts}
        uuid={uuid}
        playing={play.phase !== 'idle'}
        onSelectAccount={launcher.setUuid}
        onAddAccount={login}
        appVersion={appVersion}
        onLogout={(target) => void launcher.logout(target)}
        onOpenSettings={() => setView('settings')}
        studioName={studioName}
        onStudioLogout={onStudioLogout}
      />
      <main className="stage">
        <UpdateBanner state={updater.state} blocked={play.phase !== 'idle'} onInstall={() => void updater.install()} />
        {launcher.newSlugs.length > 0 && !error && (
          <Toast key={launcher.newSlugs.join(',')} kind="info" duration={3000} onClose={launcher.dismissNew}>
            <span>
              새 서버가 열렸습니다:{' '}
              {launcher.newSlugs
                .map((slug) => launcher.list.find((item) => item.server.slug === slug)?.server.name ?? slug)
                .join(', ')}
            </span>
          </Toast>
        )}
        {launcher.notice && !error && (
          <Toast key={launcher.notice} kind="info" duration={4000} onClose={launcher.dismissNotice}>
            <span>{launcher.notice}</span>
          </Toast>
        )}
        {error && (
          <Toast key={error} kind="error" duration={10000} onClose={() => launcher.setError('')}>
            <span>{error}</span>
          </Toast>
        )}

        {view === 'home' && (
          <>
            <Home
              list={launcher.list}
              selected={selected}
              loading={launcher.loadingServers}
              failed={servers === null}
              notes={notes}
              play={play}
              hasAccount={accounts.length > 0}
              logOpen={logOpen}
              onError={launcher.setError}
              synced={launcher.synced}
              onPlay={(slug) => void launcher.startPlay(slug)}
              onUpdate={(slug) => void launcher.startUpdate(slug)}
              onCheckUpdate={(slug) => void launcher.checkUpdate(slug)}
              onVerify={(slug) => void launcher.startVerify(slug)}
              onClearCache={() => void launcher.clearCaches()}
              onStop={launcher.stop}
              onLogin={login}
              onRefresh={() => void launcher.refresh()}
              onToggleLog={() => setLogOpen((open) => !open)}
              onMods={() => setModsOpen(true)}
            />
            {logOpen && (
              <LogPanel logs={launcher.logs} onClear={launcher.clearLogs} onClose={() => setLogOpen(false)} />
            )}
            {modsOpen && selected && (
              <ServerSettings
                item={selected}
                uuid={uuid}
                settings={launcher.settings}
                busy={play.phase !== 'idle'}
                canReset={accounts.length > 0 && selected.status !== 'closed'}
                onSettings={launcher.setSettings}
                onError={launcher.setError}
                onReset={(slug) => {
                  setModsOpen(false);
                  void launcher.startReset(slug);
                }}
                onClose={() => setModsOpen(false)}
              />
            )}
          </>
        )}

        {view === 'servers' && (
          <ServersView
            servers={servers}
            selectedSlug={selected?.server.slug ?? null}
            newSlugs={launcher.newSlugs}
            synced={launcher.synced}
            loading={launcher.loadingServers}
            onPick={(slug) => {
              launcher.selectSlug(slug);
              setView('home');
            }}
            onRefresh={() => void launcher.refresh()}
          />
        )}

        {view === 'shots' && (
          <ScreenshotsView servers={launcher.list} names={servers?.names} selectedSlug={selected?.server.slug ?? null} onError={launcher.setError} />
        )}

        {view === 'skins' && (
          <SkinsView uuid={uuid} onError={launcher.setError} onNotice={launcher.setNotice} />
        )}

        {view === 'account' && (
          <AccountView
            accounts={accounts}
            uuid={uuid}
            prompt={launcher.prompt}
            playing={play.phase !== 'idle'}
            onSelect={launcher.setUuid}
            onLogin={() => void launcher.startLogin()}
            onDismiss={launcher.dismissPrompt}
            onLogout={(target) => void launcher.logout(target)}
          />
        )}

        {view === 'settings' && (
          <SettingsView
            settings={launcher.settings}
            servers={launcher.list}
            defaultApiBase={launcher.defaultApiBase}
            appVersion={appVersion}
            update={updater.state}
            updateBlocked={play.phase !== 'idle'}
            accounts={accounts}
            onLogoutAll={() => accounts.forEach((item) => void launcher.logout(item.uuid))}
            onSettings={launcher.setSettings}
            onError={launcher.setError}
            onSave={(base) => void launcher.saveApiBase(base)}
            onReset={() => void launcher.resetApiBase()}
            onCheckUpdate={() => void updater.checkNow(false)}
            onInstallUpdate={() => void updater.install()}
          />
        )}
      </main>
    </div>
  );
}

export function App() {
  const studio = useStudio();

  if (studio.auth.status === 'loading') {
    return <div className="frame" />;
  }
  if (studio.auth.status === 'out') {
    return <StudioGate flow={studio.flow} onBegin={() => void studio.begin()} onCancel={studio.cancel} />;
  }
  return <Launcher studioName={studio.auth.user.name} onStudioLogout={() => void studio.logout()} />;
}
