//! Staged rollouts. Every installation gets a random ID on first start; a
//! feature in rollout is on for a stable share of installations, decided on
//! this computer from that ID.
//!
//! Privacy (GDPR): the ID is random (UUID v4), linked to nothing about the
//! user or the machine, stored only in the local settings file and never
//! sent anywhere. No personal data is processed, so there is nothing to
//! consent to. Deleting the settings file makes a new ID.

use crate::settings::AppSettings;

/// The installation's rollout ID, created (and saved) on first use.
pub fn id(settings: &mut AppSettings) -> uuid::Uuid {
    if let Some(id) = settings.rollout_id {
        return id;
    }
    let id = uuid::Uuid::new_v4();
    settings.rollout_id = Some(id);
    settings.save();
    id
}

#[allow(dead_code)] // used by features while they are in rollout
/// This installation's bucket for `feature`, 0..100. Stable across starts
/// and versions; independent between features.
pub fn bucket(id: uuid::Uuid, feature: &str) -> u8 {
    // FNV-1a: fixed algorithm, so buckets don't change with the Rust version.
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in id.as_bytes().iter().chain(feature.as_bytes()) {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    (h % 100) as u8
}

#[allow(dead_code)] // used by features while they are in rollout
/// Whether `feature`, rolled out to `percent` % of installations, is on here.
pub fn enabled(id: uuid::Uuid, feature: &str, percent: u8) -> bool {
    bucket(id, feature) < percent.min(100)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buckets_are_stable_and_spread() {
        let id = uuid::Uuid::from_u128(0x1234_5678_9abc_def0_1234_5678_9abc_def0);
        assert_eq!(bucket(id, "x"), bucket(id, "x"));
        assert!(enabled(id, "x", 100));
        assert!(!enabled(id, "x", 0));
        let on = (0..2000u128).filter(|i| enabled(uuid::Uuid::from_u128(i * 7919 + 1), "feature", 25)).count();
        assert!((400..600).contains(&on), "about a quarter on, got {on}");
    }
}
