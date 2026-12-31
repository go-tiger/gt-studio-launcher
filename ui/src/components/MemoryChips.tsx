import type { SystemMemory } from '../api';

const MEMORY_CHOICES_MB = [2048, 3072, 4096, 6144, 8192, 12288, 16384, 24576, 32768];

export function gbText(mb: number): string {
  const gb = mb / 1024;
  return `${Number.isInteger(gb) ? gb : gb.toFixed(1)}GB`;
}

type Props = {
  chosen: number | null;
  defaultLabel: string;
  system: SystemMemory | null;
  onChange: (value: number | null) => void;
};

export default function MemoryChips({ chosen, defaultLabel, system, onChange }: Props) {
  const limit = system?.max_allowed_mb ?? null;
  const options = MEMORY_CHOICES_MB.filter((mb) => limit === null || mb <= limit);
  if (chosen !== null && !options.includes(chosen)) options.push(chosen);
  options.sort((a, b) => a - b);
  return (
    <div className="sd-chips" role="group" aria-label="게임 메모리">
      <button type="button" className={chosen === null ? 'on' : ''} onClick={() => onChange(null)}>
        {defaultLabel}
      </button>
      {options.map((mb) => (
        <button key={mb} type="button" className={chosen === mb ? 'on' : ''} onClick={() => onChange(mb)}>
          {gbText(mb)}
        </button>
      ))}
    </div>
  );
}
