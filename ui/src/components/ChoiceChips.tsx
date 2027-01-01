import type { DisplaySettings, JavaChoice } from '../api';

export const DEFAULT_DISPLAY: DisplaySettings = { fullscreen: false, width: 1280, height: 720 };

const WINDOW_SIZES: [number, number][] = [
  [1280, 720],
  [1600, 900],
  [1920, 1080],
  [2560, 1440],
];

export function displayText(display: DisplaySettings): string {
  return display.fullscreen ? '전체 화면' : `${display.width} x ${display.height}`;
}

export function javaText(choice: JavaChoice): string {
  if (typeof choice === 'object') return `지정한 자바 (${folderOf(choice.path)})`;
  if (choice === 'bundled') return '런처가 받는 자바';
  if (choice === 'system') return '이 PC의 자바';
  return '자동';
}

export function folderOf(path: string): string {
  const parts = path.split(/[\\/]+/).filter(Boolean);
  const bin = parts.lastIndexOf('bin');
  return (bin > 0 ? parts[bin - 1] : parts[parts.length - 2] ?? path) || path;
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
