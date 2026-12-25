//! What hangs on an aircraft, and what its missiles look like. Only for the eye: how many are left is up to
//! `missile::Rack`, and nothing here is ever asked for it.
//!
//! `hang` compares in every frame what the rack says with what is there, and changes only the difference. So a
//! launch, a crash, a restart and other values in `tuning.ron` need no code of their own, and nothing can be
//! there twice. The slots belong to the model and not to its moving parts: on the F-14 nothing may be fixed to
//! a wing, because that turns.

use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, TAU};

use bevy::{
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
};

use crate::{config::Tuning, effects::EffectAssets, missile::Rack, profile::Visual};

/// Length of all pylons and rails along the aircraft, and their thickness.
const MOUNT: (f32, f32) = (1.3, 0.09);

/// A missile that has not left yet, or what it hangs on.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub struct Store {
    at: Vec3,
    shape: Shape,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Shape {
    Missile(Visual),
    /// The way from the missile to the aircraft.
    Mount(Vec2),
}

impl Store {
    fn place(&self) -> Transform {
        let Shape::Mount(way) = self.shape else {
            return Transform::from_translation(self.at);
        };
        Transform::from_translation(self.at + way.extend(0.0) / 2.0)
            .with_rotation(Quat::from_rotation_z(way.to_angle() - FRAC_PI_2))
            .with_scale(Vec3::new(MOUNT.1, way.length(), MOUNT.0))
    }
}

/// Everything that should be seen on an aircraft with this rack.
fn wanted(rack: &Rack, tuning: &Tuning) -> Vec<Store> {
    let mut all = Vec::new();
    for slot in rack.slots() {
        all.push(Store {
            at: slot.at,
            shape: Shape::Mount(slot.mount),
        });
        all.extend(slot.missile.map(|missile| Store {
            at: slot.at,
            shape: Shape::Missile(tuning.profiles.missile(missile).visual),
        }));
    }
    all
}

/// Lets the models of all aircraft show what their racks hold.
pub fn hang(
    mut commands: Commands,
    tuning: Res<Tuning>,
    effects: Res<EffectAssets>,
    aircraft: Query<(Entity, &Rack, &Children)>,
    // A model has children as soon as it is loaded. The dart that replaces a broken one is no `WorldAssetRoot`,
    // so nothing hangs in the air below it.
    models: Query<&Children, With<WorldAssetRoot>>,
    stores: Query<&Store>,
) {
    for (jet, rack, parts) in &aircraft {
        // A motionless target is its own model.
        let mut places = std::iter::once(jet).chain(parts.iter());
        let Some(model) = places.find(|place| models.contains(*place)) else {
            continue;
        };
        let mut missing = wanted(rack, &tuning);
        for &part in models.get(model).into_iter().flatten() {
            let Ok(store) = stores.get(part) else {
                continue;
            };
            if let Some(i) = missing.iter().position(|wanted| wanted == store) {
                missing.swap_remove(i);
            } else {
                commands.entity(part).despawn();
            }
        }
        for store in missing {
            let (mesh, material) = match store.shape {
                Shape::Missile(visual) => (effects.missile(visual), &effects.missile_material),
                Shape::Mount(_) => (&effects.mount, &effects.mount_material),
            };
            commands.entity(model).with_child((
                store,
                Mesh3d(mesh.clone()),
                MeshMaterial3d(material.clone()),
                store.place(),
                // Always sunlit like the aircraft, see `aircraft::rig`.
                NotShadowReceiver,
                NotShadowCaster,
            ));
        }
    }
}

/// The shape of a missile in metres. Made for the picture: the bodies are thicker than real ones, or they would
/// be lost behind the aircraft.
pub struct Look {
    pub length: f32,
    radius: f32,
    /// Length of the pointed part.
    nose: f32,
    nose_color: Vec3,
    /// Two sets of four fins: where they begin behind the tip, how long they are, and how far they reach from
    /// the axis.
    fins: [(f32, f32, f32); 2],
}

// Light grey and not white, which would shine in the sun beside the greys of the aircraft.
const BODY: Vec3 = Vec3::new(0.34, 0.35, 0.37);
const FIN: Vec3 = Vec3::new(0.20, 0.21, 0.23);

