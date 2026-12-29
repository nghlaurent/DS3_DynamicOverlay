//! Conservative current-cycle key status. No local cache or additional memory reads.
//! See README.md for tracking behavior.
#[cfg(test)]
use crate::bosses::{KEY_EVENTS, KEY_EVENT_COUNT};

/// Eleven mappings validated by the user in beta.3.4.
pub const CONFIRMED_KEYS: [(u32, u32); 11] = [
    (0x40000859, 14000101), // Coiled Sword (validated beta.3)
    (0x400007DD, 64000250), // Tower Key / Firelink Tower #1
    (0x400007DE, 63410400), // Grand Archives Key / main door
    (0x400007D9, 63100450), // Grave Key (revised)
    (0x400007D7, 63900450), // Jailbreaker's Key
    (0x400007DC, 63900425), // Old Cell Key
    (0x400007D8, 63900550), // Jailer's Key Ring
    (0x400007D1, 63000155), // Lift Chamber Key
    (0x400007DA, 63000156), // Cell Key
    (0x4000086B, 14500610), // Contraption Key
    (0x40000845, 13000885), // Basin of Vows
];

pub fn mappings() -> impl Iterator<Item=(u32,u32)> {
    CONFIRMED_KEYS.iter().copied()
}

#[cfg(test)]
pub fn used(id: u32, events: &[Option<bool>; KEY_EVENT_COUNT]) -> Option<bool> {
    let flag = mappings().find(|&(key, _)| key == id)?.1;
    let index = KEY_EVENTS.iter().position(|&(_, event)| event == flag)?;
    events.get(index).copied().flatten()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyState {
    Held,
    Used,
    HeldAndUsed,
    Missing,
    Unknown,
}

impl KeyState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Held => "Held",
            Self::Used => "Used",
            Self::HeldAndUsed => "Held + Used",
            Self::Missing => "Missing",
            Self::Unknown => "---",
        }
    }

    /// Union of known possession and known use, not the sum of those observations.
    pub fn is_confirmed(self) -> bool {
        matches!(self, Self::Held | Self::Used | Self::HeldAndUsed)
    }
}

pub fn state(held: Option<u32>, used: Option<bool>) -> KeyState {
    match (held, used) {
        (Some(n), Some(true)) if n > 0 => KeyState::HeldAndUsed,
        (_, Some(true)) => KeyState::Used,
        (Some(n), _) if n > 0 => KeyState::Held,
        (Some(0), Some(false)) => KeyState::Missing,
        _ => KeyState::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_state_combinations() {
        use KeyState::*;
        for (held, used, expected) in [
            (Some(0), Some(false), Missing),
            (Some(0), Some(true), Used),
            (Some(0), None, Unknown),
            (Some(1), Some(false), Held),
            (Some(1), Some(true), HeldAndUsed),
            (Some(1), None, Held),
            (None, Some(false), Unknown),
            (None, Some(true), Used),
            (None, None, Unknown),
            (Some(5), Some(true), HeldAndUsed),
        ] {
            assert_eq!(state(held, used), expected);
        }
    }

    #[test]
    fn held_and_used_counts_once() {
        let states = [
            state(Some(1), Some(true)),
            state(Some(1), Some(false)),
            state(Some(0), Some(true)),
        ];
        assert_eq!(states.iter().filter(|s| s.is_confirmed()).count(), 3);
        assert!(!state(Some(0), Some(false)).is_confirmed());
        assert!(!state(None, None).is_confirmed());
    }

    #[test]
    fn eleven_unique_mappings_and_three_unmapped_rows() {
        use std::collections::BTreeSet;
        let ids:BTreeSet<_>=mappings().map(|(id,_)|id).collect();
        let flags:BTreeSet<_>=mappings().map(|(_,flag)|flag).collect();
        assert_eq!(mappings().count(),11);
        assert_eq!(ids.len(),11);
        assert_eq!(flags.len(),11);
        let (_,rows)=crate::items::GROUPS.iter().find(|&&(g,_)|g=="Keys and access").unwrap();
        let row_ids:BTreeSet<_>=rows.iter().map(|&(id,_)|id).collect();
        assert_eq!(rows.len(),14);
        assert_eq!(row_ids.len(),14);
        assert!(ids.is_subset(&row_ids));
        assert!(!row_ids.contains(&0x400007DB));
        assert!(!row_ids.contains(&0x400007DF));
        let all_true=[Some(true);KEY_EVENT_COUNT];
        assert_eq!(mappings().filter(|(id,_)|state(Some(1),used(*id,&all_true)).is_confirmed()).count(),11);
        assert_eq!(mappings().filter(|(id,_)|state(Some(0),used(*id,&all_true)).is_confirmed()).count(),11);
    }

    #[test]
    fn grave_and_basin_ignore_diagnostic_only_flags() {
        let mut events=[Some(false);KEY_EVENT_COUNT];
        for id in [63100451,13100440,13005880] {
            let i=KEY_EVENTS.iter().position(|&(_,f)|f==id).unwrap();
            events[i]=Some(true);
        }
        assert_eq!(state(Some(1),used(0x400007D9,&events)),KeyState::Held);
        assert_eq!(state(Some(1),used(0x40000845,&events)),KeyState::Held);
        for id in [63100450,13000885] {
            let i=KEY_EVENTS.iter().position(|&(_,f)|f==id).unwrap();
            events[i]=Some(true);
        }
        assert_eq!(state(Some(1),used(0x400007D9,&events)),KeyState::HeldAndUsed);
        assert_eq!(state(Some(0),used(0x40000845,&events)),KeyState::Used);
    }

    #[test]
    fn only_mapped_flags_affect_key_state() {
        let mut events = [Some(false); KEY_EVENT_COUNT];
        for (key, flag) in mappings() {
            let index = KEY_EVENTS.iter().position(|&(_, e)| e == flag).unwrap();
            events[index] = Some(true);
            assert_eq!(used(key, &events), Some(true));
            events[index] = Some(false);
            assert_eq!(used(key, &events), Some(false));
        }
        let all_true = [Some(true); KEY_EVENT_COUNT];
        for &(group, items) in crate::items::GROUPS {
            if group != "Keys and access" { continue; }
            for &(id, _) in items {
                if !mappings().any(|(key, _)| key == id) {
                    assert_eq!(used(id, &all_true), None);
                    assert_eq!(state(Some(0), used(id, &all_true)), KeyState::Unknown);
                }
            }
        }
        assert_eq!(used(0x400007DF, &all_true), None);
        assert_eq!(used(0x400007DB, &all_true), None);
        assert_eq!(used(0x40000859, &[None; KEY_EVENT_COUNT]), None);
    }
}
