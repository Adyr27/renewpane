use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

use crate::domain::ids::SubscriptionId;
use crate::domain::samples::is_sample_bill;
use crate::net::sha256::Sha256;

use super::payload::{SyncSubscription, VaultPayload, VaultSettings};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VaultMergeOutcome {
    /// Merged subscriptions INCLUDING soft-deleted tombstones (sorted by `id` for determinism).
    pub merged_subscriptions: Vec<SyncSubscription>,
    pub merged_settings: VaultSettings,
    pub added: usize,
    pub updated: usize,
    pub deleted: usize,
    pub local_changed: bool,
    pub remote_changed: bool,
}

fn canonical_record_hash(rec: &SyncSubscription) -> [u8; 32] {
    let bytes = serde_json::to_vec(rec).unwrap_or_default();
    Sha256::digest(&bytes)
}

/// Strict total ordering for LWW conflict resolution.
/// Returns `Ordering::Greater` if `a` beats `b`.
/// Tie-break order when `updated_at_ms` matches:
/// 1. Tombstone (`is_deleted()`) beats live record (prevents zombie resurrection).
/// 2. Higher `sync_device_id` lexicographically wins.
/// 3. Higher SHA-256 digest of canonical serialized record wins.
pub fn compare_sync_subscriptions(a: &SyncSubscription, b: &SyncSubscription) -> Ordering {
    match a.updated_at_ms.cmp(&b.updated_at_ms) {
        Ordering::Equal => {}
        ord => return ord,
    }
    match a.is_deleted().cmp(&b.is_deleted()) {
        Ordering::Equal => {}
        ord => return ord,
    }
    match a.sync_device_id.cmp(&b.sync_device_id) {
        Ordering::Equal => {}
        ord => return ord,
    }
    canonical_record_hash(a).cmp(&canonical_record_hash(b))
}

fn compare_vault_settings(a: &VaultSettings, b: &VaultSettings) -> Ordering {
    match a.updated_at_ms.cmp(&b.updated_at_ms) {
        Ordering::Equal => {}
        ord => return ord,
    }
    match a.sync_device_id.cmp(&b.sync_device_id) {
        Ordering::Equal => {}
        ord => return ord,
    }
    let ha = Sha256::digest(&serde_json::to_vec(a).unwrap_or_default());
    let hb = Sha256::digest(&serde_json::to_vec(b).unwrap_or_default());
    ha.cmp(&hb)
}

/// Deterministic, commutative, associative, and idempotent LWW merge preserving all tombstones.
/// Sample bills are always excluded from both sides.
pub fn merge_vault_snapshots(local: &VaultPayload, remote: &VaultPayload) -> VaultMergeOutcome {
    let mut local_by_id: BTreeMap<SubscriptionId, &SyncSubscription> = BTreeMap::new();
    for rec in &local.subscriptions {
        if !is_sample_bill(&rec.subscription.id) {
            local_by_id.insert(rec.subscription.id, rec);
        }
    }

    let mut remote_by_id: BTreeMap<SubscriptionId, &SyncSubscription> = BTreeMap::new();
    for rec in &remote.subscriptions {
        if !is_sample_bill(&rec.subscription.id) {
            remote_by_id.insert(rec.subscription.id, rec);
        }
    }

    let mut all_ids: BTreeSet<SubscriptionId> = BTreeSet::new();
    all_ids.extend(local_by_id.keys().copied());
    all_ids.extend(remote_by_id.keys().copied());

    let mut merged_subscriptions = Vec::with_capacity(all_ids.len());
    let mut added = 0usize;
    let mut updated = 0usize;
    let mut deleted = 0usize;
    let mut local_changed = false;
    let mut remote_changed = false;

    for id in all_ids {
        match (local_by_id.get(&id), remote_by_id.get(&id)) {
            (Some(l), None) => {
                merged_subscriptions.push((*l).clone());
                remote_changed = true;
            }
            (None, Some(r)) => {
                merged_subscriptions.push((*r).clone());
                local_changed = true;
                if r.is_deleted() {
                    deleted += 1;
                } else {
                    added += 1;
                }
            }
            (Some(l), Some(r)) => {
                if *l == *r {
                    merged_subscriptions.push((*l).clone());
                } else {
                    match compare_sync_subscriptions(l, r) {
                        Ordering::Greater => {
                            merged_subscriptions.push((*l).clone());
                            remote_changed = true;
                        }
                        Ordering::Less => {
                            merged_subscriptions.push((*r).clone());
                            local_changed = true;
                            if !l.is_deleted() && r.is_deleted() {
                                deleted += 1;
                            } else {
                                updated += 1;
                            }
                        }
                        Ordering::Equal => {
                            merged_subscriptions.push((*l).clone());
                        }
                    }
                }
            }
            (None, None) => {}
        }
    }

    let (merged_settings, s_local_changed, s_remote_changed) = if local.settings == remote.settings
    {
        (local.settings.clone(), false, false)
    } else {
        match compare_vault_settings(&local.settings, &remote.settings) {
            Ordering::Greater => (local.settings.clone(), false, true),
            Ordering::Less => (remote.settings.clone(), true, false),
            Ordering::Equal => (local.settings.clone(), false, false),
        }
    };

    local_changed |= s_local_changed;
    remote_changed |= s_remote_changed;

    VaultMergeOutcome {
        merged_subscriptions,
        merged_settings,
        added,
        updated,
        deleted,
        local_changed,
        remote_changed,
    }
}
