import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useState } from "react";

type Controls = ReturnType<typeof getCurrentWindow>;

function currentWindow(): Controls | null {
  try {
    return getCurrentWindow();
  } catch {
    return null;
  }
}

export default function TitleBar() {
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    const win = currentWindow();
    if (!win) return;
    let unlisten: (() => void) | undefined;
    let alive = true;
    const sync = () => {
      win
        .isMaximized()
        .then((value) => alive && setMaximized(value))
        .catch(() => undefined);
    };
    sync();
    win
      .onResized(sync)
      .then((off) => {
        if (alive) unlisten = off;
        else off();
      })
      .catch(() => undefined);
    return () => {
      alive = false;
      unlisten?.();
    };
  }, []);

  const run = (action: (win: Controls) => Promise<void>) => () => {
    const win = currentWindow();
    if (win) action(win).catch(() => undefined);
  };

  return (
    <header className="titlebar" data-tauri-drag-region>
      <div className="titlebar-brand" data-tauri-drag-region>
        <span className="titlebar-logo" aria-hidden="true">
          GT
        </span>
        <span className="titlebar-name" data-tauri-drag-region>
          GT Studio Launcher
        </span>
      </div>
      <div className="titlebar-controls">
        <button
          type="button"
          aria-label="최소화"
          onClick={run((win) => win.minimize())}
        >
          <svg viewBox="0 0 10 10" aria-hidden="true">
            <path d="M0 5h10" />
          </svg>
        </button>
        <button
          type="button"
          aria-label={maximized ? "이전 크기로" : "최대화"}
          onClick={run((win) => win.toggleMaximize())}
        >
          {maximized ? (
            <svg viewBox="0 0 10 10" aria-hidden="true">
              <path d="M2.5 2.5h6v6h-6zM4 2.5V1h5v5H8" />
            </svg>
          ) : (
            <svg viewBox="0 0 10 10" aria-hidden="true">
              <path d="M1 1h8v8H1z" />
            </svg>
          )}
        </button>
        <button
          type="button"
          className="close"
          aria-label="닫기"
          onClick={run((win) => win.close())}
        >
          <svg viewBox="0 0 10 10" aria-hidden="true">
            <path d="M1 1l8 8M9 1L1 9" />
          </svg>
        </button>
      </div>
    </header>
  );
}
