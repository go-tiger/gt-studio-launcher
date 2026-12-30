import { useState } from 'react';
import type { Settings } from '../api';

type Props = {
  settings: Settings | null;
  onSave: (base: string) => void;
};

export default function SettingsView({ settings, onSave }: Props) {
  const [value, setValue] = useState(settings?.api_base ?? '');
  const current = settings?.api_base ?? '';

  return (
    <div className="page">
      <div className="page-head">
        <h1>설정</h1>
      </div>
      <section className="panel">
        <h2>서버 주소</h2>
        <p className="note">서버 목록과 모드 정보를 받아 오는 GT Studio 주소입니다.</p>
        <form
          className="row"
          onSubmit={(event) => {
            event.preventDefault();
            onSave(value.trim());
          }}
        >
          <input
            className="input"
            value={value}
            onChange={(event) => setValue(event.target.value)}
            spellCheck={false}
            aria-label="서버 주소"
          />
          <button type="submit" className="primary" disabled={value.trim() === current || value.trim() === ''}>
            저장
          </button>
        </form>
      </section>
    </div>
  );
}
