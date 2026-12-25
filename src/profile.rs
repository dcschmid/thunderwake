//! What an aircraft is and which weapons it may carry: the section `profiles` of `tuning.ron`. All weapon
//! values are fictional game values. Names of real weapon families only give an aircraft its identity.
//!
//! In the file weapons are named by their `id`. `Profiles::read` checks all of it and turns the names into
//! `GunId` and `MissileId`, so whoever holds one of those can rely on it. Everything that is fired knows its
//! weapon by such an id, and no code of the fight asks which aircraft it came from: another aircraft is
//! another profile.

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

/// The shapes that `effects` can draw for something that was fired.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Visual {
    Tracer,
    Missile,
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
    visual: Visual,
    pub damage: f32,
    pub cooldown: f32,
    pub speed: f32,
    pub acceleration: f32,
    pub turn_rate: f32,
    pub reach: f32,
    pub lifetime: f32,
}

#[derive(Clone, Debug)]
pub struct AircraftProfile {
    pub id: String,
    pub name: String,
    pub variant: String,
    pub engine_count: u32,
    /// May start from a carrier. Nothing in the game does that yet.
    pub carrier_capable: bool,
    pub loadout: Loadout,
}

/// What an aircraft carries at the start of a flight.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Loadout {
    pub gun: GunId,
    pub missile: MissileId,
    pub missiles: u32,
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
    /// Everything it may carry.
    weapons: Vec<String>,
    loadout: LoadoutFile,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LoadoutFile {
    gun: String,
    missile: String,
    missiles: u32,
}

impl Profiles {
    /// Refuses the section as a whole if anything in it does not fit, and says what.
    pub fn read(file: ProfilesFile) -> Result<Self, String> {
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
            fits(&gun.id, gun.visual, Visual::Tracer)?;
            check(&format!("{}: ", gun.id), gun.limits())?;
        }
        for missile in &missiles {
            fits(&missile.id, missile.visual, Visual::Missile)?;
            check(&format!("{}: ", missile.id), missile.limits())?;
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
        let loadout = aircraft.loadout;
        let missile = self.missile(loadout.missile);
        format!(
            "{} ({}): engines {}, carrier {}, {}, {} x {} ({:?})",
            aircraft.name,
            aircraft.variant,
            aircraft.engine_count,
            if aircraft.carrier_capable {
                "yes"
            } else {
                "no"
            },
            self.gun(loadout.gun).name,
            loadout.missiles,
            missile.name,
            missile.role
        )
    }
}

impl AircraftFile {
    fn resolve(
        self,
        guns: &[GunProfile],
        missiles: &[MissileProfile],
    ) -> Result<AircraftProfile, String> {
        let id = &self.id;
        if self.variant.trim().is_empty() {
            return Err(format!("{id}: variant is empty"));
        }
        let gun = |name: &str| guns.iter().position(|gun| gun.id == name);
        let missile = |name: &str| missiles.iter().position(|missile| missile.id == name);
        let known = |name: &str| gun(name).is_some() || missile(name).is_some();
        let LoadoutFile {
            gun: own_gun,
            missile: own_missile,
            missiles,
        } = &self.loadout;
        for weapon in self.weapons.iter().chain([own_gun, own_missile]) {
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
            ("missiles", *missiles as f32, 0.0..=99.0),
        ];
        check(&format!("{id}: "), limits)?;
        let loadout = Loadout {
            gun: GunId(gun(own_gun).ok_or(format!("{id}: {own_gun} is not a gun"))?),
            missile: MissileId(
                missile(own_missile).ok_or(format!("{id}: {own_missile} is not a missile"))?,
            ),
            missiles: *missiles,
        };
        Ok(AircraftProfile {
            id: self.id,
            name: self.name,
            variant: self.variant,
            engine_count: self.engine_count,
            carrier_capable: self.carrier_capable,
            loadout,
        })
    }
}

