//! What an aircraft is and which weapons it may carry: the section `profiles` of `tuning.ron`. All weapon
//! values are fictional game values. Names of real weapon families only give an aircraft its identity.
//!
//! In the file weapons are named by their `id`. `Profiles::read` checks all of it and turns the names into
//! `GunId` and `MissileId`, so whoever holds one of those can rely on it. Everything that is fired knows its
//! weapon by such an id, and no code of the fight asks which aircraft it came from: another aircraft is
//! another profile.
//!
//! Missiles hang in slots. A slot is a place on the model and the classes it takes. The loadout says what hangs
//! where at the start, in the order in which it leaves. `missile::Rack` is what is left of it during a flight.

use bevy::prelude::*;
use serde::Deserialize;

use crate::config::{Limits, check};

/// A gun in `Profiles`. Good until the file is read again, and a restart equips everybody anew.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct GunId(usize);

/// A missile in `Profiles`, see `GunId`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct MissileId(usize);

/// For things that a test puts into the air without an aircraft.
#[cfg(test)]
impl GunId {
    pub const FIRST: Self = Self(0);
}

#[cfg(test)]
impl MissileId {
    pub const FIRST: Self = Self(0);
}

/// The shapes that can be drawn for a weapon, see `stores::look` for the missiles.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Visual {
    Tracer,
    Sidewinder,
    Sparrow,
    Amraam,
    Phoenix,
}

impl Visual {
    pub const MISSILES: [Self; 4] = [Self::Sidewinder, Self::Sparrow, Self::Amraam, Self::Phoenix];
}

/// What a missile is for, a class of this game. Guns are a class of their own.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Short,
    Medium,
    Long,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct GunProfile {
    pub id: String,
    pub name: String,
    visual: Visual,
    pub fire_rate: f32,
    pub damage: f32,
    pub speed: f32,
    pub lifetime: f32,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct MissileProfile {
    pub id: String,
    pub name: String,
    pub role: Role,
    pub visual: Visual,
    pub lock_range: f32,
    pub lock_angle: f32,
    pub lock_time: f32,
    pub damage: f32,
    pub cooldown: f32,
    pub speed: f32,
    pub acceleration: f32,
    pub turn_rate: f32,
    pub reach: f32,
    pub lifetime: f32,
    /// Only for the eye: the size of its flame and trail.
    pub smoke: f32,
}

#[derive(Clone, Debug)]
pub struct AircraftProfile {
    pub id: String,
    pub name: String,
    pub variant: String,
    pub engine_count: u32,
    /// May start from a carrier. Nothing in the game does that yet.
    pub carrier_capable: bool,
    /// Bursts of flares and chaff it starts with.
    pub decoys: u32,
    pub gun: GunId,
    /// All places for missiles with what hangs there at the start of a flight. The first one leaves first.
    pub slots: Vec<Slot>,
}

impl AircraftProfile {
    /// How many missiles it starts with, of all kinds together.
    pub fn missiles(&self) -> u32 {
        self.slots.iter().flat_map(|slot| slot.missile).count() as u32
    }
}

/// A place for one missile on the model of an aircraft.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Slot {
    /// Centre of the missile: metres to the right, up and back from the origin of the model.
    pub at: Vec3,
    /// From there to the aircraft, right and up: the pylon or the rail.
    pub mount: Vec2,
    pub missile: Option<MissileId>,
}

/// Every kind that hangs in these slots, in their order, and how many of it.
pub fn count(slots: &[Slot]) -> Vec<(MissileId, u32)> {
    let mut kinds: Vec<(MissileId, u32)> = Vec::new();
    for missile in slots.iter().filter_map(|slot| slot.missile) {
        match kinds.iter_mut().find(|(kind, _)| *kind == missile) {
            Some((_, count)) => *count += 1,
            None => kinds.push((missile, 1)),
        }
    }
    kinds
}

#[derive(Clone, Debug)]
pub struct Profiles {
    guns: Vec<GunProfile>,
    missiles: Vec<MissileProfile>,
    aircraft: Vec<AircraftProfile>,
}

