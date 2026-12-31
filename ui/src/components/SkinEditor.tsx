import { useEffect, useRef, useState } from 'react';
import type { Cape } from '../api';
import SkinViewer from './SkinViewer';
import { CapeCanvas, loadImage } from './skinDraw';

export type SkinDraft = {
  name: string;
  slim: boolean;
  cape: string | null;
  bytes: Uint8Array | null;
  image: HTMLImageElement | null;
};

type Props = {
  title: string;
  initial: SkinDraft;
  capes: Cape[];
  capeImages: Record<string, HTMLImageElement>;
  busy: boolean;
  onError: (message: string) => void;
  onCancel: () => void;
  onSave: (draft: SkinDraft, use: boolean) => void;
};

export default function SkinEditor({ title, initial, capes, capeImages, busy, onError, onCancel, onSave }: Props) {
  const [draft, setDraft] = useState<SkinDraft>(initial);
  const [fileName, setFileName] = useState('');
  const input = useRef<HTMLInputElement>(null);

  useEffect(() => {
    const close = (event: KeyboardEvent) => event.key === 'Escape' && !busy && onCancel();
    window.addEventListener('keydown', close);
    return () => window.removeEventListener('keydown', close);
  }, [busy, onCancel]);

  const choose = async (file: File | undefined) => {
    if (!file) return;
    try {
      const bytes = new Uint8Array(await file.arrayBuffer());
      const image = await loadImage(bytes);
      if (image.width !== 64 || (image.height !== 64 && image.height !== 32)) {
        onError(`스킨 크기가 맞지 않습니다. 64x64 또는 64x32여야 하는데 ${image.width}x${image.height}예요`);
        return;
      }
      setDraft((now) => ({ ...now, bytes, image }));
      setFileName(file.name);
    } catch (e) {
      onError(String(e));
    }
  };

  const ready = draft.image !== null;

  return (
    <div className="skin-modal" role="dialog" aria-modal="true" aria-label={title}>
      <div className="skin-modal-head">
        <h2>{title}</h2>
        <button type="button" className="ghost" onClick={onCancel} disabled={busy} aria-label="닫기">
          ✕
        </button>
      </div>

      <div className="skin-modal-body">
        <div className="skin-modal-preview">
          {draft.image ? (
            <SkinViewer
              image={draft.image}
              slim={draft.slim}
              cape={draft.cape ? (capeImages[draft.cape] ?? null) : null}
              width={300}
              height={440}
            />
          ) : (
            <div className="skin-empty big">스킨 파일을 골라 주세요</div>
          )}
        </div>

        <div className="skin-modal-form">
          <label className="sd-label" htmlFor="skin-name">
            이름
          </label>
          <input
            id="skin-name"
            className="skin-name"
            type="text"
            value={draft.name}
            maxLength={40}
            placeholder="이름 없는 스킨"
            onChange={(event) => setDraft({ ...draft, name: event.target.value })}
          />

          <div className="sd-label">플레이어 모델</div>
          <div className="skin-radios" role="radiogroup" aria-label="플레이어 모델">
            {[
              ['와이드', false],
              ['슬림', true],
            ].map(([label, slim]) => (
              <label key={String(slim)} className="skin-radio">
                <input
                  type="radio"
                  name="skin-model"
                  checked={draft.slim === slim}
                  onChange={() => setDraft({ ...draft, slim: slim as boolean })}
                />
                <span>{label as string}</span>
              </label>
            ))}
          </div>

          <div className="sd-label">스킨 파일</div>
          <div className="row">
            <input
              ref={input}
              type="file"
              accept="image/png"
              hidden
              onChange={(event) => {
                void choose(event.target.files?.[0]);
                event.target.value = '';
              }}
            />
            <button type="button" className="ghost" onClick={() => input.current?.click()} disabled={busy}>
              찾아보기
            </button>
            {fileName && <span className="note">{fileName}</span>}
          </div>

          <div className="sd-label">망토</div>
          <div className="cape-list" role="radiogroup" aria-label="망토">
            <label className={draft.cape === null ? 'cape on' : 'cape'}>
              <input
                type="radio"
                name="skin-cape"
                className="cape-radio"
                checked={draft.cape === null}
                onChange={() => setDraft({ ...draft, cape: null })}
              />
              <span className="cape-none">없음</span>
              <span>망토 없음</span>
            </label>
            {capes.map((cape) => (
              <label key={cape.id} className={draft.cape === cape.id ? 'cape on' : 'cape'}>
                <input
                  type="radio"
                  name="skin-cape"
                  className="cape-radio"
                  checked={draft.cape === cape.id}
                  onChange={() => setDraft({ ...draft, cape: cape.id })}
                />
                <CapeCanvas image={capeImages[cape.id] ?? null} />
                <span>{cape.name}</span>
              </label>
            ))}
          </div>
        </div>
      </div>

      <div className="skin-modal-foot">
        <button type="button" className="ghost" onClick={onCancel} disabled={busy}>
          취소
        </button>
        <button type="button" className="ghost" onClick={() => onSave(draft, false)} disabled={busy || !ready}>
          저장
        </button>
        <button type="button" className="primary" onClick={() => onSave(draft, true)} disabled={busy || !ready}>
          저장하고 사용
        </button>
      </div>
    </div>
  );
}
