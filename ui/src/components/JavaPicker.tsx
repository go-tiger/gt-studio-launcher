import { useCallback, useEffect, useState } from 'react';
import { api, type JavaChoice, type JavaInstall } from '../api';
import { folderOf } from './ChoiceChips';

type Props = {
  value: JavaChoice | null;
  base: JavaChoice;
  followLabel?: string;
  onChange: (value: JavaChoice | null) => void;
  onError: (message: string) => void;
};

function samePath(a: string, b: string): boolean {
  return a.toLowerCase() === b.toLowerCase();
}

function isChosen(value: JavaChoice, option: JavaChoice): boolean {
  if (typeof value === 'object' || typeof option === 'object') {
    return typeof value === 'object' && typeof option === 'object' && samePath(value.path, option.path);
  }
  return value === option;
}

type Row = { key: string; title: string; sub?: string; choice: JavaChoice | null; path?: string };

export default function JavaPicker({ value, base, followLabel, onChange, onError }: Props) {
  const [installs, setInstalls] = useState<JavaInstall[] | null>(null);
  const [custom, setCustom] = useState('');
  const [busy, setBusy] = useState(false);

  const search = useCallback(() => {
    setInstalls(null);
    api
      .listJava()
      .then(setInstalls)
      .catch((e) => {
        setInstalls([]);
        onError(String(e));
      });
  }, [onError]);

  useEffect(() => {
    search();
  }, [search]);

  const shown = value ?? base;
  const rows: Row[] = [];
  if (followLabel) rows.push({ key: 'follow', title: followLabel, choice: null });
  rows.push(
    { key: 'auto', title: '자동', sub: '런처가 받는 자바를 먼저 쓰고, 안 되면 이 PC의 자바를 써요', choice: 'auto' },
    { key: 'bundled', title: '런처가 받는 자바', sub: '게임에 맞는 버전을 런처가 직접 받아 써요', choice: 'bundled' },
    { key: 'system', title: '이 PC의 자바(알아서 고르기)', sub: '설치된 자바 중 게임에 맞는 것을 찾아 써요', choice: 'system' },
  );
  const list = installs ?? [];
  for (const install of list) {
    rows.push({
      key: install.home,
      title: `Java ${install.major}`,
      sub: `${install.version}${install.vendor ? `, ${install.vendor}` : ''}`,
      choice: { path: install.path },
      path: install.path,
    });
  }
  if (typeof shown === 'object' && !list.some((install) => samePath(install.path, shown.path))) {
    rows.push({
      key: 'custom-current',
      title: `지정한 자바 (${folderOf(shown.path)})`,
      sub: '목록에 없는 경로',
      choice: shown,
      path: shown.path,
    });
  }

  const checked = (row: Row) => (row.choice === null ? value === null : value !== null && isChosen(value, row.choice));
  const selected = (row: Row) =>
    followLabel ? checked(row) : row.choice !== null && isChosen(shown, row.choice);

  const useCustom = async () => {
    const text = custom.trim();
    if (!text) return;
    setBusy(true);
    try {
      const info = await api.checkJava(text);
      onChange({ path: info.path });
      setCustom('');
      setInstalls((now) =>
        now && !now.some((install) => samePath(install.path, info.path)) ? [info, ...now] : now,
      );
    } catch (e) {
      onError(String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="java-picker">
      <div className="java-list" role="radiogroup" aria-label="자바">
        {rows.map((row) => (
          <label key={row.key} className={selected(row) ? 'java-row on' : 'java-row'}>
            <input
              type="radio"
              name="java-choice"
              checked={selected(row)}
              onChange={() => onChange(row.choice)}
            />
            <span className="java-main">
              <span className="java-title">{row.title}</span>
              {row.sub && <span className="java-sub">{row.sub}</span>}
              {row.path && <span className="java-path">{row.path}</span>}
            </span>
          </label>
        ))}
        {installs === null && <p className="note">설치된 자바를 찾는 중</p>}
        {installs !== null && list.length === 0 && (
          <p className="note">이 PC에서 설치된 자바를 찾지 못했어요. 아래에 경로를 직접 넣을 수도 있어요.</p>
        )}
      </div>
      <div className="java-custom">
        <input
          type="text"
          value={custom}
          placeholder="java.exe 또는 javaw.exe 경로 직접 넣기"
          aria-label="자바 경로"
          onChange={(event) => setCustom(event.target.value)}
          onKeyDown={(event) => event.key === 'Enter' && void useCustom()}
        />
        <button type="button" className="ghost" onClick={() => void useCustom()} disabled={busy || !custom.trim()}>
          이 자바 쓰기
        </button>
        <button type="button" className="ghost" onClick={search} disabled={installs === null}>
          다시 찾기
        </button>
      </div>
    </div>
  );
}