/// The section as it is written.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProfilesFile {
    guns: Vec<GunProfile>,
    missiles: Vec<MissileProfile>,
    aircraft: Vec<AircraftFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AircraftFile {
    id: String,
    name: String,
    variant: String,
    engine_count: u32,
    carrier_capable: bool,
    decoys: u32,
    /// Everything it may carry.
    weapons: Vec<String>,
    slots: Vec<SlotFile>,
    loadout: LoadoutFile,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SlotFile {
    id: String,
    takes: Vec<Role>,
    at: (f32, f32, f32),
    mount: (f32, f32),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LoadoutFile {
    gun: String,
    /// Slot and missile.
    missiles: Vec<(String, String)>,
}

impl Profiles {
    /// Refuses the section as a whole if anything in it does not fit, and says what. No missile may lock on
    /// further away than a target can be chosen.
    pub fn read(file: ProfilesFile, target_range: f32) -> Result<Self, String> {
        let ProfilesFile {
            guns,
            missiles,
            aircraft,
        } = file;
        let weapons = guns.iter().map(|gun| (&gun.id, &gun.name));
        let weapons = weapons.chain(missiles.iter().map(|missile| (&missile.id, &missile.name)));
        unique(weapons)?;
        unique(
            aircraft
                .iter()
                .map(|aircraft| (&aircraft.id, &aircraft.name)),
        )?;
        for gun in &guns {
            fits(&gun.id, gun.visual, &[Visual::Tracer])?;
            check(&format!("{}: ", gun.id), gun.limits())?;
        }
        for missile in &missiles {
            fits(&missile.id, missile.visual, &Visual::MISSILES)?;
            check(&format!("{}: ", missile.id), missile.limits(target_range))?;
        }
        let aircraft = aircraft
            .into_iter()
            .map(|aircraft| aircraft.resolve(&guns, &missiles))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            guns,
            missiles,
            aircraft,
        })
    }

    pub fn gun(&self, id: GunId) -> &GunProfile {
        &self.guns[id.0]
    }

    pub fn missile(&self, id: MissileId) -> &MissileProfile {
        &self.missiles[id.0]
    }

    /// The one way to a profile, for the player and for enemies.
    pub fn aircraft(&self, id: &str) -> Option<&AircraftProfile> {
        self.aircraft.iter().find(|aircraft| aircraft.id == id)
    }

    pub fn all(&self) -> &[AircraftProfile] {
        &self.aircraft
    }

    /// One line for the log.
    pub fn describe(&self, aircraft: &AircraftProfile) -> String {
        let missiles = count(&aircraft.slots).into_iter().map(|(id, count)| {
            let missile = self.missile(id);
            format!(", {count} x {} ({:?})", missile.name, missile.role)
        });
        format!(
            "{} ({}): engines {}, carrier {}, {}{}, {} x flares",
            aircraft.name,
            aircraft.variant,
            aircraft.engine_count,
            if aircraft.carrier_capable {
                "yes"
            } else {
                "no"
            },
            self.gun(aircraft.gun).name,
            missiles.collect::<String>(),
            aircraft.decoys
        )
    }
}

