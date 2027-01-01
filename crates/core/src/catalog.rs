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
        let accounts = Accounts::new(self.layout, DEFAULT_APP_ID);
        let pending = uuid
            .filter(|uuid| self.members.needs_challenge(uuid))
            .filter(|uuid| {
                accounts
                    .member_token(uuid, &self.settings.api_base)
                    .is_none()
            })
            .map(|_| {
                let base = self.settings.api_base.clone();
                std::thread::spawn(move || members::fetch_challenge(&base))
            });
        let challenge = pending
            .and_then(|handle| handle.join().ok())
            .and_then(Result::ok);
        let (session, first) = match uuid {
            Some(uuid) => self.resolve_member(uuid, challenge),
            None => (None, (None, None)),
        };
        self.with_viewer(session.as_ref(), first, |api| api.list_servers())
    }

    fn save_fresh(&self, viewer: &Viewer) {
        let _ = Accounts::new(self.layout, DEFAULT_APP_ID).save_member_token(
            &viewer.uuid,
            &self.settings.api_base,
            &viewer.token,
        );
    }

    fn resolve_member(
        &self,
        uuid: &str,
        challenge: Option<Challenge>,
    ) -> (Option<Session>, (Option<Viewer>, Option<String>)) {
        let accounts = Accounts::new(self.layout, DEFAULT_APP_ID);
        let base = &self.settings.api_base;
        if let Ok(Some(stored)) = accounts.session_stored(uuid) {
            let id = stored.info().uuid;
            if self.members.cached_viewer(&id).is_none()
                && let Some((token, age)) = accounts.member_token(&id, base)
            {
                self.members.remember(&id, token, age);
            }
            if let Ok((viewer, fresh)) = self.members.viewer_fresh(base, &stored, challenge) {
                if fresh {
                    self.save_fresh(&viewer);
                }
                return (Some(stored), (Some(viewer), None));
            }
        }
        match accounts.session(uuid) {
            Ok(full) => {
                let first = self.viewer(Some(&full), None);
                (Some(full), first)
            }
            Err(error) => (
                None,
                (
                    None,
                    Some(format!(
                        "계정을 확인하지 못해 공개 서버만 표시합니다: {error}"
                    )),
                ),
            ),
        }
    }

    pub fn manifest(&self, slug: &str, session: Option<&Session>) -> Result<Fetched<Manifest>> {
        let first = self.viewer(session, None);
        self.with_viewer(session, first, |api| api.manifest(slug))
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
            .viewer_fresh(&self.settings.api_base, session, challenge)
        {
            Ok((viewer, fresh)) => {
                if fresh {
                    self.save_fresh(&viewer);
                }
                (Some(viewer), None)
            }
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
        first: (Option<Viewer>, Option<String>),
        call: impl Fn(&Api) -> Result<Fetched<T>>,
    ) -> Result<Fetched<T>> {
        let base = Api::new(self.layout, &self.settings.api_base);
        let (viewer, mut warning) = first;
        let had_viewer = viewer.is_some();
        let mut result = call(&base.clone().with_viewer(viewer));
        if had_viewer
            && matches!(result, Err(Error::TokenRejected))
            && let Some(session) = session
        {
            self.members.invalidate(&session.info().uuid);
            Accounts::new(self.layout, DEFAULT_APP_ID).clear_member_token(&session.info().uuid);
            let (viewer, retry_warning) = self.viewer(Some(session), None);
            warning = retry_warning;
            result = call(&base.with_viewer(viewer));
        }
        let mut fetched = result?;
        fetched.warning = warning;
        Ok(fetched)
    }
}
