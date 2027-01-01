use crate::api::{Api, Fetched, ServerListItem};
use crate::auth::{Accounts, DEFAULT_APP_ID, Session};
use crate::error::{Error, Result};
use crate::layout::Layout;
use crate::manifest::Manifest;
use crate::members::{self, Challenge, MembersAuth, Viewer};
use crate::settings::Settings;

pub struct Catalog<'a> {
    layout: &'a Layout,
    settings: &'a Settings,
    members: &'a MembersAuth,
}

impl<'a> Catalog<'a> {
    pub fn new(layout: &'a Layout, settings: &'a Settings, members: &'a MembersAuth) -> Self {
        Catalog {
            layout,
            settings,
            members,
        }
    }

    pub fn servers(&self, uuid: Option<&str>) -> Result<Fetched<Vec<ServerListItem>>> {
        let mut warning = None;
        let pending = uuid
            .filter(|uuid| self.members.needs_challenge(uuid))
            .map(|_| {
                let base = self.settings.api_base.clone();
                std::thread::spawn(move || members::fetch_challenge(&base))
            });
        let session = match uuid {
            Some(uuid) => match Accounts::new(self.layout, DEFAULT_APP_ID).session(uuid) {
                Ok(session) => Some(session),
                Err(error) => {
                    warning = Some(format!(
                        "계정을 확인하지 못해 공개 서버만 표시합니다: {error}"
                    ));
                    None
                }
            },
            None => None,
        };
        let challenge = pending.and_then(|handle| handle.join().ok()).and_then(Result::ok);
        let mut fetched =
            self.with_viewer(session.as_ref(), challenge, |api| api.list_servers())?;
        fetched.warning = fetched.warning.or(warning);
        Ok(fetched)
    }

    pub fn manifest(&self, slug: &str, session: Option<&Session>) -> Result<Fetched<Manifest>> {
        self.with_viewer(session, None, |api| api.manifest(slug))
    }

    pub fn manifest_for(&self, slug: &str, uuid: Option<&str>) -> Result<Fetched<Manifest>> {
        let session = match uuid {
            Some(uuid) => Accounts::new(self.layout, DEFAULT_APP_ID)
                .session(uuid)
                .ok(),
            None => None,
        };
        self.manifest(slug, session.as_ref())
    }

    fn viewer(
        &self,
        session: Option<&Session>,
        challenge: Option<Challenge>,
    ) -> (Option<Viewer>, Option<String>) {
        let Some(session) = session else {
            return (None, None);
        };
        match self
            .members
            .viewer_with(&self.settings.api_base, session, challenge)
        {
            Ok(viewer) => (Some(viewer), None),
            Err(error) => (
                None,
                Some(format!(
                    "멤버 확인에 실패해 공개 서버만 사용합니다: {error}"
                )),
            ),
        }
    }

    fn with_viewer<T>(
        &self,
        session: Option<&Session>,
        challenge: Option<Challenge>,
        call: impl Fn(&Api) -> Result<Fetched<T>>,
    ) -> Result<Fetched<T>> {
        let base = Api::new(self.layout, &self.settings.api_base);
        let (viewer, mut warning) = self.viewer(session, challenge);
        let had_viewer = viewer.is_some();
        let mut result = call(&base.clone().with_viewer(viewer));
        if had_viewer
            && matches!(result, Err(Error::TokenRejected))
            && let Some(session) = session
        {
            self.members.invalidate(&session.info().uuid);
            let (viewer, retry_warning) = self.viewer(Some(session), None);
            warning = retry_warning;
            result = call(&base.with_viewer(viewer));
        }
        let mut fetched = result?;
        fetched.warning = warning;
        Ok(fetched)
    }
}