impl AircraftFile {
    fn resolve(
        self,
        guns: &[GunProfile],
        all: &[MissileProfile],
    ) -> Result<AircraftProfile, String> {
        let id = &self.id;
        if self.variant.trim().is_empty() {
            return Err(format!("{id}: variant is empty"));
        }
        let gun = |name: &str| guns.iter().position(|gun| gun.id == name);
        let missile = |name: &str| all.iter().position(|missile| missile.id == name);
        let known = |name: &str| gun(name).is_some() || missile(name).is_some();
        let LoadoutFile {
            gun: own_gun,
            missiles,
        } = &self.loadout;
        let carried = missiles.iter().map(|(_, missile)| missile);
        for weapon in self.weapons.iter().chain([own_gun]).chain(carried) {
            if !known(weapon) {
                return Err(format!("{id}: there is no weapon \"{weapon}\""));
            }
            if !self.weapons.contains(weapon) {
                return Err(format!(
                    "{id}: loadout has {weapon}, which is not in its weapons"
                ));
            }
        }
        let limits = vec![
            ("engine_count", self.engine_count as f32, 1.0..=2.0),
            ("decoys", self.decoys as f32, 0.0..=99.0),
            ("number of slots", self.slots.len() as f32, 0.0..=16.0),
        ];
        check(&format!("{id}: "), limits)?;
        let gun = GunId(gun(own_gun).ok_or(format!("{id}: {own_gun} is not a gun"))?);

        unique(self.slots.iter().map(|slot| (&slot.id, &slot.id)))
            .map_err(|error| format!("{id}: slots: {error}"))?;
        for slot in &self.slots {
            check(&format!("{id}: slot {}: ", slot.id), slot.limits())?;
        }
        for weapon in &self.weapons {
            let role = missile(weapon).map(|missile| all[missile].role);
            if role.is_some_and(|role| !self.slots.iter().any(|slot| slot.takes.contains(&role))) {
                return Err(format!("{id}: no slot takes {weapon}"));
            }
        }
        // Those with a missile first, in the order of the loadout.
        let mut empty: Vec<_> = self.slots.iter().collect();
        let mut slots = Vec::new();
        for (name, weapon) in missiles {
            let missile = missile(weapon).ok_or(format!("{id}: {weapon} is not a missile"))?;
            let Some(place) = empty.iter().position(|slot| slot.id == *name) else {
                let known = self.slots.iter().any(|slot| slot.id == *name);
                return Err(if known {
                    format!("{id}: slot {name} is used twice")
                } else {
                    format!("{id}: there is no slot \"{name}\"")
                });
            };
            let slot = empty.remove(place);
            let role = all[missile].role;
            if !slot.takes.contains(&role) {
                return Err(format!(
                    "{id}: slot {name} does not take {weapon}, it is {role:?}"
                ));
            }
            slots.push(slot.with(Some(MissileId(missile))));
        }
        slots.extend(empty.into_iter().map(|slot| slot.with(None)));
        Ok(AircraftProfile {
            id: self.id,
            name: self.name,
            variant: self.variant,
            engine_count: self.engine_count,
            carrier_capable: self.carrier_capable,
            decoys: self.decoys,
            gun,
            slots,
        })
    }
}

impl SlotFile {
    fn with(&self, missile: Option<MissileId>) -> Slot {
        Slot {
            at: self.at.into(),
            mount: self.mount.into(),
            missile,
        }
    }

    /// Somewhere on the aircraft.
    fn limits(&self) -> Limits {
        let ((right, up, back), (across, above)) = (self.at, self.mount);
        vec![
            ("at, right", right, -12.0..=12.0),
            ("at, up", up, -3.0..=3.0),
            ("at, back", back, -12.0..=12.0),
            ("mount, right", across, -2.0..=2.0),
            ("mount, up", above, -2.0..=2.0),
            ("number of classes", self.takes.len() as f32, 1.0..=3.0),
        ]
    }
}

/// Every id once and usable as a name, and something to show for each.
fn unique<'a>(all: impl Iterator<Item = (&'a String, &'a String)>) -> Result<(), String> {
    let mut seen = Vec::new();
    for (id, name) in all {
        let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
        if id.is_empty() || !id.chars().all(plain) {
            return Err(format!("\"{id}\" is no id, use a to z, 0 to 9 and _"));
        }
        if name.trim().is_empty() {
            return Err(format!("{id}: name is empty"));
        }
        if seen.contains(&id) {
            return Err(format!("the id {id} is used twice"));
        }
        seen.push(id);
    }
    Ok(())
}

fn fits(id: &str, visual: Visual, wanted: &[Visual]) -> Result<(), String> {
    if wanted.contains(&visual) {
        return Ok(());
    }
    Err(format!("{id}: visual is {visual:?}, allowed is {wanted:?}"))
}

impl GunProfile {
    pub fn limits(&self) -> Limits {
        vec![
            // At most one shot per tick. Together with the lifetime this also limits their number.
            ("fire_rate", self.fire_rate, 0.1..=60.0),
            ("damage", self.damage, 0.1..=100_000.0),
            ("speed", self.speed, 100.0..=5000.0),
            ("lifetime", self.lifetime, 0.1..=5.0),
        ]
    }
}

