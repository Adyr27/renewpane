use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::guard::{NetworkError, NetworkGuard};
use crate::domain::ids::{SafeHttpUrl, UserId};
use crate::domain::merge::{merge_subscriptions, merge_user_settings};
use crate::domain::settings::SyncedUserSettings;
use crate::domain::subscription::Subscription;
use crate::ports::{CredentialStore, CredentialStoreError};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SupabaseConfig {
    pub project_url: SafeHttpUrl,
    pub anon_key: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SupabaseSession {
    pub user_id: UserId,
    pub email: String,
    pub access_token: String,
    pub refresh_token: String,
}

#[derive(Debug, Error)]
pub enum SupabaseError {
    #[error(transparent)]
    Network(#[from] NetworkError),
    #[error(transparent)]
    Credentials(#[from] CredentialStoreError),
    #[error("not signed in")]
    NotSignedIn,
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone)]
pub struct SupabaseSyncClient {
    config: SupabaseConfig,
}

impl SupabaseSyncClient {
    pub fn new(config: SupabaseConfig) -> Self {
        Self { config }
    }

    pub fn load_stored_session(
        store: &dyn CredentialStore,
    ) -> Result<Option<SupabaseSession>, SupabaseError> {
        let Some(raw) = store.load_session()? else {
            return Ok(None);
        };
        Ok(Some(serde_json::from_str(&raw)?))
    }

    pub fn save_stored_session(
        store: &dyn CredentialStore,
        session: &SupabaseSession,
    ) -> Result<(), SupabaseError> {
        let json = serde_json::to_string(session)?;
        store.save_session(&json)?;
        Ok(())
    }

    pub async fn pull_and_merge(
        &self,
        guard: &NetworkGuard,
        strict_offline: bool,
        store: &dyn CredentialStore,
        local_subs: &[Subscription],
        local_settings: &SyncedUserSettings,
    ) -> Result<(Vec<Subscription>, SyncedUserSettings), SupabaseError> {
        let client = guard.checked_client(strict_offline)?;
        let session = Self::load_stored_session(store)?.ok_or(SupabaseError::NotSignedIn)?;

        let base = self.config.project_url.as_str().trim_end_matches('/');
        let subs_url = format!("{base}/rest/v1/subscriptions?select=*");
        let cloud_subs: Vec<Subscription> = client
            .get(&subs_url)
            .bearer_auth(&session.access_token)
            .header("apikey", &self.config.anon_key)
            .send()
            .await
            .map_err(NetworkError::from)?
            .error_for_status()
            .map_err(NetworkError::from)?
            .json()
            .await
            .map_err(NetworkError::from)?;

        let settings_url = format!("{base}/rest/v1/user_settings?select=*&limit=1");
        let cloud_settings_vec: Vec<SyncedUserSettings> = client
            .get(&settings_url)
            .bearer_auth(&session.access_token)
            .header("apikey", &self.config.anon_key)
            .send()
            .await
            .map_err(NetworkError::from)?
            .error_for_status()
            .map_err(NetworkError::from)?
            .json()
            .await
            .map_err(NetworkError::from)?;

        let merged_subs = merge_subscriptions(local_subs, &cloud_subs);
        let merged_settings = merge_user_settings(local_settings, cloud_settings_vec.first());

        Ok((merged_subs.merged, merged_settings.settings))
    }
}
