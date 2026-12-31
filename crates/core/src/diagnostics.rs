use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use crate::error::{Error, IoContext, Result};
use crate::layout::Layout;

pub const MAX_READ_BYTES: u64 = 512 * 1024;
const MAX_CRASH_REPORTS: usize = 20;
const MASK: &str = "<가림>";
const USER_MASK: &str = "<사용자>";
const LATEST_LOG: &str = "latest.log";
const RUN_LOG: &str = "last-run.log";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogKind {
    Crash,
    Game,
    Run,
}

#[derive(Debug, Clone, Serialize)]
pub struct LogFile {
    pub kind: LogKind,
    pub name: String,
    pub size: u64,
    pub modified: u64,
}

fn modified_secs(meta: &fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn run_log(layout: &Layout, slug: &str) -> Result<PathBuf> {
    let game = layout.game_dir(slug)?;
    Ok(game.parent().unwrap_or(&game).join(RUN_LOG))
}

fn is_crash_name(name: &str) -> bool {
    name.ends_with(".txt")
        && !name.contains("..")
        && !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}

fn path_of(layout: &Layout, slug: &str, kind: LogKind, name: &str) -> Result<PathBuf> {
    let game = layout.game_dir(slug)?;
    match kind {
        LogKind::Crash if is_crash_name(name) => Ok(game.join("crash-reports").join(name)),
        LogKind::Game if name == LATEST_LOG => Ok(game.join("logs").join(LATEST_LOG)),
        LogKind::Run if name == RUN_LOG => run_log(layout, slug),
        _ => Err(Error::UnsafePath(name.to_string())),
    }
}

fn entry(kind: LogKind, name: &str, path: &std::path::Path) -> Option<LogFile> {
    let meta = fs::metadata(path).ok().filter(|m| m.is_file())?;
    Some(LogFile {
        kind,
        name: name.to_string(),
        size: meta.len(),
        modified: modified_secs(&meta),
    })
}

pub fn list(layout: &Layout, slug: &str) -> Result<Vec<LogFile>> {
    let game = layout.game_dir(slug)?;
    let mut files = Vec::new();
    files.extend(entry(LogKind::Run, RUN_LOG, &run_log(layout, slug)?));
    files.extend(entry(
        LogKind::Game,
        LATEST_LOG,
        &game.join("logs").join(LATEST_LOG),
    ));
    let mut crashes = Vec::new();
    if let Ok(read) = fs::read_dir(game.join("crash-reports")) {
        for item in read.flatten() {
            let name = item.file_name().to_string_lossy().into_owned();
            if is_crash_name(&name) {
                crashes.extend(entry(LogKind::Crash, &name, &item.path()));
            }
        }
    }
    crashes.sort_by(|a, b| b.modified.cmp(&a.modified).then(b.name.cmp(&a.name)));
    crashes.truncate(MAX_CRASH_REPORTS);
    files.extend(crashes);
    Ok(files)
}

pub fn read(layout: &Layout, slug: &str, kind: LogKind, name: &str) -> Result<String> {
    let path = path_of(layout, slug, kind, name)?;
    let mut file = File::open(&path).at(&path)?;
    let size = file.metadata().at(&path)?.len();
    let mut skipped = false;
    if size > MAX_READ_BYTES {
        file.seek(SeekFrom::Start(size - MAX_READ_BYTES))
            .at(&path)?;
        skipped = true;
    }
    let mut bytes = Vec::new();
    file.take(MAX_READ_BYTES)
        .read_to_end(&mut bytes)
        .at(&path)?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let text = if skipped {
        match text.split_once('\n') {
            Some((_, rest)) => format!("(앞부분 생략, 마지막 {}KB)\n{rest}", MAX_READ_BYTES / 1024),
            None => text,
        }
    } else {
        text
    };
    Ok(redact(&text))
}

pub fn folder(layout: &Layout, slug: &str) -> Result<PathBuf> {
    let game = layout.game_dir(slug)?;
    let target = game.parent().map(PathBuf::from).unwrap_or(game);
    if !target.is_dir() {
        return Err(Error::Other(
            "아직 이 서버를 실행한 기록이 없습니다".to_string(),
        ));
    }
    Ok(target)
}

fn is_token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '=' | '+' | '/')
}

