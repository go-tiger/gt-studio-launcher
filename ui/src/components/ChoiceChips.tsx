import type { DisplaySettings, JavaChoice } from '../api';

export const DEFAULT_DISPLAY: DisplaySettings = { fullscreen: false, width: 1280, height: 720 };

const WINDOW_SIZES: [number, number][] = [
  [1280, 720],
  [1600, 900],
  [1920, 1080],
  [2560, 1440],
];

const JAVA_CHOICES: [JavaChoice, string][] = [
  ['auto', '자동'],
  ['bundled', '런처가 받는 자바'],
  ['system', '이 PC의 자바'],
];

export function displayText(display: DisplaySettings): string {
  return display.fullscreen ? '전체 화면' : `${display.width} x ${display.height}`;
}

export function javaText(choice: JavaChoice): string {
  return JAVA_CHOICES.find(([id]) => id === choice)?.[1] ?? '자동';
}

type DisplayProps = {
  value: DisplaySettings | null;
  base: DisplaySettings;
  followLabel?: string;
  onChange: (value: DisplaySettings | null) => void;
};

export function DisplayChips({ value, base, followLabel, onChange }: DisplayProps) {
  const shown = value ?? base;
  const mark = (on: boolean) => (value !== null || !followLabel) && on ? 'on' : '';
  return (
    <div className="sd-chips" role="group" aria-label="게임 화면">
      {followLabel && (
        <button type="button" className={value === null ? 'on' : ''} onClick={() => onChange(null)}>
          {followLabel}
        </button>
      )}
      {WINDOW_SIZES.map(([width, height]) => (
        <button
          key={width}
          type="button"
          className={mark(!shown.fullscreen && shown.width === width && shown.height === height)}
          onClick={() => onChange({ fullscreen: false, width, height })}
        >
          {width} x {height}
        </button>
      ))}
      <button
        type="button"
        className={mark(shown.fullscreen)}
        onClick={() => onChange({ fullscreen: true, width: shown.width, height: shown.height })}
      >
        전체 화면
      </button>
    </div>
  );
}

type JavaProps = {
  value: JavaChoice | null;
  base: JavaChoice;
  followLabel?: string;
  onChange: (value: JavaChoice | null) => void;
};

export function JavaChips({ value, base, followLabel, onChange }: JavaProps) {
  const shown = value ?? base;
  return (
    <div className="sd-chips" role="group" aria-label="자바">
      {followLabel && (
        <button type="button" className={value === null ? 'on' : ''} onClick={() => onChange(null)}>
          {followLabel}
        </button>
      )}
      {JAVA_CHOICES.map(([id, label]) => (
        <button
          key={id}
          type="button"
          className={(value !== null || !followLabel) && shown === id ? 'on' : ''}
          onClick={() => onChange(id)}
        >
          {label}
        </button>
      ))}
    </div>
  );
}
