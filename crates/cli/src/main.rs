use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use gt_core::layout::Layout;
use gt_core::manifest::Manifest;
use gt_core::sync::{SyncEvent, SyncOptions, sync};

fn usage() -> ExitCode {
    eprintln!(
        "사용법: gt-cli sync --manifest <파일> --root <폴더> [--enable <경로>]... [--disable <경로>]..."
    );
    ExitCode::from(2)
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("sync") => run_sync(args.collect()),
        _ => usage(),
    }
}

fn run_sync(args: Vec<String>) -> ExitCode {
    let mut manifest_path: Option<PathBuf> = None;
    let mut root: Option<PathBuf> = None;
    let mut options = SyncOptions::default();
    let mut iter = args.into_iter();
    while let Some(flag) = iter.next() {
        let Some(value) = iter.next() else {
            return usage();
        };
        match flag.as_str() {
            "--manifest" => manifest_path = Some(value.into()),
            "--root" => root = Some(value.into()),
            "--enable" => {
                options.optional.insert(value, true);
            }
            "--disable" => {
                options.optional.insert(value, false);
            }
            _ => return usage(),
        }
    }
    let (Some(manifest_path), Some(root)) = (manifest_path, root) else {
        return usage();
    };

    let json = match fs::read_to_string(&manifest_path) {
        Ok(json) => json,
        Err(e) => {
            eprintln!("{}: {e}", manifest_path.display());
            return ExitCode::FAILURE;
        }
    };
    let manifest = match Manifest::parse(&json) {
        Ok(manifest) => manifest,
        Err(e) => {
            eprintln!("{e}");
            return ExitCode::FAILURE;
        }
    };

    let layout = Layout::new(root);
    let result = sync(&layout, &manifest, &options, |event| {
        if let SyncEvent::Download {
            count,
            total_count,
            size,
            total_size,
        } = event
        {
            eprint!("\r받는 중 {count}/{total_count} ({size}/{total_size} 바이트)");
        }
    });
    eprintln!();
    match result {
        Ok(report) => {
            println!(
                "{}",
                serde_json::to_string_pretty(&report).unwrap_or_default()
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