fn run_len(text: &str) -> usize {
    text.char_indices()
        .find(|(_, c)| !is_token_char(*c))
        .map(|(i, _)| i)
        .unwrap_or(text.len())
}

fn mask_after(
    text: &str,
    marker: &str,
    min_len: usize,
    case_insensitive: bool,
    gap: usize,
) -> String {
    let haystack = if case_insensitive {
        text.to_ascii_lowercase()
    } else {
        text.to_string()
    };
    let marker = if case_insensitive {
        marker.to_ascii_lowercase()
    } else {
        marker.to_string()
    };
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0;
    while let Some(found) = haystack[cursor..].find(&marker) {
        let start = cursor + found;
        let after = start + marker.len();
        out.push_str(&text[cursor..after]);
        let tail = &text[after..];
        let skip: usize = tail
            .char_indices()
            .take(gap + 1)
            .take_while(|(_, c)| !is_token_char(*c) && *c != '\n')
            .map(|(i, c)| i + c.len_utf8())
            .last()
            .unwrap_or(0);
        let value = &tail[skip..];
        let length = run_len(value);
        if length >= min_len {
            out.push_str(&tail[..skip]);
            out.push_str(MASK);
            cursor = after + skip + length;
        } else {
            cursor = after;
        }
    }
    out.push_str(&text[cursor..]);
    out
}

fn mask_jwt(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0;
    while let Some(found) = text[cursor..].find("eyJ") {
        let start = cursor + found;
        let length = run_len(&text[start..]);
        out.push_str(&text[cursor..start]);
        if length >= 20 {
            out.push_str(MASK);
        } else {
            out.push_str(&text[start..start + length]);
        }
        cursor = start + length;
    }
    out.push_str(&text[cursor..]);
    out
}

fn mask_user_dirs(text: &str) -> String {
    let mut result = text.to_string();
    for marker in ["Users\\", "Users/", "/home/"] {
        let mut out = String::with_capacity(result.len());
        let mut cursor = 0;
        while let Some(found) = result[cursor..].find(marker) {
            let start = cursor + found + marker.len();
            out.push_str(&result[cursor..start]);
            let length = result[start..]
                .char_indices()
                .find(|(_, c)| matches!(c, '\\' | '/' | '"' | '\'' | ' ' | '\n' | '\r' | ',' | ':'))
                .map(|(i, _)| i)
                .unwrap_or(result.len() - start);
            let name = &result[start..start + length];
            if name.is_empty() || name == USER_MASK {
                out.push_str(name);
            } else {
                out.push_str(USER_MASK);
            }
            cursor = start + length;
        }
        out.push_str(&result[cursor..]);
        result = out;
    }
    result
}

