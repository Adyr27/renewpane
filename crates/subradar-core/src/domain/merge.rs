use std::collections::{BTreeMap, BTreeSet};

use super::ids::SubscriptionId;
use super::settings::SyncedUserSettings;
use super::subscription::Subscription;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeSubscriptionsResult {
    pub merged: Vec<Subscription>,
    pub to_push_ids: Vec<SubscriptionId>,
}

/// LWW merge matching Web v1 `src/shared/domain/merge.ts` 1:1.
pub fn merge_subscriptions(
    local_items: &[Subscription],
    cloud_items: &[Subscription],
) -> MergeSubscriptionsResult {
    let mut local_by_id: BTreeMap<SubscriptionId, &Subscription> = BTreeMap::new();
    for item in local_items {
        local_by_id.insert(item.id, item);
    }

    let mut cloud_by_id: BTreeMap<SubscriptionId, &Subscription> = BTreeMap::new();
    for item in cloud_items {
        cloud_by_id.insert(item.id, item);
    }

    let mut all_ids: BTreeSet<SubscriptionId> = BTreeSet::new();
    all_ids.extend(local_by_id.keys().copied());
    all_ids.extend(cloud_by_id.keys().copied());

    let mut merged = Vec::new();
    let mut to_push_ids = Vec::new();

    for id in all_ids {
        match (local_by_id.get(&id), cloud_by_id.get(&id)) {
            (Some(local), None) => {
                if local.deleted_at.is_none() {
                    merged.push((*local).clone());
                    to_push_ids.push(id);
                }
            }
            (None, Some(cloud)) => {
                if cloud.deleted_at.is_none() {
                    merged.push((*cloud).clone());
                }
            }
            (Some(local), Some(cloud)) => {
                if local.updated_at > cloud.updated_at {
                    if local.deleted_at.is_none() {
                        merged.push((*local).clone());
                    }
                    to_push_ids.push(id);
                } else if cloud.deleted_at.is_none() {
                    merged.push((*cloud).clone());
                }
            }
            (None, None) => {}
        }
    }

    merged.sort_by_key(|a| a.created_at);
    MergeSubscriptionsResult {
        merged,
        to_push_ids,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeSettingsResult {
    pub settings: SyncedUserSettings,
    pub should_push: bool,
}

pub fn merge_user_settings(
    local_settings: &SyncedUserSettings,
    cloud_settings: Option<&SyncedUserSettings>,
) -> MergeSettingsResult {
    let Some(cloud) = cloud_settings else {
        return MergeSettingsResult {
            settings: local_settings.clone(),
            should_push: true,
        };
    };
    if local_settings.updated_at > cloud.updated_at {
        MergeSettingsResult {
            settings: local_settings.clone(),
            should_push: true,
        }
    } else {
        MergeSettingsResult {
            settings: cloud.clone(),
            should_push: false,
        }
    }
}
