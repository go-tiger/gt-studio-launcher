use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use portablemc::download::{Batch, Handler};
use serde::Serialize;

use crate::error::{Error, IoContext, Result};
use crate::hash::{Sha1Bytes, parse_sha1, to_hex};
use crate::hash_cache::HashCache;
use crate::layout::Layout;
use crate::manifest::{Manifest, ManifestFile, Overwrite, Requirement};

#[derive(Debug, Clone, Default)]
pub struct SyncOptions {
    pub optional: HashMap<String, bool>,
    pub recheck: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SyncEvent {
    Verifying {
        done: usize,
        total: usize,
    },
    Download {
        count: u32,
        total_count: u32,
        size: u32,
        total_size: u32,
    },
    Placing {
        done: usize,
        total: usize,
    },
    Cleaning,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct SyncReport {
    pub files: usize,
    pub skipped_optional: usize,
    pub downloaded: usize,
    pub downloaded_bytes: u64,
    pub repaired_store: usize,
    pub linked: usize,
    pub copied: usize,
    pub kept: usize,
    pub removed: Vec<String>,
}

struct Progress<'a, F: FnMut(SyncEvent)>(&'a mut F);

impl<F: FnMut(SyncEvent)> Handler for Progress<'_, F> {
    fn on_progress(&mut self, count: u32, total_count: u32, size: u32, total_size: u32) {
        (self.0)(SyncEvent::Download {
            count,
            total_count,
            size,
            total_size,
        });
    }
}

pub fn is_enabled(file: &ManifestFile, options: &SyncOptions) -> bool {
    match file.requirement {
        Requirement::Required => true,
        Requirement::OptionalOn => options.optional.get(&file.path).copied().unwrap_or(true),
        Requirement::OptionalOff => options.optional.get(&file.path).copied().unwrap_or(false),
    }
}

fn path_key(path: &str) -> String {
    if cfg!(windows) {
        path.to_lowercase()
    } else {
        path.to_string()
    }
}

fn sha_of(file: &ManifestFile) -> Result<Sha1Bytes> {
    parse_sha1(&file.sha1).ok_or_else(|| Error::Manifest(format!("sha1 형식 오류: {}", file.path)))
}

fn matches(cache: &mut HashCache, path: &Path, size: u64, sha: &Sha1Bytes) -> bool {
    match fs::metadata(path) {
        Ok(meta) if meta.is_file() && meta.len() == size => cache
            .sha1(path)
            .map(|actual| &actual == sha)
            .unwrap_or(false),
        _ => false,
    }
}

fn is_linkable(path: &str) -> bool {
    let lower = path.to_lowercase();
    (lower.starts_with("mods/") && lower.ends_with(".jar"))
        || ((lower.starts_with("resourcepacks/") || lower.starts_with("shaderpacks/"))
            && lower.ends_with(".zip"))
}

pub fn reset_managed_dirs(layout: &Layout, manifest: &Manifest) -> Result<usize> {
    manifest.validate()?;
    let game_dir = layout.game_dir(&manifest.server.slug)?;
    let mut removed = 0;
    for dir in &manifest.managed_dirs {
        let path = game_dir.join(dir);
        if path.is_dir() {
            fs::remove_dir_all(&path).at(&path)?;
            removed += 1;
        }
    }
    Ok(removed)
}

pub fn sync(
    layout: &Layout,
    manifest: &Manifest,
    options: &SyncOptions,
    mut report_event: impl FnMut(SyncEvent),
) -> Result<SyncReport> {
    manifest.validate()?;
    let game_dir = layout.game_dir(&manifest.server.slug)?;
    fs::create_dir_all(&game_dir).at(&game_dir)?;
    let mut cache = HashCache::load(layout);
    if options.recheck {
        cache.clear();
    }

    let mut report = SyncReport::default();
    let enabled: Vec<&ManifestFile> = manifest
        .files
        .iter()
        .filter(|file| is_enabled(file, options))
        .collect();
    report.files = enabled.len();
    report.skipped_optional = manifest.files.len() - enabled.len();

    let mut unique: Vec<&ManifestFile> = Vec::new();
    let mut seen = HashSet::new();
    for file in &enabled {
        if seen.insert(file.store_path.as_str()) {
            unique.push(file);
        }
    }

    let mut missing: Vec<&ManifestFile> = Vec::new();
    for (index, file) in unique.iter().enumerate() {
        report_event(SyncEvent::Verifying {
            done: index,
            total: unique.len(),
        });
        let store_file = layout.store_file(&file.store_path)?;
        let sha = sha_of(file)?;
        if !matches(&mut cache, &store_file, file.size, &sha) {
            if store_file.exists() {
                report.repaired_store += 1;
            }
            missing.push(file);
        }
    }
    report_event(SyncEvent::Verifying {
        done: unique.len(),
        total: unique.len(),
    });

    download_missing(layout, &missing, &mut cache, &mut report, &mut report_event)?;

    for (index, file) in enabled.iter().enumerate() {
        report_event(SyncEvent::Placing {
            done: index,
            total: enabled.len(),
        });
        let store_file = layout.store_file(&file.store_path)?;
        let target = game_dir.join(&file.path);
        let sha = sha_of(file)?;
        match place(&mut cache, &store_file, &target, file, &sha)? {
            Placed::Linked => report.linked += 1,
            Placed::Copied => report.copied += 1,
            Placed::Kept => report.kept += 1,
        }
    }
    report_event(SyncEvent::Placing {
        done: enabled.len(),
        total: enabled.len(),
    });

    report_event(SyncEvent::Cleaning);
    let expected: HashSet<String> = enabled.iter().map(|f| path_key(&f.path)).collect();
    for dir in &manifest.managed_dirs {
        let root = game_dir.join(dir);
        if root.is_dir() {
            clean(&root, dir, &expected, &mut report.removed)?;
        }
    }
    Ok(report)
}

