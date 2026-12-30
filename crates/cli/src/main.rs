use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use gt_core::auth::{Accounts, DEFAULT_APP_ID};
use gt_core::layout::Layout;
use gt_core::manifest::Manifest;
use gt_core::sync::{SyncEvent, SyncOptions, sync};

type Flags = HashMap<String, Vec<String>>;

fn usage() -> ExitCode {
    eprintln!(
        "사용법:\n  gt-cli sync --manifest <파일> --root <폴더> [--enable <경로>]... [--disable <경로>]...\n  gt-cli login --root <폴더>\n  gt-cli accounts --root <폴더>\n  gt-cli session --root <폴더> --uuid <UUID>"
    );
    ExitCode::from(2)
}

fn parse_flags(args: Vec<String>) -> Option<Flags> {
    let mut flags = Flags::new();
    let mut iter = args.into_iter();
    while let Some(flag) = iter.next() {
        let name = flag.strip_prefix("--")?.to_string();
        flags.entry(name).or_default().push(iter.next()?);
    }
    Some(flags)
}

fn one(flags: &Flags, name: &str) -> Option<String> {
    flags.get(name).and_then(|v| v.first().cloned())
}

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let Some(command) = args.next() else {
        return usage();
    };
    let Some(flags) = parse_flags(args.collect()) else {
        return usage();
    };
    let Some(root) = one(&flags, "root") else {
        return usage();
    };
    let layout = Layout::new(root);
    match command.as_str() {
        "sync" => run_sync(&layout, &flags),
        "login" => run_login(&layout),
        "accounts" => run_accounts(&layout),
        "session" => run_session(&layout, &flags),
        _ => usage(),
    }
}

fn fail(message: impl std::fmt::Display) -> ExitCode {
    eprintln!("{message}");
    ExitCode::FAILURE
}

fn run_sync(layout: &Layout, flags: &Flags) -> ExitCode {
    let Some(manifest_path) = one(flags, "manifest").map(PathBuf::from) else {
        return usage();
    };
    let mut options = SyncOptions::default();
    for path in flags.get("enable").into_iter().flatten() {
        options.optional.insert(path.clone(), true);
    }
    for path in flags.get("disable").into_iter().flatten() {
        options.optional.insert(path.clone(), false);
    }
    let json = match fs::read_to_string(&manifest_path) {
        Ok(json) => json,
        Err(e) => return fail(format!("{}: {e}", manifest_path.display())),
    };
    let manifest = match Manifest::parse(&json) {
        Ok(manifest) => manifest,
        Err(e) => return fail(e),
    };
    let mut last_percent = u32::MAX;
    let result = sync(layout, &manifest, &options, |event| {
        if let SyncEvent::Download {
            count,
            total_count,
            size,
            total_size,
        } = event
        {
            let percent = if total_size == 0 {
                0
            } else {
                (u64::from(size) * 100 / u64::from(total_size)) as u32
            };
            if percent != last_percent {
                last_percent = percent;
                eprint!("\r받는 중 {count}/{total_count} {percent}%");
            }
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
        Err(e) => fail(e),
    }
}

fn run_login(layout: &Layout) -> ExitCode {
    let accounts = Accounts::new(layout, DEFAULT_APP_ID);
    let pending = match accounts.begin_login() {
        Ok(pending) => pending,
        Err(e) => return fail(e),
    };
    let prompt = pending.prompt();
    println!("주소: {}", prompt.verification_uri);
    println!("코드: {}", prompt.user_code);
    match pending.wait() {
        Ok(info) => {
            println!("로그인했습니다: {} ({})", info.username, info.uuid);
            ExitCode::SUCCESS
        }
        Err(e) => fail(e),
    }
}

fn run_accounts(layout: &Layout) -> ExitCode {
    match Accounts::new(layout, DEFAULT_APP_ID).list() {
        Ok(list) => {
            for info in list {
                println!("{} {}", info.uuid, info.username);
            }
            ExitCode::SUCCESS
        }
        Err(e) => fail(e),
    }
}

fn run_session(layout: &Layout, flags: &Flags) -> ExitCode {
    let Some(uuid) = one(flags, "uuid") else {
        return usage();
    };
    match Accounts::new(layout, DEFAULT_APP_ID).session(&uuid) {
        Ok(session) => {
            let info = session.info();
            println!("세션 유효: {} ({})", info.username, info.uuid);
            ExitCode::SUCCESS
        }
        Err(e) => fail(e),
    }
}