impl MissileProfile {
    /// Short name for the instruments, the last word: `SIDEWINDER`.
    pub fn label(&self) -> String {
        let word = self.name.split_whitespace().last();
        word.unwrap_or_default().to_uppercase()
    }

    pub fn limits(&self, target_range: f32) -> Limits {
        vec![
            ("lock_range", self.lock_range, 100.0..=target_range),
            ("lock_angle", self.lock_angle, 1.0..=90.0),
            ("lock_time", self.lock_time, 0.01..=10.0),
            ("damage", self.damage, 0.1..=100_000.0),
            ("cooldown", self.cooldown, 0.0..=60.0),
            ("speed", self.speed, 100.0..=5000.0),
            ("acceleration", self.acceleration, 1.0..=100_000.0),
            ("turn_rate", self.turn_rate, 1.0..=720.0),
            ("reach", self.reach, 0.0..=500.0),
            ("lifetime", self.lifetime, 0.1..=30.0),
            ("smoke", self.smoke, 0.1..=5.0),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        aircraft::Aircraft,
        cannon::Shot,
        combat::{Team, combatant, tests::Fight},
        config::{
            Tuning,
            tests::{parse, replaced},
        },
        enemy,
        missile::{Missile, Rack},
        target::tests::range,
    };

    impl Profiles {
        pub fn gun_mut(&mut self, id: GunId) -> &mut GunProfile {
            &mut self.guns[id.0]
        }

        pub fn missile_mut(&mut self, id: MissileId) -> &mut MissileProfile {
            &mut self.missiles[id.0]
        }
    }

    #[test]
    fn both_aircraft_have_a_profile_of_their_own() {
        let tuning = Tuning::default();
        let [f14, f16] = [Aircraft::F14, Aircraft::F16].map(|kind| tuning.profile(kind));
        assert_eq!((f14.id.as_str(), f16.id.as_str()), ("f14", "f16"));
        assert_ne!(f14.variant, f16.variant);
        assert_eq!((f14.engine_count, f16.engine_count), (2, 1));
        assert!(f14.carrier_capable && !f16.carrier_capable);
        assert_eq!((f14.decoys, f16.decoys), (8, 6));
        assert_eq!(tuning.profiles.all().len(), Aircraft::ALL.len());
        for profile in [f14, f16] {
            let line = tuning.profiles.describe(profile);
            let flares = format!("{} x flares", profile.decoys);
            for part in [
                &profile.name,
                &profile.variant,
                "M61A1 Vulcan",
                "AIM-9",
                &flares,
            ] {
                assert!(line.contains(part), "{line}");
            }
        }
    }

    #[test]
    fn both_aircraft_start_with_missiles_of_their_own_families() {
        let tuning = Tuning::default();
        for (aircraft, wanted) in [
            (
                Aircraft::F14,
                [("aim9", 2), ("aim7", 3), ("aim54", 2)].as_slice(),
            ),
            (Aircraft::F16, &[("aim9", 2), ("aim120", 4)]),
        ] {
            let profile = tuning.profile(aircraft);
            let kinds = count(&profile.slots);
            let kinds = kinds
                .iter()
                .map(|&(id, count)| (&*tuning.profiles.missile(id).id, count));
            assert_eq!(kinds.collect::<Vec<_>>(), wanted);
            // The same on both sides.
            for slot in &profile.slots {
                let mirrored = Slot {
                    at: slot.at * Vec3::new(-1.0, 1.0, 1.0),
                    mount: slot.mount * Vec2::new(-1.0, 1.0),
                    ..*slot
                };
                assert!(profile.slots.contains(&mirrored), "{slot:?}");
            }
        }
        let labels = ["aim9", "aim7", "aim120", "aim54"].map(|id| {
            let all = &tuning.profiles.missiles;
            all.iter().find(|missile| missile.id == id).unwrap().label()
        });
        assert_eq!(labels, ["SIDEWINDER", "SPARROW", "AMRAAM", "PHOENIX"]);
    }

    /// What a class is good for, and what it costs. No kind is the best at everything.
    #[test]
    fn each_class_of_missiles_has_a_role_of_its_own() {
        let tuning = Tuning::default();
        let all = &tuning.profiles.missiles;
        for (lower, higher) in [(Role::Short, Role::Medium), (Role::Medium, Role::Long)] {
            for a in all.iter().filter(|missile| missile.role == lower) {
                for b in all.iter().filter(|missile| missile.role == higher) {
                    let gains = a.lock_range < b.lock_range && a.damage < b.damage;
                    assert!(gains && a.speed < b.speed, "{} and {}", a.id, b.id);
                    let quick = a.lock_time < b.lock_time && a.cooldown < b.cooldown;
                    let agile = a.lock_angle > b.lock_angle && a.turn_rate > b.turn_rate;
                    assert!(quick && agile, "{} and {}", a.id, b.id);
                }
            }
        }
        for missile in all {
            // One hit is never enough, and whatever can be locked can be reached.
            assert!(
                missile.damage < tuning.combat.enemy_health,
                "{}",
                missile.id
            );
            let reach = missile.speed * missile.lifetime;
            assert!(reach > 1.3 * missile.lock_range, "{}", missile.id);
        }
    }

    /// Which families an aircraft may carry decides the file, so it is asked by trying each of them.
    #[test]
    fn each_aircraft_takes_only_its_own_weapons() {
        for (aircraft, own) in [
            ("f14", ["aim9", "aim7", "aim54"].as_slice()),
            ("f16", &["aim9", "aim120"]),
        ] {
            for missile in ["aim9", "aim7", "aim54", "aim120"] {
                // In a slot for all classes, so that only the family counts.
                let whole = include_str!("../assets/config/tuning.ron");
                let whole = whole.replace("takes: [Short]", "takes: [Short, Medium]");
                let whole = whole.replace("takes: [Short, Medium]", "takes: [Short, Medium, Long]");
                let first = whole.find(&format!("id: \"{aircraft}\"")).unwrap();
                let start = first + whole[first..].find("_l\", \"aim9\"").unwrap();
                let text = format!(
                    "{}_l\", \"{missile}\"{}",
                    &whole[..start],
                    &whole[start + 11..]
                );
                let read = parse(&text);
                if own.contains(&missile) {
                    let tuning = read.unwrap();
                    let first = tuning.profiles.aircraft(aircraft).unwrap().slots[0].missile;
                    assert_eq!(tuning.profiles.missile(first.unwrap()).id, missile);
                } else {
                    let error = read.unwrap_err();
                    let what = format!("{aircraft}: loadout has {missile}");
                    assert!(error.starts_with(&what), "{error}");
                }
            }
        }
    }

    /// The built-in file with this text replaced by that, once, in the profile of this aircraft.
    fn rewritten(aircraft: &str, this: &str, that: &str) -> String {
        let whole = include_str!("../assets/config/tuning.ron");
        let place = whole.find(&format!("id: \"{aircraft}\"")).unwrap();
        assert!(whole[place..].contains(this), "{aircraft} has no {this}");
        let rest = whole[place..].replacen(this, that, 1);
        format!("{}{rest}", &whole[..place])
    }

    #[test]
    fn unusable_slots_are_refused_by_name() {
        for (aircraft, this, that, wanted) in [
            // A missile that does not fit.
            (
                "f14",
                "(\"shoulder_l\", \"aim9\")",
                "(\"shoulder_l\", \"aim54\")",
                "f14: slot shoulder_l does not take aim54, it is Long",
            ),
            (
                "f14",
                "(\"rear\", \"aim7\")",
                "(\"rear\", \"aim9\")",
                "f14: slot rear does not take aim9, it is Short",
            ),
            (
                "f16",
                "(\"tip_l\", \"aim9\")",
                "(\"tip_l\", \"m61a1\")",
                "f16: m61a1 is not a missile",
            ),
            (
                "f16",
                "(\"tip_l\", \"aim9\")",
                "(\"tip_l\", \"\")",
                "f16: there is no weapon \"\"",
            ),
            // A slot that means nothing or two things.
            (
                "f14",
                "(\"shoulder_l\", \"aim9\")",
                "(\"nose\", \"aim9\")",
                "f14: there is no slot \"nose\"",
            ),
            (
                "f14",
                "(\"shoulder_r\", \"aim9\")",
                "(\"shoulder_l\", \"aim9\")",
                "f14: slot shoulder_l is used twice",
            ),
            (
                "f14",
                "id: \"shoulder_r\"",
                "id: \"shoulder_l\"",
                "f14: slots: the id shoulder_l is used twice",
            ),
            (
                "f14",
                "id: \"shoulder_l\"",
                "id: \"left wing\"",
                "f14: slots: \"left wing\" is no id",
            ),
            // A weapon without any place for it.
            (
                "f14",
                "takes: [Short]",
                "takes: []",
                "f14: slot shoulder_l: number of classes is 0",
            ),
            ("f14", "takes: [Short]", "takes: [Gun]", "Gun"),
            // Somewhere else, or nowhere.
            (
                "f14",
                "at: (-3.01,",
                "at: (-30.1,",
                "slot shoulder_l: at, right is -30.1",
            ),
            (
                "f14",
                "at: (-3.01,",
                "at: (NaN,",
                "slot shoulder_l: at, right is NaN",
            ),
            (
                "f16",
                "mount: (0.2,",
                "mount: (inf,",
                "slot tip_l: mount, right is inf",
            ),
        ] {
            let error = parse(&rewritten(aircraft, this, that)).expect_err(wanted);
            assert!(error.contains(wanted), "{error}, expected {wanted}");
        }
        let whole = include_str!("../assets/config/tuning.ron");
        let no_long = whole.replace(", Long]", "]");
        assert_eq!(parse(&no_long).unwrap_err(), "f14: no slot takes aim54");
        // Enemies cannot get more than hangs on their aircraft.
        let error = parse(&replaced("combat: (", "enemy_missiles", "7")).unwrap_err();
        assert_eq!(error, "enemy_missiles is 7, their aircraft starts with 6");
        let error = parse(&replaced("combat: (", "enemy_decoys", "7")).unwrap_err();
        assert_eq!(error, "enemy_decoys is 7, their aircraft starts with 6");
    }

    #[test]
    fn a_slot_may_be_empty() {
        let text = rewritten("f16", "(\"tip_l\", \"aim9\"),", "");
        let tuning = Tuning::parse(&text, Aircraft::F16).unwrap();
        let profile = tuning.profile(Aircraft::F16);
        assert_eq!((profile.missiles(), profile.slots.len()), (5, 6));
        // The empty ones are the last, and still there.
        assert_eq!(profile.slots[5].at.x, -4.9);
        assert_eq!(profile.slots[5].missile, None);
        assert!(tuning.profiles.describe(profile).contains("1 x AIM-9"));
    }

    #[test]
    fn unusable_profiles_are_refused_by_name() {
        for (place, name, value, wanted) in [
            // Names that mean nothing or two things.
            (
                "id: \"f16\"",
                "gun",
                "\"gau8\"",
                "f16: there is no weapon \"gau8\"",
            ),
            (
                "id: \"f14\"",
                "weapons",
                "[\"aim99\"",
                "f14: there is no weapon \"aim99\"",
            ),
            (
                "missiles: [",
                "id",
                "\"m61a1\"",
                "the id m61a1 is used twice",
            ),
            ("aircraft: [", "id", "\"f16\"", "the id f16 is used twice"),
            (
                "aircraft: [",
                "id",
                "\"f15\"",
                "there is no aircraft \"f15\"",
            ),
            ("guns: [", "id", "\"\"", "\"\" is no id"),
            ("guns: [", "id", "\"M61 A1\"", "\"M61 A1\" is no id"),
            ("id: \"aim7\"", "name", "\" \"", "aim7: name is empty"),
            ("id: \"f16\"", "variant", "\"\"", "f16: variant is empty"),
            // The wrong kind of thing.
            ("id: \"f14\"", "gun", "\"aim9\"", "f14: aim9 is not a gun"),
            (
                "id: \"m61a1\"",
                "visual",
                "Phoenix",
                "m61a1: visual is Phoenix",
            ),
            (
                "id: \"aim54\"",
                "visual",
                "Tracer",
                "aim54: visual is Tracer",
            ),
            ("id: \"aim54\"", "visual", "Rocket", "Rocket"),
            ("id: \"aim9\"", "role", "Gun", "Gun"),
            // Numbers.
            ("id: \"f14\"", "engine_count", "0", "f14: engine_count is 0"),
            (
                "id: \"f14\"",
                "engine_count",
                "1",
                "f14: engine_count is 1, its model has 2",
            ),
            (
                "id: \"f16\"",
                "engine_count",
                "2",
                "f16: engine_count is 2, its model has 1",
            ),
            ("id: \"f16\"", "engine_count", "-1", "out of bounds"),
            ("id: \"m61a1\"", "fire_rate", "0.0", "m61a1: fire_rate is 0"),
            ("id: \"m61a1\"", "damage", "-8.0", "m61a1: damage is -8"),
            ("id: \"m61a1\"", "speed", "inf", "m61a1: speed is inf"),
            ("id: \"m61a1\"", "lifetime", "60.0", "m61a1: lifetime is 60"),
            ("id: \"f16\"", "decoys", "1000", "f16: decoys is 1000"),
            // Further than an enemy can be chosen.
            (
                "id: \"aim54\"",
                "lock_range",
                "7000.0",
                "aim54: lock_range is 7000",
            ),
            ("id: \"aim9\"", "lock_angle", "0.0", "aim9: lock_angle is 0"),
            ("id: \"aim9\"", "lock_time", "0.0", "aim9: lock_time is 0"),
            ("id: \"aim7\"", "smoke", "0.0", "aim7: smoke is 0"),
            ("id: \"aim9\"", "damage", "0.0", "aim9: damage is 0"),
            ("id: \"aim9\"", "cooldown", "NaN", "aim9: cooldown is NaN"),
            ("id: \"aim7\"", "speed", "0.0", "aim7: speed is 0"),
            (
                "id: \"aim7\"",
                "acceleration",
                "0.0",
                "aim7: acceleration is 0",
            ),
            (
                "id: \"aim120\"",
                "turn_rate",
                "-90.0",
                "aim120: turn_rate is -90",
            ),
            ("id: \"aim120\"", "reach", "-1.0", "aim120: reach is -1"),
            ("id: \"aim54\"", "lifetime", "inf", "aim54: lifetime is inf"),
        ] {
            let error = parse(&replaced(place, name, value)).expect_err(wanted);
            assert!(error.contains(wanted), "{error}, expected {wanted}");
        }
        // A whole entry is missing or has a field too many.
        let whole = include_str!("../assets/config/tuning.ron");
        assert!(parse(whole).is_ok());
        let start = whole
            .find("            (\n                id: \"f16\"")
            .unwrap();
        let end = start + whole[start..].find("\n            ),\n").unwrap() + 15;
        let without = format!("{}{}", &whole[..start], &whole[end..]);
        assert_eq!(parse(&without).unwrap_err(), "f16 has no profile");
        let extra = whole.replacen("role: Short,", "role: Short, range: 1.0,", 1);
        assert!(parse(&extra).unwrap_err().contains("range"));
    }

    /// The shipped profiles and a made-up aircraft with weapons that no other has. Only this test knows it, and
    /// the game itself would refuse it, because it has no model and no flight values.
    fn with_a_third() -> Profiles {
        #[derive(Deserialize)]
        struct Section {
            profiles: ProfilesFile,
        }
        let whole = include_str!("../assets/config/tuning.ron");
        let Section { mut profiles } = ron::from_str(whole).unwrap();
        let more: ProfilesFile = ron::from_str(
            r#"(
            guns: [(id: "testgun", name: "Test gun", visual: Tracer,
                fire_rate: 20.0, damage: 5.0, speed: 900.0, lifetime: 1.4)],
            missiles: [(id: "testmissile", name: "Test missile", role: Long, visual: Phoenix,
                lock_range: 3000.0, lock_angle: 20.0, lock_time: 0.8,
                damage: 25.0, cooldown: 0.5, speed: 900.0, acceleration: 900.0, turn_rate: 200.0,
                reach: 15.0, lifetime: 9.0, smoke: 1.0)],
            aircraft: [(id: "test3", name: "Third", variant: "T-3", engine_count: 1,
                carrier_capable: false, decoys: 3, weapons: ["testgun", "testmissile"],
                slots: [
                    (id: "one", takes: [Long], at: (0.0, -1.0, 0.0), mount: (0.0, 0.5)),
                    (id: "two", takes: [Long], at: (1.0, -1.0, 0.0), mount: (0.0, 0.5)),
                    (id: "three", takes: [Long], at: (2.0, -1.0, 0.0), mount: (0.0, 0.5)),
                ],
                loadout: (gun: "testgun", missiles: [
                    ("one", "testmissile"), ("two", "testmissile"), ("three", "testmissile"),
                ]))],
        )"#,
        )
        .unwrap();
        profiles.guns.extend(more.guns);
        profiles.missiles.extend(more.missiles);
        profiles.aircraft.extend(more.aircraft);
        Profiles::read(profiles, 6000.0).unwrap()
    }