pub fn look(visual: Visual) -> Look {
    match visual {
        // Slim, small fins in front, dark glass at the tip.
        Visual::Sidewinder | Visual::Tracer => Look {
            length: 3.0,
            radius: 0.09,
            nose: 0.35,
            nose_color: Vec3::new(0.03, 0.03, 0.04),
            fins: [(0.28, 0.28, 0.26), (2.4, 0.55, 0.33)],
        },
        // Large wings in the middle.
        Visual::Sparrow => Look {
            length: 3.7,
            radius: 0.13,
            nose: 0.7,
            nose_color: Vec3::new(0.33, 0.29, 0.21),
            fins: [(1.45, 0.6, 0.46), (3.2, 0.42, 0.38)],
        },
        // The same idea, but slimmer and with small wings.
        Visual::Amraam => Look {
            length: 3.6,
            radius: 0.115,
            nose: 0.65,
            nose_color: Vec3::new(0.22, 0.23, 0.25),
            fins: [(1.75, 0.42, 0.30), (3.15, 0.38, 0.34)],
        },
        // Thick, with long low wings.
        Visual::Phoenix => Look {
            length: 3.95,
            radius: 0.21,
            nose: 0.75,
            nose_color: Vec3::new(0.33, 0.29, 0.21),
            fins: [(1.55, 1.6, 0.42), (3.5, 0.36, 0.45)],
        },
    }
}

