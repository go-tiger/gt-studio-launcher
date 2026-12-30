use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;
use std::thread::sleep;
use std::time::{Duration, Instant};

use gt_core::auth::{Accounts, DEFAULT_APP_ID};
use gt_core::game::{GameEvent, LaunchOptions, launch};
use gt_core::layout::Layout;
use gt_core::manifest::Manifest;
use gt_core::sync::{SyncEvent, SyncOptions, sync};

type Flags = HashMap<String, Vec<String>>;

fn usage() -> ExitCode {
    eprintln!(
        "사용법:\n  gt-cli sync --manifest <파일> --root <폴더> [--enable <경로>]... [--disable <경로>]...\n  gt-cli login --root <폴더>\n  gt-cli accounts --root <폴더>\n  gt-cli session --root <폴더> --uuid <UUID>\n  gt-cli launch --root <폴더> --manifest <파일> [--uuid <UUID>] [--join 1] [--timeout <초>] [--stop-file <파일>]"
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
        "launch" => run_launch(&layout, &flags),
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

fn run_launch(layout: &Layout, flags: &Flags) -> ExitCode {
    let Some(manifest_path) = one(flags, "manifest") else {
        return usage();
    };
    let uuid = match one(flags, "uuid") {
        Some(uuid) => uuid,
        None => match Accounts::new(layout, DEFAULT_APP_ID).list() {
            Ok(list) if list.len() == 1 => list[0].uuid.clone(),
            Ok(list) if list.is_empty() => {
                return fail("로그인한 계정이 없습니다. 먼저 로그인하세요.");
            }
            Ok(_) => return fail("계정이 여러 개입니다. --uuid 로 고르세요."),
            Err(e) => return fail(e),
        },
    };
    let json = match fs::read_to_string(&manifest_path) {
        Ok(json) => json,
        Err(e) => return fail(format!("{manifest_path}: {e}")),
    };
    let manifest = match Manifest::parse(&json) {
        Ok(manifest) => manifest,
        Err(e) => return fail(e),
    };
    let session = match Accounts::new(layout, DEFAULT_APP_ID).session(&uuid) {
        Ok(session) => session,
        Err(e) => return fail(e),
    };
    println!("계정: {}", session.info().username);

    let mut last_percent = u32::MAX;
    match sync(layout, &manifest, &SyncOptions::default(), |event| {
        if let SyncEvent::Download {
            size, total_size, ..
        } = event
        {
            let percent = if total_size == 0 {
                0
            } else {
                (u64::from(size) * 100 / u64::from(total_size)) as u32
            };
            if percent != last_percent {
                last_percent = percent;
                eprint!("\r모드 받는 중 {percent}%");
            }
        }
    }) {
        Ok(report) => println!(
            "\n동기화: 받음 {}개, 연결 {}개, 복사 {}개, 유지 {}개, 삭제 {}개",
            report.downloaded,
            report.linked,
            report.copied,
            report.kept,
            report.removed.len()
        ),
        Err(e) => return fail(e),
    }

    let options = LaunchOptions {
        auto_join: one(flags, "join").is_some(),
        ..LaunchOptions::default()
    };
    let mut last_step = u32::MAX;
    let mut game = match launch(layout, &manifest, &session, &options, |event| match event {
        GameEvent::Step { name } => println!("{name}"),
        GameEvent::Download {
            size, total_size, ..
        } => {
            let percent = if total_size == 0 {
                0
            } else {
                (u64::from(size) * 10 / u64::from(total_size)) as u32
            };
            if percent != last_step {
                last_step = percent;
                println!("  게임 파일 {}0%", percent);
            }
        }
    }) {
        Ok(game) => game,
        Err(e) => return fail(e),
    };
    println!(
        "게임 시작 pid {} 로그 {}",
        game.id(),
        game.log_file.display()
    );

    let timeout = one(flags, "timeout").and_then(|v| v.parse::<u64>().ok());
    let stop_file = one(flags, "stop-file").map(PathBuf::from);
    let started = Instant::now();
    loop {
        match game.try_wait() {
            Ok(Some(status)) => {
                println!("게임 종료 {status} ({}초)", started.elapsed().as_secs());
                return if status.success() {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::FAILURE
                };
            }
            Ok(None) => {}
            Err(e) => return fail(e),
        }
        let stop = stop_file.as_ref().is_some_and(|p| p.exists());
        let expired = timeout.is_some_and(|t| started.elapsed() > Duration::from_secs(t));
        if stop || expired {
            if let Err(e) = game.kill() {
                return fail(e);
            }
            println!(
                "게임을 멈췄습니다 ({})",
                if stop {
                    "중지 파일"
                } else {
                    "시간 초과"
                }
            );
            return ExitCode::SUCCESS;
        }
        sleep(Duration::from_millis(500));
    }
}
