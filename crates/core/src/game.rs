use std::fs::{self, File};
use std::path::PathBuf;
use std::process::{Child, ExitStatus, Stdio};

use portablemc::base::{self, JvmPolicy};
use portablemc::{fabric, forge, moj};
use serde::Serialize;

use crate::auth::Session;
use crate::error::{Error, IoContext, Result};
use crate::layout::Layout;
use crate::manifest::{LoaderKind, Manifest};
use crate::memory;
use crate::settings::Display;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GameEvent {
    Step {
        name: String,
    },
    Download {
        count: u32,
        total_count: u32,
        size: u32,
        total_size: u32,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum JvmChoice {
    #[default]
    MojangThenSystem,
    Mojang,
    System,
    Static(PathBuf),
}

#[derive(Debug, Clone, Default)]
pub struct LaunchOptions {
    pub auto_join: bool,
    pub memory_max_mb: Option<u32>,
    pub jvm: JvmChoice,
    pub display: Display,
}

pub struct RunningGame {
    child: Child,
    pub log_file: PathBuf,
}

impl RunningGame {
    pub fn id(&self) -> u32 {
        self.child.id()
    }

    pub fn try_wait(&mut self) -> Result<Option<ExitStatus>> {
        self.child.try_wait().at(&self.log_file)
    }

    pub fn wait(&mut self) -> Result<ExitStatus> {
        self.child.wait().at(&self.log_file)
    }

    pub fn kill(&mut self) -> Result<()> {
        self.child.kill().at(&self.log_file)?;
        self.child.wait().at(&self.log_file)?;
        Ok(())
    }
}

struct Events<F: FnMut(GameEvent)> {
    emit: F,
    required_major: Option<u32>,
    jvm: Option<(Option<String>, bool)>,
    check_jvm: bool,
}

impl<F: FnMut(GameEvent)> Events<F> {
    fn new(emit: F, check_jvm: bool) -> Self {
        Events {
            emit,
            required_major: None,
            jvm: None,
            check_jvm,
        }
    }

    fn step(&mut self, name: &str) {
        (self.emit)(GameEvent::Step {
            name: name.to_string(),
        });
    }

    fn jvm_problem(&self) -> Option<Error> {
        if !self.check_jvm {
            return None;
        }
        let (Some(version), false) = self.jvm.as_ref().map(|(v, ok)| (v.as_ref(), *ok))? else {
            return None;
        };
        let need = match self.required_major {
            Some(major) if major <= 8 => format!("자바 {major}"),
            Some(major) => format!("자바 {major} 이상"),
            None => "더 높은 버전의 자바".to_string(),
        };
        Some(Error::Other(format!(
            "선택한 자바({version})는 이 게임과 맞지 않습니다. 이 게임은 {need}이 필요해요. 설정에서 맞는 자바를 고르거나 자동으로 바꿔 주세요"
        )))
    }
}

impl<F: FnMut(GameEvent)> base::Handler for Events<F> {
    fn on_event(&mut self, event: base::Event) {
        match event {
            base::Event::LoadedHierarchy { .. } => self.step("게임 버전 정보를 읽었습니다"),
            base::Event::LoadJvm { major_version } => {
                self.required_major = Some(major_version);
                self.step("Java를 확인하는 중");
            }
            base::Event::LoadedJvm {
                version,
                compatible,
                ..
            } => {
                self.jvm = Some((version.map(str::to_string), compatible));
                self.step("Java 준비 완료");
            }
            base::Event::LoadedAssets { .. } => self.step("에셋 목록을 읽었습니다"),
            base::Event::VerifiedAssets { .. } => self.step("에셋 확인 완료"),
            base::Event::DownloadResources { cancel } => {
                if self.jvm_problem().is_some() {
                    *cancel = true;
                } else {
                    self.step("게임 파일을 받는 중");
                }
            }
            base::Event::DownloadedResources => self.step("게임 파일 받기 완료"),
            base::Event::DownloadProgress {
                count,
                total_count,
                size,
                total_size,
            } => (self.emit)(GameEvent::Download {
                count,
                total_count,
                size,
                total_size,
            }),
            _ => {}
        }
    }
}

impl<F: FnMut(GameEvent)> moj::Handler for Events<F> {
    fn on_event(&mut self, event: moj::Event) {
        match event {
            moj::Event::Base(event) => base::Handler::on_event(self, event),
            moj::Event::FetchVersion { .. } => self.step("게임 버전을 가져오는 중"),
            _ => {}
        }
    }
}

impl<F: FnMut(GameEvent)> fabric::Handler for Events<F> {
    fn on_event(&mut self, event: fabric::Event) {
        match event {
            fabric::Event::Mojang(event) => moj::Handler::on_event(self, event),
            fabric::Event::FetchVersion { .. } => self.step("Fabric 로더 정보를 가져오는 중"),
            _ => {}
        }
    }
}

impl<F: FnMut(GameEvent)> forge::Handler for Events<F> {
    fn on_event(&mut self, event: forge::Event) {
        match event {
            forge::Event::Mojang(event) => moj::Handler::on_event(self, event),
            forge::Event::FetchInstaller { .. } => self.step("로더 설치 파일을 받는 중"),
            forge::Event::InstallingGame => self.step("로더 설치를 위해 게임을 준비하는 중"),
            forge::Event::RunInstallerProcessor { .. } => self.step("로더를 설치하는 중"),
            forge::Event::Installed => self.step("로더 설치 완료"),
            _ => {}
        }
    }
}

pub fn parse_address(address: &str) -> Option<(String, u16)> {
    let address = address.trim();
    if address.is_empty() {
        return None;
    }
    match address.rsplit_once(':') {
        Some((host, port)) if !host.is_empty() => Some((host.to_string(), port.parse().ok()?)),
        Some(_) => None,
        None => Some((address.to_string(), 25565)),
    }
}

pub fn forge_version_name(manifest: &Manifest) -> String {
    let loader = &manifest.game.loader;
    match loader.kind {
        LoaderKind::Forge => format!("{}-{}", manifest.game.minecraft_version, loader.version),
        _ => loader.version.clone(),
    }
}

fn configure(
    installer: &mut moj::Installer,
    layout: &Layout,
    manifest: &Manifest,
    session: &Session,
    options: &LaunchOptions,
) -> Result<()> {
    let game_dir = layout.game_dir(&manifest.server.slug)?;
    fs::create_dir_all(&game_dir).at(&game_dir)?;
    let policy = match &options.jvm {
        JvmChoice::MojangThenSystem => JvmPolicy::MojangThenSystem,
        JvmChoice::Mojang => JvmPolicy::Mojang,
        JvmChoice::System => JvmPolicy::System,
        JvmChoice::Static(path) => JvmPolicy::Static(path.clone()),
    };
    let base = installer.base_mut();
    base.set_main_dir(layout.main_dir());
    base.set_mc_dir(game_dir);
    base.set_jvm_policy(policy);
    installer.set_resolution(options.display.width, options.display.height);
    let uuid = session
        .info()
        .uuid
        .parse()
        .map_err(|_| Error::Auth("계정 UUID 형식이 올바르지 않습니다".to_string()))?;
    installer.set_auth_offline(uuid, session.info().username);
    if options.auto_join
        && let Some((host, port)) = manifest.server.address.as_deref().and_then(parse_address)
    {
        installer.set_quick_play(moj::QuickPlay::Multiplayer { host, port });
    }
    Ok(())
}

fn set_value(args: &mut [String], flag: &str, value: &str, required: bool) -> Result<()> {
    let positions: Vec<usize> = args
        .iter()
        .enumerate()
        .filter(|(_, arg)| arg.as_str() == flag)
        .map(|(index, _)| index)
        .collect();
    match positions.as_slice() {
        [] if required => Err(Error::Auth(format!("게임 인자에 {flag} 가 없습니다"))),
        [] => Ok(()),
        [index] => match args.get_mut(index + 1) {
            Some(slot) => {
                *slot = value.to_string();
                Ok(())
            }
            None => Err(Error::Auth(format!(
                "게임 인자 {flag} 의 값 자리가 없습니다"
            ))),
        },
        _ => Err(Error::Auth(format!(
            "게임 인자에 {flag} 가 여러 번 있습니다"
        ))),
    }
}

pub fn inject_auth(args: &mut [String], session: &Session) -> Result<()> {
    if session.access_token().is_empty() {
        return Err(Error::LoginRequired);
    }
    set_value(args, "--accessToken", session.access_token(), true)?;
    set_value(args, "--xuid", session.xuid(), false)?;
    set_value(args, "--userType", "msa", false)?;
    Ok(())
}

pub fn prepare(
    layout: &Layout,
    manifest: &Manifest,
    session: &Session,
    options: &LaunchOptions,
    on_event: impl FnMut(GameEvent),
) -> Result<base::Game> {
    let mut events = Events::new(on_event, matches!(options.jvm, JvmChoice::Static(_)));
    events.step("게임 설치를 확인하는 중");
    let game_version = manifest.game.minecraft_version.clone();
    let loader = &manifest.game.loader;
    let mut game = match loader.kind {
        LoaderKind::Fabric => {
            let mut installer = fabric::Installer::new(
                fabric::Loader::Fabric,
                fabric::GameVersion::Name(game_version),
                fabric::LoaderVersion::Name(loader.version.clone()),
            );
            configure(installer.mojang_mut(), layout, manifest, session, options)?;
            match installer.install(&mut events) {
                Ok(game) => game,
                Err(e) => {
                    return Err(events
                        .jvm_problem()
                        .unwrap_or_else(|| Error::Other(chain(&e))));
                }
            }
        }
        LoaderKind::Forge | LoaderKind::NeoForge => {
            let kind = if loader.kind == LoaderKind::Forge {
                forge::Loader::Forge
            } else {
                forge::Loader::NeoForge
            };
            let mut installer =
                forge::Installer::new(kind, forge::Version::Name(forge_version_name(manifest)));
            configure(installer.mojang_mut(), layout, manifest, session, options)?;
            match installer.install(&mut events) {
                Ok(game) => game,
                Err(e) => {
                    return Err(events
                        .jvm_problem()
                        .unwrap_or_else(|| Error::Other(chain(&e))));
                }
            }
        }
    };
    inject_auth(&mut game.game_args, session)?;
    if options.display.fullscreen {
        game.game_args.push("--fullscreen".to_string());
    }
    let plan = memory::plan(
        &manifest.memory,
        options.memory_max_mb,
        memory::system_memory_mb(),
    );
    if let Some(notice) = &plan.notice {
        events.step(notice);
    }
    for (index, arg) in memory::jvm_args(&plan).into_iter().enumerate() {
        game.jvm_args.insert(index, arg);
    }
    Ok(game)
}

pub fn launch(
    layout: &Layout,
    manifest: &Manifest,
    session: &Session,
    options: &LaunchOptions,
    on_event: impl FnMut(GameEvent),
) -> Result<RunningGame> {
    let game = prepare(layout, manifest, session, options, on_event)?;
    let log_file = layout.run_log(&manifest.server.slug)?;
    if let Some(parent) = log_file.parent() {
        fs::create_dir_all(parent).at(parent)?;
    }
    let out = File::create(&log_file).at(&log_file)?;
    let err = out.try_clone().at(&log_file)?;
    let mut command = game.command();
    command
        .stdin(Stdio::null())
        .stdout(Stdio::from(out))
        .stderr(Stdio::from(err));
    let child = command
        .spawn()
        .map_err(|e| Error::Other(format!("게임을 시작하지 못했습니다: {e}")))?;
    Ok(RunningGame { child, log_file })
}

fn chain(error: &dyn std::error::Error) -> String {
    let mut message = error.to_string();
    let mut source = error.source();
    while let Some(inner) = source {
        message.push_str(": ");
        message.push_str(&inner.to_string());
        source = inner.source();
    }
    message
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(token: &str) -> Session {
        Session::new(
            crate::auth::AccountInfo {
                uuid: "069a79f444e94726a5befca90e38aaf5".to_string(),
                username: "Notch".to_string(),
            },
            "2533",
            token,
        )
    }

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn injects_token_and_xuid_into_their_value_slots() {
        let mut list = args(&[
            "--username",
            "Notch",
            "--accessToken",
            "",
            "--clientId",
            "",
            "--xuid",
            "",
            "--width",
            "1",
        ]);
        inject_auth(&mut list, &session("TOKEN")).unwrap();
        assert_eq!(list[3], "TOKEN");
        assert_eq!(list[5], "");
        assert_eq!(list[7], "2533");
        assert_eq!(list[1], "Notch");
    }

    #[test]
    fn changes_user_type_only_when_present() {
        let mut with = args(&["--accessToken", "", "--userType", ""]);
        inject_auth(&mut with, &session("T")).unwrap();
        assert_eq!(with[3], "msa");
        let mut without = args(&["--accessToken", ""]);
        inject_auth(&mut without, &session("T")).unwrap();
        assert_eq!(without.len(), 2);
    }

    #[test]
    fn fails_without_a_usable_access_token_slot() {
        assert!(inject_auth(&mut args(&["--username", "x"]), &session("T")).is_err());
        assert!(inject_auth(&mut args(&["--accessToken"]), &session("T")).is_err());
        assert!(
            inject_auth(
                &mut args(&["--accessToken", "", "--accessToken", ""]),
                &session("T")
            )
            .is_err()
        );
    }

    #[test]
    fn empty_token_is_never_launched() {
        let mut list = args(&["--accessToken", ""]);
        assert!(matches!(
            inject_auth(&mut list, &session("")),
            Err(Error::LoginRequired)
        ));
        assert_eq!(list[1], "");
    }

    #[test]
    fn parses_addresses() {
        assert_eq!(
            parse_address("play.example.com"),
            Some(("play.example.com".into(), 25565))
        );
        assert_eq!(
            parse_address("127.0.0.1:25611"),
            Some(("127.0.0.1".into(), 25611))
        );
        assert_eq!(parse_address(""), None);
        assert_eq!(parse_address("host:abc"), None);
        assert_eq!(parse_address(":25565"), None);
    }
}