pub fn redact(text: &str) -> String {
    let text = mask_jwt(text);
    let text = mask_after(&text, "accessToken", 16, true, 6);
    let text = mask_after(&text, "Bearer ", 16, false, 0);
    let text = mask_after(&text, "token:", 16, false, 0);
    mask_user_dirs(&text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("gt-diag-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        root
    }

    #[test]
    fn masks_jwt_tokens() {
        let text = "a eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.abcDEF_-123 b";
        assert_eq!(redact(text), format!("a {MASK} b"));
    }

    #[test]
    fn keeps_short_eyj_words() {
        assert_eq!(redact("eyJ short"), "eyJ short");
    }

    #[test]
    fn masks_access_token_values_in_arguments() {
        let list =
            redact("--uuid, abc, --accessToken, AAAAAAAAAAAAAAAAAAAAAAAA, --clientId, , --xuid, 1");
        assert!(!list.contains("AAAA"));
        assert!(list.contains("--clientId"));
        let spaced = redact("--accessToken BBBBBBBBBBBBBBBBBBBBBBBB --xuid 1");
        assert!(!spaced.contains("BBBB"));
        assert!(spaced.contains("--xuid 1"));
    }

    #[test]
    fn keeps_already_masked_and_short_values() {
        assert_eq!(
            redact("--accessToken, **********, --clientId"),
            "--accessToken, **********, --clientId"
        );
        assert_eq!(redact("accessToken: ok"), "accessToken: ok");
    }

    #[test]
    fn masks_bearer_and_legacy_session_tokens() {
        let text = redact(
            "Authorization: Bearer CCCCCCCCCCCCCCCCCCCC end token:DDDDDDDDDDDDDDDDDDDD:uuid",
        );
        assert!(!text.contains("CCCC") && !text.contains("DDDD"));
        assert!(text.contains("end"));
    }

    #[test]
    fn masks_user_names_in_paths() {
        assert_eq!(
            redact(r"C:\Users\gotiger\AppData\Roaming\x"),
            r"C:\Users\<사용자>\AppData\Roaming\x"
        );
        assert_eq!(redact("/home/kim/dev/x"), "/home/<사용자>/dev/x");
        assert_eq!(redact(r"C:\Users\<사용자>\a"), r"C:\Users\<사용자>\a");
    }

    #[test]
    fn lists_newest_crash_reports_and_rejects_bad_names() {
        let root = temp_root("list");
        let layout = Layout::new(&root);
        let game = layout.game_dir("srv").unwrap();
        fs::create_dir_all(game.join("crash-reports")).unwrap();
        fs::create_dir_all(game.join("logs")).unwrap();
        fs::write(game.join("crash-reports").join("crash-a.txt"), "a").unwrap();
        fs::write(game.join("crash-reports").join("notes.md"), "x").unwrap();
        fs::write(game.join("logs").join("latest.log"), "log").unwrap();
        fs::write(game.parent().unwrap().join("last-run.log"), "run").unwrap();
        let files = list(&layout, "srv").unwrap();
        let names: Vec<&str> = files.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["last-run.log", "latest.log", "crash-a.txt"]);
        assert!(read(&layout, "srv", LogKind::Crash, "../x.txt").is_err());
        assert!(read(&layout, "srv", LogKind::Crash, "a/b.txt").is_err());
        assert!(read(&layout, "srv", LogKind::Game, "other.log").is_err());
        assert!(read(&layout, "../x", LogKind::Game, LATEST_LOG).is_err());
        assert_eq!(
            read(&layout, "srv", LogKind::Game, LATEST_LOG).unwrap(),
            "log"
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn reads_only_the_tail_of_large_files_and_redacts_it() {
        let root = temp_root("tail");
        let layout = Layout::new(&root);
        let game = layout.game_dir("srv").unwrap();
        fs::create_dir_all(game.join("logs")).unwrap();
        let mut big = "x\n".repeat(MAX_READ_BYTES as usize);
        big.push_str("--accessToken, EEEEEEEEEEEEEEEEEEEEEEEE\n");
        fs::write(game.join("logs").join("latest.log"), big).unwrap();
        let text = read(&layout, "srv", LogKind::Game, LATEST_LOG).unwrap();
        assert!(text.starts_with("(앞부분 생략"));
        assert!(text.len() <= MAX_READ_BYTES as usize + 100);
        assert!(!text.contains("EEEE"));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn folder_requires_a_prior_run() {
        let root = temp_root("folder");
        let layout = Layout::new(&root);
        assert!(folder(&layout, "srv").is_err());
        fs::create_dir_all(layout.game_dir("srv").unwrap()).unwrap();
        assert!(folder(&layout, "srv").unwrap().ends_with("srv"));
        fs::remove_dir_all(&root).unwrap();
    }
}