impl Look {
    /// Nose along -Z like that of the aircraft, origin in the middle, fins like an X.
    pub fn mesh(&self) -> Mesh {
        const SIDES: usize = 10;
        let (mut positions, mut normals, mut colors) = (vec![], vec![], vec![]);
        let mut indices: Vec<u32> = vec![];
        let front = -self.length / 2.0;
        // Distance from the tip, radius, colour. The two rings at the end of the nose divide the colours.
        let rings = [
            (0.0, 0.12, self.nose_color),
            (0.15, 0.45, self.nose_color),
            (0.5, 0.82, self.nose_color),
            (1.0, 1.0, self.nose_color),
            (1.0, 1.0, BODY),
        ]
        .map(|(share, radius, color)| (share * self.nose, radius * self.radius, color));
        let rings = [&rings[..], &[(self.length, self.radius, BODY)]].concat();
        for (i, &(z, radius, color)) in rings.iter().enumerate() {
            let slope = match rings.get(i + 1) {
                Some(next) if next.0 > z => (next.1 - radius) / (next.0 - z),
                _ => 0.0,
            };
            for side in 0..=SIDES {
                let (sin, cos) = (side as f32 / SIDES as f32 * TAU).sin_cos();
                positions.push([cos * radius, sin * radius, front + z]);
                normals.push(Vec3::new(cos, sin, -slope).normalize().to_array());
                colors.push(color.extend(1.0).to_array());
                if i + 1 < rings.len() && side < SIDES {
                    let a = (i * (SIDES + 1) + side) as u32;
                    let b = a + SIDES as u32 + 1;
                    indices.extend([a, a + 1, b, a + 1, b + 1, b]);
                }
            }
        }
        // Closed at the back, and every fin with two sides.
        let mut face = |corners: [Vec3; 4], normal: Vec3, color: Vec3| {
            let first = positions.len() as u32;
            for corner in corners {
                positions.push(corner.to_array());
                normals.push(normal.to_array());
                colors.push(color.extend(1.0).to_array());
            }
            indices.extend([0, 1, 2, 0, 2, 3].map(|i| first + i));
        };
        let back =
            |angle: f32| Vec2::from_angle(angle).extend(0.0) * self.radius + Vec3::Z * -front;
        for part in 0..SIDES / 2 {
            let angle = |step: usize| (2 * part + step) as f32 / SIDES as f32 * TAU;
            let corners = [
                Vec3::Z * -front,
                back(angle(0)),
                back(angle(1)),
                back(angle(2)),
            ];
            face(corners, Vec3::Z, FIN);
        }
        for [root_front, root_back, tip_back, tip_front] in self.fins() {
            let normal = Vec3::Z.cross(tip_back - root_back).normalize();
            face([root_front, root_back, tip_back, tip_front], normal, FIN);
            face([tip_front, tip_back, root_back, root_front], -normal, FIN);
        }
        Mesh::new(PrimitiveTopology::TriangleList, default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
            .with_inserted_indices(Indices::U32(indices))
    }

    /// Corners of all fins: at the axis front and back, at the tip back and front.
    fn fins(&self) -> impl Iterator<Item = [Vec3; 4]> {
        let front = -self.length / 2.0;
        self.fins.into_iter().flat_map(move |(from, chord, span)| {
            (0..4).map(move |i| {
                let out = Vec2::from_angle(FRAC_PI_4 + FRAC_PI_2 * i as f32).extend(0.0) * span;
                let along = |share: f32| Vec3::Z * (front + from + share * chord);
                [along(0.0), along(1.0), along(1.0) + out, along(0.6) + out]
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use bevy::gltf::GltfMaterialName;

    use super::*;
    use crate::{
        GameState,
        aircraft::{
            Aircraft,
            tests::{fly, game},
        },
        combat::{
            Team,
            tests::{Fight, PLACE},
        },
        config::asset_dir,
        enemy::Squadron,
        profile::Slot,
        target::tests::range,
    };

    /// The missiles that are seen on this aircraft, and how many pylons and rails.
    fn seen(world: &mut World, jet: Entity) -> (Vec<Store>, usize) {
        let mut stores = world.query::<(Entity, &Store)>();
        let all: Vec<_> = stores.iter(world).map(|(e, store)| (e, *store)).collect();
        let own = all.into_iter().filter(|(store, _)| {
            let mut above = world.get::<ChildOf>(*store);
            while let Some(parent) = above.map(ChildOf::parent) {
                if parent == jet {
                    return true;
                }
                above = world.get::<ChildOf>(parent);
            }
            false
        });
        let (missiles, mounts): (Vec<_>, Vec<_>) = own
            .map(|(_, store)| store)
            .partition(|store| matches!(store.shape, Shape::Missile(_)));
        (missiles, mounts.len())
    }

    /// Everybody who carries something shows exactly that, each missile once and in its slot.
    fn assert_seen(world: &mut World, how: &str) {
        let tuning = world.resource::<Tuning>().clone();
        let mut racks = world.query::<(Entity, &Rack)>();
        let racks: Vec<_> = racks.iter(world).map(|(e, r)| (e, r.clone())).collect();
        assert!(!racks.is_empty());
        let mut total = 0;
        for (jet, rack) in racks {
            let (mut missiles, mounts) = seen(world, jet);
            assert_eq!(missiles.len(), rack.left() as usize, "{how}");
            assert_eq!(mounts, rack.slots().len(), "{how}");
            for store in wanted(&rack, &tuning) {
                if matches!(store.shape, Shape::Missile(_)) {
                    let found = missiles.iter().position(|seen| *seen == store);
                    missiles.swap_remove(found.unwrap_or_else(|| panic!("{how}: {store:?}")));
                }
            }
            total += rack.left() as usize + mounts;
        }
        let all = world.query::<&Store>().iter(world).count();
        assert_eq!(all, total, "{how}: nothing without an aircraft");
    }

    /// The whole game, in which every model counts as loaded at once.
    fn with_models(mut fight: Fight) -> Fight {
        let player = fight.player;
        fight
            .game
            .app
            .add_observer(|new: On<Add<WorldAssetRoot>>, mut commands: Commands| {
                commands.entity(new.entity).with_child(());
            });
        let world = fight.game.app.world_mut();
        world
            .entity_mut(player)
            .with_child(WorldAssetRoot::default());
        fight.game.tap(KeyCode::KeyR);
        fight.game.release(&[KeyCode::KeyR]);
        fight.game.frames(2);
        fight
    }

    #[test]
    fn a_launch_takes_one_missile_from_its_slot_and_a_restart_brings_all_back() {
        for fps in [8.0, 60.0, 240.0] {
            let mut fight = with_models(range());
            fight.game.fps = fps;
            let player = fight.player;
            assert_seen(fight.game.app.world_mut(), "start");
            let entities = fight.game.entities();
            for round in 0..5 {
                fight.every_missile(|missile| {
                    (missile.damage, missile.cooldown, missile.lock_time) = (1.0, 1.5, 0.01);
                });
                fight.game.place(PLACE + Vec3::Z * 2500.0, 0.0, 190.0);
                fight.lock_on();
                for left in [6, 5, 4] {
                    fight.game.tap(KeyCode::KeyN);
                    fight.game.fly(0.1);
                    fight.game.tap(KeyCode::KeyL);
                    let world = fight.game.app.world_mut();
                    assert_eq!(seen(world, player).0.len(), left, "in the same frame");
                    assert_seen(world, "launched");
                    // Too early: nothing leaves, and nothing disappears.
                    fight.game.tap(KeyCode::KeyL);
                    let world = fight.game.app.world_mut();
                    assert_eq!(seen(world, player).0.len(), left);
                    fight.game.fly(1.6);
                }
                match round % 3 {
                    0 => {}
                    1 => fight.game.tap(KeyCode::Escape),
                    _ => {
                        // `crash` waits for 240 frames, which must be long enough to fall.
                        fight.game.fps = fps.min(120.0);
                        fight.game.crash();
                        assert_eq!(fight.game.state(), GameState::Crashed);
                    }
                }
                fight.game.fps = fps;
                assert_seen(fight.game.app.world_mut(), "at the end");
                fight.game.tap(KeyCode::KeyR);
                fight
                    .game
                    .release(&[KeyCode::KeyW, KeyCode::KeyA, KeyCode::ShiftLeft]);
                let world = fight.game.app.world_mut();
                assert_eq!(
                    seen(world, player).0.len(),
                    7,
                    "in the frame of the restart"
                );
                assert_seen(world, "restarted");
                fight.game.frames(2);
                assert_eq!(fight.game.entities(), entities, "round {round}");
            }
        }
    }

    #[test]
    fn enemies_show_their_own_missiles_and_take_them_along() {
        let mut fight = with_models(Fight::new());
        let ahead = [Vec3::new(-1385.0, 450.0, 2600.0), PLACE + Vec3::X * 900.0];
        fight
            .game
            .app
            .insert_resource(Squadron(ahead.map(|place| (place, 3.1)).to_vec()));
        fight.game.tap(KeyCode::KeyR);
        fight.game.frames(2);
        let entities = fight.game.entities();
        // One motionless target and two that fly.
        let world = fight.game.app.world_mut();
        let mut teams = world.query_filtered::<(Entity, &Team), With<Rack>>();
        let enemies: Vec<_> = teams
            .iter(world)
            .filter(|(_, team)| **team == Team::Enemy)
            .map(|(enemy, _)| enemy)
            .collect();
        assert_eq!(enemies.len(), 3);
        for &enemy in &enemies {
            let (missiles, mounts) = seen(world, enemy);
            assert_eq!((missiles.len(), mounts), (2, 6));
            let sidewinder = Shape::Missile(Visual::Sidewinder);
            assert!(missiles.iter().all(|store| store.shape == sidewinder));
        }
        // They launch, and one after the other is shot down.
        let (mut launched, player) = (false, fight.player);
        for second in 0..40 {
            fight.game.fly(1.0);
            let world = fight.game.app.world_mut();
            assert_seen(world, "in the fight");
            let mut racks = world.query_filtered::<(&Rack, &Team), With<Rack>>();
            let mut racks = racks.iter(world);
            launched |= racks.any(|(rack, team)| *team == Team::Enemy && rack.left() < 2);
            if fight.game.state() == GameState::Crashed {
                break;
            }
            if second == 30 {
                fight.request(player, Team::Player, enemies[0], 100.0);
            }
        }
        assert!(launched, "somebody launched");
        fight.game.tap(KeyCode::KeyR);
        fight.game.frames(2);
        assert_seen(fight.game.app.world_mut(), "restarted");
        assert_eq!(fight.game.entities(), entities);
    }

    #[test]
    fn other_slots_in_the_file_replace_the_old_ones() {
        let mut fight = with_models(Fight::new());
        let player = fight.player;
        let mut slots = fight.tuning().profile(Aircraft::F14).slots.clone();
        slots[0].at.y -= 0.5;
        slots[1].missile = slots[6].missile;
        slots.pop();
        let world = fight.game.app.world_mut();
        *world.get_mut::<Rack>(player).unwrap() = Rack::new(&slots, 99);
        fight.game.frames(1);
        let world = fight.game.app.world_mut();
        assert_eq!(seen(world, player).1, 6);
        assert_seen(world, "other slots");
    }

    #[test]
    fn missiles_are_closed_and_lit_from_outside() {
        for visual in Visual::MISSILES {
            let look = look(visual);
            let mesh = look.mesh();
            let points = |id| {
                let all = mesh.attribute(id).unwrap().as_float3().unwrap();
                all.iter().map(|p| Vec3::from_array(*p)).collect::<Vec<_>>()
            };
            let (positions, normals) = (
                points(Mesh::ATTRIBUTE_POSITION),
                points(Mesh::ATTRIBUTE_NORMAL),
            );
            let reach = look.fins.iter().map(|fin| fin.2).fold(0.0, f32::max);
            for (p, n) in positions.iter().zip(&normals) {
                assert!(p.z.abs() <= look.length / 2.0 + 1e-4, "{visual:?}");
                assert!(p.truncate().length() <= reach + 1e-4, "{visual:?}");
                assert!((n.length() - 1.0).abs() < 1e-3, "{visual:?}");
            }
            let corners: Vec<_> = mesh.indices().unwrap().iter().collect();
            assert!(corners.len() / 3 < 250, "{visual:?}");
            for corner in corners.chunks(3) {
                let [a, b, c] = [0, 1, 2].map(|i| positions[corner[i]]);
                let face = (b - a).cross(c - a);
                // The ring between the two colours has no height.
                if face.length() > 1e-7 {
                    assert!(
                        face.dot(normals[corner[0]]) > 0.0,
                        "{visual:?}: {a} {b} {c}"
                    );
                }
            }
        }
    }

    /// Points on the axis and the fins of a missile with the room each of them needs.
    fn body(at: Vec3, look: &Look) -> Vec<(Vec3, f32)> {
        let axis = (0..=40).map(|i| {
            let along = look.length * (i as f32 / 40.0 - 0.5);
            (at + Vec3::Z * along, look.radius)
        });
        let fins = look.fins().flat_map(|corners| {
            let [root_front, root_back, tip_back, tip_front] = corners;
            [(root_front, tip_front), (root_back, tip_back)]
                .into_iter()
                .flat_map(|(root, tip)| [0.5, 0.75, 1.0].map(|share| root.lerp(tip, share)))
                .chain([(tip_front + tip_back) / 2.0])
                .map(move |point| (at + point, 0.01))
        });
        axis.chain(fins).collect()
    }

    /// Distance from a point to a triangle.
    fn distance(p: Vec3, [a, b, c]: [Vec3; 3]) -> f32 {
        let edge = |a: Vec3, b: Vec3| {
            let way = b - a;
            let share = (p - a).dot(way) / way.length_squared().max(1e-12);
            p.distance(a + way * share.clamp(0.0, 1.0))
        };
        let normal = (b - a).cross(c - a);
        let inside = [(a, b), (b, c), (c, a)]
            .iter()
            .all(|(from, to)| (to - from).cross(p - from).dot(normal) >= 0.0);
        if inside && normal.length() > 1e-9 {
            return (p - a).dot(normal.normalize()).abs();
        }
        edge(a, b).min(edge(b, c)).min(edge(c, a))
    }

    /// All triangles of the model as it stands, and which of them belong to parts that never move.
    fn hull(app: &mut App) -> Vec<([Vec3; 3], bool)> {
        let world = app.world_mut();
        let mut parts =
            world.query_filtered::<(Entity, &Mesh3d, &GlobalTransform), With<GltfMaterialName>>();
        let meshes = world.resource::<Assets<Mesh>>();
        let mut all = Vec::new();
        for (entity, mesh, place) in parts.iter(world) {
            let node = world.get::<ChildOf>(entity).unwrap().parent();
            let fixed = world
                .get::<Name>(node)
                .is_some_and(|n| n.as_str() == "body");
            let mesh = meshes.get(&mesh.0).unwrap();
            for triangle in mesh.triangles().unwrap() {
                let corners = triangle.vertices.map(|p| place.transform_point(p));
                all.push((corners, fixed));
            }
        }
        all
    }

    /// The loadout of the file and others that its slots allow, each with the missiles that need most room.
    fn loadouts(aircraft: Aircraft) -> Vec<Vec<Slot>> {
        let file = include_str!("../assets/config/tuning.ron");
        let others: [&[(&str, &str)]; 2] = match aircraft {
            Aircraft::F14 => [
                &[("pylon", "aim54"), ("belly", "aim54")],
                &[("pylon", "aim9"), ("belly", "aim7")],
            ],
            // As it is flown more often today: AIM-120 at the tips, AIM-9 below the wings.
            Aircraft::F16 => [
                &[("tip", "aim120"), ("outer", "aim9")],
                &[("tip", "aim120"), ("middle", "aim9")],
            ],
        };
        let changed = others.map(|others| {
            let mut text = file.to_string();
            for (slot, missile) in others {
                for side in ["l", "r"] {
                    let start = text.find(&format!("(\"{slot}_{side}\", \"")).unwrap();
                    let end = start + text[start..].find(')').unwrap();
                    text.replace_range(start..end, &format!("(\"{slot}_{side}\", \"{missile}\""));
                }
            }
            text
        });
        let texts = std::iter::once(file.to_string()).chain(changed);
        texts
            .map(|text| {
                let tuning = Tuning::parse(&text, aircraft).unwrap();
                tuning.profile(aircraft).slots.clone()
            })
            .collect()
    }

    /// With the real models, in all positions of wings and control surfaces.
    #[test]
    fn nothing_floats_and_nothing_touches_the_aircraft() {
        for aircraft in Aircraft::ALL {
            let id = aircraft.id();
            let mut app = game(aircraft, asset_dir());
            let tuning = app.world().resource::<Tuning>().clone();
            let loadouts = loadouts(aircraft).into_iter().map(|slots| {
                let shape = |slot: &Slot| {
                    let missile = tuning.profiles.missile(slot.missile.unwrap());
                    body(slot.at, &look(missile.visual))
                };
                let missiles: Vec<_> = slots.iter().map(shape).collect();
                (slots, missiles, [f32::MAX; 8])
            });
            let mut loadouts: Vec<_> = loadouts.collect();
            let poses: [(f32, f32, f32, f32); 6] = [
                (190.0, 0.0, 0.0, 0.0),
                (255.0, 0.0, 0.0, 0.0),
                (190.0, 1.0, 5.0, 5.0),
                (190.0, -1.0, -5.0, -5.0),
                (470.0, 1.0, 5.0, 5.0),
                (470.0, -1.0, -5.0, -5.0),
            ];
            for (speed, turn, turn_velocity, climb_velocity) in poses {
                fly(
                    &mut app,
                    |s| {
                        (s.speed, s.turn) = (speed, turn);
                        (s.turn_velocity, s.climb_velocity) = (turn_velocity, climb_velocity);
                    },
                    400,
                );
                let hull = hull(&mut app);
                assert!(hull.len() > 15_000, "{id}: {}", hull.len());
                let all = loadouts.iter_mut();
                for (missile, nearest) in all.flat_map(|(_, m, near)| m.iter().zip(near)) {
                    for &(point, room) in missile {
                        for &(triangle, _) in &hull {
                            // Most are far away.
                            if triangle[0].distance_squared(point) < 9.0 {
                                *nearest = nearest.min(distance(point, triangle) - room);
                            }
                        }
                    }
                }
                // Every pylon and every rail ends at something that does not move, or at another pylon.
                let slots = &loadouts[0].0;
                for (i, slot) in slots.iter().enumerate() {
                    let end = slot.at + slot.mount.extend(0.0);
                    let hull = hull.iter().filter(|(_, fixed)| *fixed);
                    let to_hull = hull.map(|(triangle, _)| distance(end, *triangle));
                    let to_pylon = slots.iter().enumerate().filter(|(j, _)| *j != i);
                    let to_pylon = to_pylon.map(|(_, other)| {
                        let top = other.at + other.mount.extend(0.0);
                        distance(end, [other.at, top, top])
                    });
                    let gap = to_hull.chain(to_pylon).fold(f32::MAX, f32::min);
                    assert!(
                        gap < 0.06,
                        "{id}: the mount at {} ends {gap} m away",
                        slot.at
                    );
                }
            }
            for (_, missiles, nearest) in &loadouts {
                let nearest = &nearest[..missiles.len()];
                println!("{id}: room around each missile {nearest:.2?} m");
                assert!(nearest.iter().all(|room| *room > 0.02), "{id}: {nearest:?}");
                // Nor do they touch each other.
                for (i, one) in missiles.iter().enumerate() {
                    for (j, other) in missiles.iter().enumerate().skip(i + 1) {
                        for (p, room) in one {
                            for (q, more) in other {
                                assert!(p.distance(*q) > room + more, "{id}: {i} and {j}");
                            }
                        }
                    }
                }
            }
            // Higher than the point that counts for a crash.
            let missiles = loadouts.iter().flat_map(|(_, missiles, _)| missiles);
            let lowest = missiles.flatten().map(|(p, _)| p.y);
            assert!(lowest.fold(0.0, f32::min) > -tuning.flight.crash_clearance);
        }
    }
}