    /// Puts this side into the third aircraft, in the same way as everybody is equipped.
    fn equip(fight: &mut Fight, entity: Entity, team: Team) -> MissileId {
        fight.tuning().profiles = with_a_third();
        let tuning = fight.tuning().clone();
        let profile = tuning.profiles.aircraft("test3").unwrap();
        let new = combatant(team, profile, &tuning.combat);
        fight.game.app.world_mut().entity_mut(entity).insert(new);
        profile.slots[0].missile.unwrap()
    }

    #[test]
    fn the_player_can_fight_with_a_third_aircraft() {
        let mut fight = range();
        let player = fight.player;
        equip(&mut fight, player, Team::Player);
        let target = fight.lock_on();
        fight.game.tap(KeyCode::KeyL);
        let rack = fight.game.app.world().get::<Rack>(player).unwrap();
        assert_eq!(rack.left(), 2);
        fight.game.fly(3.0);
        assert_eq!(fight.health(target), Some(75.0), "its own missile");
        let ahead = fight.game.flight().position + Vec3::NEG_Z * 600.0;
        fight.put(target, ahead);
        fight.game.tap(KeyCode::KeyJ);
        fight.game.fly(1.0);
        assert_eq!(fight.health(target), Some(70.0), "its own gun");
    }

    #[test]
    fn an_enemy_can_fight_with_a_third_aircraft() {
        let ahead = Vec3::new(-1385.0, 400.0, 2200.0);
        let mut fight = enemy::tests::scramble_armed(&[(ahead, 3.1)]);
        let enemy = fight.enemy();
        let own = equip(&mut fight, enemy, Team::Enemy);
        // The player has to live until it has used both.
        fight.tuning().enemy.launch_damage = 0.004;
        let (mut launched, mut fired) = (false, false);
        for _ in 0..60 * 90 {
            fight.game.frames(1);
            let world = fight.game.app.world_mut();
            for missile in world.query::<&Missile>().iter(world) {
                assert_eq!(missile.weapon(), own);
                launched = true;
            }
            fired |= world.query::<&Shot>().iter(world).next().is_some();
            if launched && fight.log().hits.iter().any(|hit| hit.health_left < 95.0) {
                break;
            }
        }
        assert!(launched && fired);
        // Whatever a missile did, a shot of its gun takes 5 and not 8.
        let left: Vec<_> = fight.health_after_each_hit();
        let costs = left.windows(2).map(|pair| pair[0] - pair[1]);
        let first = left.first().map(|left| 100.0 - left);
        for cost in first.into_iter().chain(costs) {
            assert!(cost < 0.11 || (cost - 5.0).abs() < 0.01, "{left:?}");
        }
        assert!(left.last().is_some_and(|left| *left < 95.1), "{left:?}");
    }
}
