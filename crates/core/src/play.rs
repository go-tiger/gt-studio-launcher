use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::sleep;
use std::time::Duration;

use serde::Serialize;

use crate::auth::{Accounts, DEFAULT_APP_ID};
use crate::catalog::Catalog;
use crate::error::{Error, Result};
use crate::game::{GameEvent, LaunchOptions, launch};
use crate::layout::Layout;
use crate::manifest::ServerStatus;
use crate::members::MembersAuth;
use crate::settings::Settings;
use crate::sync::{SyncEvent, SyncOptions, reset_managed_dirs, sync};
use crate::synced;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PlayEvent {
    Phase { name: String },
    Sync { event: SyncEvent },
    Game { event: GameEvent },
    Started { pid: u32 },
    Exited { success: bool, code: Option<i32> },
}

#[derive(Debug, Clone)]
pub struct PlayRequest {
    pub slug: String,
    pub uuid: String,
    pub optional: HashMap<String, bool>,
    pub auto_join: bool,
    pub launch: bool,
    pub recheck: bool,
    pub reset: bool,
}

fn check(cancel: &AtomicBool) -> Result<()> {
    if cancel.load(Ordering::Relaxed) {
        Err(Error::Cancelled)
    } else {
        Ok(())
    }
}

pub fn play(
    layout: &Layout,
    settings: &Settings,
    members: &MembersAuth,
    request: &PlayRequest,
    cancel: &AtomicBool,
    mut on_event: impl FnMut(PlayEvent),
) -> Result<()> {
    let phase = |on_event: &mut dyn FnMut(PlayEvent), name: &str| {
        on_event(PlayEvent::Phase {
            name: name.to_string(),
        });
    };

    phase(&mut on_event, "로그인을 확인하는 중");
    let session = Accounts::new(layout, DEFAULT_APP_ID).session(&request.uuid)?;
    check(cancel)?;

    phase(&mut on_event, "서버 정보를 확인하는 중");
    let fetched =
        Catalog::new(layout, settings, members).manifest(&request.slug, Some(&session))?;
    if let Some(warning) = &fetched.warning {
        phase(&mut on_event, warning);
    }
    if fetched.from_cache {
        phase(
            &mut on_event,
            "서버에 연결하지 못해 마지막으로 받은 정보를 사용합니다",
        );
    }
    let manifest = fetched.value;
    if manifest.status == ServerStatus::Closed {
        let reason = manifest
            .status_message
            .as_deref()
            .filter(|text| !text.trim().is_empty())
            .map(|text| format!(": {text}"))
            .unwrap_or_default();
        return Err(Error::ServerClosed(reason));
    }
    check(cancel)?;

    if request.reset {
        phase(&mut on_event, "게임 파일을 초기화하는 중");
        reset_managed_dirs(layout, &manifest)?;
        check(cancel)?;
    }

    phase(&mut on_event, "모드와 파일을 맞추는 중");
    let options = SyncOptions {
        optional: request.optional.clone(),
        recheck: request.recheck || request.reset,
    };
    let report = sync(layout, &manifest, &options, |event| {
        on_event(PlayEvent::Sync { event });
    })?;
    if request.reset {
        phase(
            &mut on_event,
            "게임 파일을 초기화했습니다. 서버 파일을 다시 맞췄습니다",
        );
    } else if request.recheck {
        let fixed = report.linked + report.copied + report.removed.len();
        let text = if fixed == 0 && report.downloaded == 0 && report.repaired_store == 0 {
            "파일 검사를 마쳤습니다. 문제가 있는 파일은 없습니다".to_string()
        } else {
            format!(
                "파일 검사를 마쳤습니다. 문제가 있던 파일 {}개를 바로잡았습니다",
                fixed.max(report.downloaded)
            )
        };
        phase(&mut on_event, &text);
    }
    let _ = synced::record(layout, &settings.api_base, &request.slug, manifest.revision);
    check(cancel)?;

    if !request.launch {
        return Ok(());
    }

    phase(&mut on_event, "게임을 준비하는 중");
    let launch_options = LaunchOptions {
        auto_join: request.auto_join,
        memory_max_mb: settings.effective_memory_for(&request.slug),
        display: settings.effective_display_for(&request.slug),
        jvm: match settings.effective_java_for(&request.slug) {
            crate::settings::JavaChoice::Auto => crate::game::JvmChoice::MojangThenSystem,
            crate::settings::JavaChoice::Bundled => crate::game::JvmChoice::Mojang,
            crate::settings::JavaChoice::System => crate::game::JvmChoice::System,
            crate::settings::JavaChoice::Path(path) => {
                if !std::path::Path::new(&path).is_file() {
                    return Err(Error::Other(format!(
                        "선택한 자바를 찾을 수 없습니다: {path}. 설정에서 다른 자바를 고르거나 자동으로 바꿔 주세요"
                    )));
                }
                crate::game::JvmChoice::Static(std::path::PathBuf::from(path))
            }
        },
    };
    let mut game = launch(layout, &manifest, &session, &launch_options, |event| {
        on_event(PlayEvent::Game { event });
    })?;
    on_event(PlayEvent::Started { pid: game.id() });

    loop {
        if let Some(status) = game.try_wait()? {
            on_event(PlayEvent::Exited {
                success: status.success(),
                code: status.code(),
            });
            return Ok(());
        }
        if cancel.load(Ordering::Relaxed) {
            game.kill()?;
            on_event(PlayEvent::Exited {
                success: true,
                code: None,
            });
            return Ok(());
        }
        sleep(Duration::from_millis(300));
    }
}