/// Every id once and usable as a name, and something to show for each.
fn unique<'a>(all: impl Iterator<Item = (&'a String, &'a String)>) -> Result<(), String> {
    let mut seen = Vec::new();
    for (id, name) in all {
        let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit();
        if id.is_empty() || !id.chars().all(plain) {
            return Err(format!("\"{id}\" is no id, use a to z and 0 to 9"));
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

fn fits(id: &str, visual: Visual, wanted: Visual) -> Result<(), String> {
    if visual == wanted {
        return Ok(());
    }
    Err(format!("{id}: visual is {visual:?}, only {wanted:?} fits"))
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
    pub fn limits(&self) -> Limits {
        vec![
            ("damage", self.damage, 0.1..=100_000.0),
            ("cooldown", self.cooldown, 0.0..=60.0),
            ("speed", self.speed, 100.0..=5000.0),
            ("acceleration", self.acceleration, 1.0..=100_000.0),
            ("turn_rate", self.turn_rate, 1.0..=720.0),
            ("reach", self.reach, 0.0..=500.0),
            ("lifetime", self.lifetime, 0.1..=30.0),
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
        assert_eq!(tuning.profiles.all().len(), Aircraft::ALL.len());
        for profile in [f14, f16] {
            assert!(profile.loadout.missiles > 0);
            let line = tuning.profiles.describe(profile);
            for part in [&profile.name, &profile.variant, "M61A1 Vulcan", "AIM-9"] {
                assert!(line.contains(part), "{line}");
            }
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
                let place = format!("id: \"{aircraft}\"");
                let read = parse(&replaced(&place, "missile", &format!("\"{missile}\"")));
                if own.contains(&missile) {
                    let tuning = read.unwrap();
                    let loadout = tuning.profiles.aircraft(aircraft).unwrap().loadout;
                    assert_eq!(tuning.profiles.missile(loadout.missile).id, missile);
                } else {
                    let error = read.unwrap_err();
                    let what = format!("{aircraft}: loadout has {missile}");
                    assert!(error.starts_with(&what), "{error}");
                }
            }
        }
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
                "id: \"f16\"",
                "missile",
                "\"\"",
                "f16: there is no weapon \"\"",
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
                "id: \"f14\"",
                "missile",
                "\"m61a1\"",
                "f14: m61a1 is not a missile",
            ),
            (
                "id: \"m61a1\"",
                "visual",
                "Missile",
                "m61a1: visual is Missile",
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
            ("id: \"f16\"", "engine_count", "-1", "-1"),
            ("id: \"f14\"", "missiles", "1000", "f14: missiles is 1000"),
            ("id: \"m61a1\"", "fire_rate", "0.0", "m61a1: fire_rate is 0"),
            ("id: \"m61a1\"", "damage", "-8.0", "m61a1: damage is -8"),
            ("id: \"m61a1\"", "speed", "inf", "m61a1: speed is inf"),
            ("id: \"m61a1\"", "lifetime", "60.0", "m61a1: lifetime is 60"),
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
            missiles: [(id: "testmissile", name: "Test missile", role: Long, visual: Missile,
                damage: 25.0, cooldown: 0.5, speed: 900.0, acceleration: 900.0, turn_rate: 200.0,
                reach: 15.0, lifetime: 9.0)],
            aircraft: [(id: "test3", name: "Third", variant: "T-3", engine_count: 1,
                carrier_capable: false, weapons: ["testgun", "testmissile"],
                loadout: (gun: "testgun", missile: "testmissile", missiles: 3))],
        )"#,
        )
        .unwrap();
        profiles.guns.extend(more.guns);
        profiles.missiles.extend(more.missiles);
        profiles.aircraft.extend(more.aircraft);
        Profiles::read(profiles).unwrap()
    }

    /// Puts this side into the third aircraft, in the same way as everybody is equipped.
    fn equip(fight: &mut Fight, entity: Entity, team: Team) -> Loadout {
        fight.tuning().profiles = with_a_third();
        let tuning = fight.tuning().clone();
        let profile = tuning.profiles.aircraft("test3").unwrap();
        let new = combatant(team, profile, &tuning.combat);
        fight.game.app.world_mut().entity_mut(entity).insert(new);
        profile.loadout
    }

    #[test]
    fn the_player_can_fight_with_a_third_aircraft() {
        let mut fight = range();
        let player = fight.player;
        equip(&mut fight, player, Team::Player);
        let target = fight.lock_on();
        fight.game.tap(KeyCode::KeyL);
        let rack = *fight.game.app.world().get::<Rack>(player).unwrap();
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
        fight.tuning().enemy.launch_damage = 0.1;
        let (mut launched, mut fired) = (false, false);
        for _ in 0..60 * 90 {
            fight.game.frames(1);
            let world = fight.game.app.world_mut();
            for missile in world.query::<&Missile>().iter(world) {
                assert_eq!(missile.weapon(), own.missile);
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