fn download_missing(
    layout: &Layout,
    missing: &[&ManifestFile],
    cache: &mut HashCache,
    report: &mut SyncReport,
    report_event: &mut impl FnMut(SyncEvent),
) -> Result<()> {
    if missing.is_empty() {
        return Ok(());
    }
    let tmp_dir = layout.tmp_dir();
    fs::create_dir_all(&tmp_dir).at(&tmp_dir)?;

    let mut batch = Batch::new();
    let mut pending: Vec<(PathBuf, PathBuf, u64)> = Vec::new();
    for file in missing {
        let size = u32::try_from(file.size)
            .map_err(|_| Error::Manifest(format!("파일이 너무 큽니다: {}", file.path)))?;
        let sha = sha_of(file)?;
        let tmp = tmp_dir.join(format!("{}.part", to_hex(&sha)));
        let _ = fs::remove_file(&tmp);
        let entry = batch.push(file.url.as_str(), tmp.as_path());
        entry.set_expected_size(Some(size));
        entry.set_expected_sha1(Some(sha));
        pending.push((tmp, layout.store_file(&file.store_path)?, file.size));
    }

    let result = batch
        .download(Progress(report_event))
        .map_err(|e| Error::Download(e.to_string()))?;
    if result.has_errors() {
        let first = result
            .iter_errors()
            .next()
            .map(|e| format!("{} ({:?})", e.url(), e.kind()))
            .unwrap_or_default();
        for (tmp, _, _) in &pending {
            let _ = fs::remove_file(tmp);
        }
        return Err(Error::Download(first));
    }

    for (tmp, store_file, size) in pending {
        if let Some(parent) = store_file.parent() {
            fs::create_dir_all(parent).at(parent)?;
        }
        let _ = fs::remove_file(&store_file);
        fs::rename(&tmp, &store_file).at(&store_file)?;
        if let Some(sha) = missing
            .iter()
            .find(|f| {
                layout.store_file(&f.store_path).ok().as_deref() == Some(store_file.as_path())
            })
            .and_then(|f| sha_of(f).ok())
        {
            cache.remember(&store_file, &sha);
        }
        report.downloaded += 1;
        report.downloaded_bytes += size;
    }
    Ok(())
}

enum Placed {
    Linked,
    Copied,
    Kept,
}

fn place(
    cache: &mut HashCache,
    store: &Path,
    target: &Path,
    file: &ManifestFile,
    sha: &Sha1Bytes,
) -> Result<Placed> {
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent).at(parent)?;
    }
    match file.overwrite {
        Overwrite::Once => {
            if target.symlink_metadata().is_ok() {
                return Ok(Placed::Kept);
            }
            copy_atomic(store, target)?;
            cache.remember(target, sha);
            Ok(Placed::Copied)
        }
        Overwrite::Always => {
            if matches(cache, target, file.size, sha) {
                return Ok(Placed::Kept);
            }
            if let Ok(meta) = target.symlink_metadata() {
                if meta.is_dir() {
                    return Err(Error::Other(format!(
                        "파일 자리에 폴더가 있습니다: {}",
                        target.display()
                    )));
                }
                fs::remove_file(target).at(target)?;
            }
            if is_linkable(&file.path) && fs::hard_link(store, target).is_ok() {
                cache.remember(target, sha);
                return Ok(Placed::Linked);
            }
            copy_atomic(store, target)?;
            cache.remember(target, sha);
            Ok(Placed::Copied)
        }
    }
}

fn copy_atomic(from: &Path, to: &Path) -> Result<()> {
    let name = to
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let part = to.with_file_name(format!("{name}.gt-part"));
    fs::copy(from, &part).at(&part)?;
    fs::rename(&part, to).at(to)?;
    Ok(())
}

fn clean(
    dir: &Path,
    rel_prefix: &str,
    expected: &HashSet<String>,
    removed: &mut Vec<String>,
) -> Result<()> {
    for entry in fs::read_dir(dir).at(dir)? {
        let entry = entry.at(dir)?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let rel = format!("{rel_prefix}/{name}");
        let file_type = entry.file_type().at(&entry.path())?;
        if file_type.is_dir() {
            clean(&entry.path(), &rel, expected, removed)?;
        } else if !expected.contains(&path_key(&rel)) {
            fs::remove_file(entry.path()).at(&entry.path())?;
            removed.push(rel);
        }
    }
    Ok(())
}
