import { useCallback, useEffect, useState } from 'react';
import { api, type LogFile, type ServerListItem } from '../api';
import { bytesText, dateText } from '../lib';

type Props = {
  servers: ServerListItem[];
  fixedSlug?: string;
  embedded?: boolean;
};

function labelOf(file: LogFile): string {
  if (file.kind === 'run') return '실행 출력';
  if (file.kind === 'game') return '게임 로그';
  return `크래시 보고서 ${file.name.replace(/^crash-/, '').replace(/\.txt$/, '')}`;
}

function keyOf(file: LogFile): string {
  return `${file.kind}:${file.name}`;
}

export default function DiagnosticsPanel({ servers, fixedSlug, embedded = false }: Props) {
  const [slug, setSlug] = useState(fixedSlug ?? '');
  const [files, setFiles] = useState<LogFile[] | null>(null);
  const [picked, setPicked] = useState<LogFile | null>(null);
  const [content, setContent] = useState('');
  const [message, setMessage] = useState('');
  const current = servers.some((item) => item.server.slug === slug) ? slug : (servers[0]?.server.slug ?? '');

  const load = useCallback(async (target: string) => {
    setPicked(null);
    setContent('');
    setMessage('');
    if (!target) {
      setFiles([]);
      return;
    }
    try {
      setFiles(await api.listLogs(target));
    } catch (error) {
      setFiles([]);
      setMessage(String(error));
    }
  }, []);

  useEffect(() => {
    void load(current);
  }, [current, load]);

  async function open(file: LogFile) {
    setPicked(file);
    setContent('');
    setMessage('');
    try {
      setContent(await api.readLog(current, file.kind, file.name));
    } catch (error) {
      setMessage(String(error));
    }
  }

  async function copy() {
    try {
      await navigator.clipboard.writeText(content);
      setMessage('복사했습니다.');
    } catch {
      setMessage('복사하지 못했습니다.');
    }
  }

  async function openFolder() {
    try {
      await api.openLogsFolder(current);
    } catch (error) {
      setMessage(String(error));
    }
  }

  return (
    <section className={embedded ? 'diag-embedded' : 'panel wide'}>
      {embedded ? <div className="sd-label">실행 기록과 크래시 보고서</div> : <h2>문제 해결</h2>}
      <p className="note">
        게임이 켜지지 않거나 중간에 꺼질 때 로그와 크래시 보고서를 볼 수 있습니다. 로그인 토큰과 PC 사용자 폴더 이름은
        자동으로 가려집니다. 게임 안의 닉네임 같은 내용은 그대로이니, 다른 사람에게 보내기 전에 한 번 확인해 주세요.
      </p>
      {servers.length === 0 ? (
        <p className="note">서버 목록을 불러온 뒤에 볼 수 있습니다.</p>
      ) : (
        <>
          <div className="row">
            {!fixedSlug && (
            <select
              aria-label="서버"
              value={current}
              onChange={(event) => setSlug(event.target.value)}
            >
              {servers.map((item) => (
                <option key={item.server.slug} value={item.server.slug}>
                  {item.server.name}
                </option>
              ))}
            </select>
            )}
            <button type="button" className="ghost" onClick={() => void load(current)}>
              새로고침
            </button>
            <button type="button" className="ghost" onClick={() => void openFolder()}>
              폴더 열기
            </button>
          </div>
          {files !== null && files.length === 0 && (
            <p className="note">아직 이 서버를 실행한 기록이 없습니다.</p>
          )}
          <ul className="log-files">
            {(files ?? []).map((file) => (
              <li key={keyOf(file)}>
                <button
                  type="button"
                  className={picked && keyOf(picked) === keyOf(file) ? 'log-file active' : 'log-file'}
                  onClick={() => void open(file)}
                >
                  <span>{labelOf(file)}</span>
                  <span className="note">
                    {dateText(file.modified)} {bytesText(file.size)}
                  </span>
                </button>
              </li>
            ))}
          </ul>
          {picked && (
            <>
              <div className="row">
                <span className="grow note">{picked.name}</span>
                <button type="button" className="ghost" onClick={() => void copy()} disabled={!content}>
                  복사
                </button>
              </div>
              <pre className="log-view">{content || '불러오는 중'}</pre>
            </>
          )}
          {message && <p className="note" role="status">{message}</p>}
        </>
      )}
    </section>
  );
}
