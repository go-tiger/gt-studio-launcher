import { useEffect, useState } from 'react';
import { api, type Manifest, type Settings, type SystemMemory } from '../api';

type Props = {
  slug: string;
  name: string;
  uuid: string;
  settings: Settings | null;
  onSettings: (settings: Settings) => void;
  onError: (message: string) => void;
  onClose: () => void;
};

const MEMORY_CHOICES_MB = [2048, 3072, 4096, 6144, 8192, 12288, 16384, 24576, 32768];

function gbText(mb: number): string {
  const gb = mb / 1024;
  return `${Number.isInteger(gb) ? gb : gb.toFixed(1)}GB`;
}

type State = { status: 'loading' } | { status: 'ready'; manifest: Manifest } | { status: 'error' };

export default function ModsPanel({ slug, name, uuid, settings, onSettings, onError, onClose }: Props) {
  const [state, setState] = useState<State>({ status: 'loading' });
  const [system, setSystem] = useState<SystemMemory | null>(null);

  useEffect(() => {
    let alive = true;
    api
      .getManifest(slug, uuid || null)
      .then((fetched) => alive && setState({ status: 'ready', manifest: fetched.value }))
      .catch((e) => {
        if (!alive) return;
        setState({ status: 'error' });
        onError(String(e));
      });
    return () => {
      alive = false;
    };
  }, [slug, uuid, onError]);

  useEffect(() => {
    let alive = true;
    api
      .systemMemory()
      .then((value) => alive && setSystem(value))
      .catch(() => alive && setSystem(null));
    return () => {
      alive = false;
    };
  }, []);

  const isEnabled = (path: string, requirement: string) =>
    settings?.optional[slug]?.[path] ?? requirement === 'optional_on';

  const toggle = async (path: string, enabled: boolean) => {
    try {
      onSettings(await api.setOptional(slug, path, enabled));
    } catch (e) {
      onError(String(e));
    }
  };

  const changeMemory = async (value: string) => {
    try {
      onSettings(await api.setMemory(slug, value === '' ? null : Number(value)));
    } catch (e) {
      onError(String(e));
    }
  };

  const chosen = settings?.memory?.[slug] ?? null;
  const recommended = state.status === 'ready' ? state.manifest.memory.maxMb : null;
  const limit = system?.max_allowed_mb ?? null;
  const options = MEMORY_CHOICES_MB.filter((mb) => limit === null || mb <= limit);
  if (chosen !== null && !options.includes(chosen)) options.push(chosen);
  options.sort((a, b) => a - b);

  const files = state.status === 'ready' ? state.manifest.files : [];

  return (
    <div className="overlay" role="dialog" aria-modal="true" aria-label={`${name} 모드 설정`}>
      <div className="dialog">
        <div className="page-head">
          <h2>{name} 모드와 게임 설정</h2>
          <button type="button" className="ghost" onClick={onClose}>
            닫기
          </button>
        </div>
        <section className="memory-box">
          <label className="row">
            <span>게임 메모리</span>
            <select
              aria-label="게임 메모리"
              value={chosen === null ? '' : String(chosen)}
              onChange={(event) => void changeMemory(event.target.value)}
            >
              <option value="">
                {recommended ? `서버 권장 (${gbText(recommended)})` : '서버 권장 (자동)'}
              </option>
              {options.map((mb) => (
                <option key={mb} value={mb}>
                  {gbText(mb)}
                </option>
              ))}
            </select>
          </label>
          <p className="note">
            {system?.total_mb
              ? `이 PC의 메모리는 ${gbText(system.total_mb)}이고, 게임에는 최대 ${gbText(limit ?? system.total_mb)}까지 줄 수 있습니다. `
              : ''}
            너무 크게 잡으면 오히려 느려질 수 있어 서버 권장값을 추천합니다.
          </p>
        </section>
        {state.status === 'loading' && <p className="note">불러오는 중</p>}
        {state.status === 'error' && <p className="note">목록을 불러오지 못했습니다.</p>}
        {state.status === 'ready' && files.length === 0 && <p className="note">추가 파일이 없습니다.</p>}
        <ul className="files">
          {files.map((file) => {
            const required = file.requirement === 'required';
            return (
              <li key={file.path}>
                <label>
                  <input
                    type="checkbox"
                    checked={required || isEnabled(file.path, file.requirement)}
                    disabled={required}
                    onChange={(event) => void toggle(file.path, event.target.checked)}
                  />
                  <span className="file-name">{file.fileName}</span>
                  <span className="note">{required ? '필수' : '선택'}</span>
                </label>
              </li>
            );
          })}
        </ul>
      </div>
    </div>
  );
}
