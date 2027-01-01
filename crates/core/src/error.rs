use std::io;
use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("매니페스트가 올바르지 않습니다: {0}")]
    Manifest(String),
    #[error("지원하지 않는 매니페스트 형식 버전입니다: {0}")]
    UnsupportedFormat(u32),
    #[error("안전하지 않은 경로입니다: {0}")]
    UnsafePath(String),
    #[error("파일을 받지 못했습니다: {0}")]
    Download(String),
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("로그인이 필요합니다")]
    LoginRequired,
    #[error("이 계정은 마인크래프트를 가지고 있지 않습니다")]
    DoesNotOwnGame,
    #[error("로그인 처리에 실패했습니다: {0}")]
    Auth(String),
    #[error("저장된 계정이 없습니다: {0}")]
    NoAccount(String),
    #[error("취소되었습니다")]
    Cancelled,
    #[error("지금은 이 서버를 플레이할 수 없습니다{0}")]
    ServerClosed(String),
    #[error("런처 인증이 만료되었습니다")]
    TokenRejected,
    #[error("로그인 요청이 만료되었습니다. 다시 시작해 주세요")]
    StudioLoginExpired,
    #[error("서버가 요청을 받아들이지 않았습니다: HTTP {0}")]
    Http(u16),
    #[error("{0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, Error>;

pub trait IoContext<T> {
    fn at(self, path: &std::path::Path) -> Result<T>;
}

impl<T> IoContext<T> for io::Result<T> {
    fn at(self, path: &std::path::Path) -> Result<T> {
        self.map_err(|source| Error::Io {
            path: path.to_path_buf(),
            source,
        })
    }
}
