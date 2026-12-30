import { useEffect, useState } from 'react';
import { api, type Manifest, type Settings } from '../api';

type Props = {
  slug: string;
  name: string;
  uuid: string;
  settings: Settings | null;
  onSettings: (settings: Settings) => void;
  onError: (message: string) => void;
  onClose: () => void;
};

type State = { status: 'loading' } | { status: 'ready'; manifest: Manifest } | { status: 'error' };

export default function ModsPanel({ slug, name, uuid, settings, onSettings, onError, onClose }: Props) {
  const [state, setState] = useState<State>({ status: 'loading' });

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

  const isEnabled = (path: string, requirement: string) =>
    settings?.optional[slug]?.[path] ?? requirement === 'optional_on';

  const toggle = async (path: string, enabled: boolean) => {
    try {
      onSettings(await api.setOptional(slug, path, enabled));
    } catch (e) {
      onError(String(e));
    }
  };

  const files = state.status === 'ready' ? state.manifest.files : [];

  return (
    <div className="overlay" role="dialog" aria-modal="true" aria-label={`${name} 모드 설정`}>
      <div className="dialog">
        <div className="page-head">
          <h2>{name} 모드와 파일</h2>
          <button type="button" className="ghost" onClick={onClose}>
            닫기
          </button>
        </div>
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
