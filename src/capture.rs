//! Command line options and scripted test flights: `--script FILE` replays timed commands, takes
//! screenshots and prints frame times. See `tools/tour.txt` for the format.

use std::path::PathBuf;

use bevy::{
    ecs::entity::EntityHashMap,
    prelude::*,
    render::view::screenshot::{Screenshot, save_to_disk},
    window::WindowFocused,
};

use crate::{
    GameState,
    aircraft::Aircraft,
    alert::{Alert, Alerts, RadioCue},
    camera,
    cannon::Shot,
    combat::{self, ConditionChanged, DamageRequest, Hit, HitRadius, Source, Team, TestTargets},
    config::{CombatTuning, Tuning},
    damage::{Condition, DamageState, Spot},
    decoy::{Decoy, Dispenser},
    effects,
    encounter::{Encounter, Profile, Stage},
    ending::WayOut,
    enemy::{Attack, Phase, Pilot, Squadron, Weapon},
    flight::{FlightState, Player},
    handling::StatusChanged,
    input::{self, Actions, Controls},
    missile::{Impact, Missile, Rack},
    target::{self, Aim, Lock, Targeting},
    wear::{Piece, Plume},
};

pub struct Options {
    pub windowed: bool,
    pub vsync: bool,
    pub resolution: (u32, u32),
    pub aircraft: Aircraft,
    pub encounter: Option<Profile>,
    script: Option<PathBuf>,
    out: PathBuf,
}

impl Options {
    pub fn from_args() -> Self {
        let mut options = Self {
            windowed: false,
            vsync: true,
            resolution: (1920, 1080),
            aircraft: Aircraft::default(),
            encounter: None,
            script: None,
            out: "screenshots".into(),
        };
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            let mut value = || {
                args.next()
                    .unwrap_or_else(|| usage(&format!("{arg} needs a value")))
            };
            match arg.as_str() {
                "--windowed" => options.windowed = true,
                "--no-vsync" => options.vsync = false,
                "--size" => {
                    let size = value();
                    let parsed = size
                        .split_once('x')
                        .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)));
                    options.resolution =
                        parsed.unwrap_or_else(|| usage("--size expects WIDTHxHEIGHT"));
                    options.windowed = true;
                }
                "--aircraft" => {
                    options.aircraft = Aircraft::from_id(&value().to_lowercase())
                        .unwrap_or_else(|| usage("--aircraft expects f14 or f16"));
                }
                "--encounter" => {
                    let profile = Profile::from_id(&value().to_lowercase());
                    options.encounter =
                        Some(profile.unwrap_or_else(|| usage("--encounter expects a or b")));
                }
                "--script" => options.script = Some(value().into()),
                "--out" => options.out = value().into(),
                "--help" | "-h" => usage(""),
                other => usage(&format!("unknown option {other}")),
            }
        }
        options
    }
}

fn usage(problem: &str) -> ! {
    if !problem.is_empty() {
        eprintln!("{problem}\n");
    }
    eprintln!(
        "thunderwake [--windowed] [--size WIDTHxHEIGHT] [--no-vsync]\n\
         \x20           [--aircraft f14|f16] [--encounter a|b] [--script FILE] [--out DIR]\n\n\
         --windowed        start in a window instead of borderless fullscreen\n\
         --size            window size, implies --windowed\n\
         --no-vsync        uncapped frame rate\n\
         --aircraft        aircraft to fly, model and flight values; f14 is the default\n\
         --encounter       test encounter: a is one enemy, b is three; without it nobody attacks\n\
         --script, --out   replay a scripted test flight and store its screenshots"
    );
    std::process::exit(if problem.is_empty() { 0 } else { 2 })
}

#[derive(Resource)]
struct Script {
    /// Seconds, command, arguments; in order.
    lines: std::vec::IntoIter<(f32, Vec<String>)>,
    next: Option<(f32, Vec<String>)>,
    /// Set by the first `input` command; until then keyboard and gamepad stay in charge.
    held: Option<Controls>,
    out: PathBuf,
    frames: Vec<f32>,
    /// The most of everything at once since the last `stats`, in the order of `COUNTED`.
    most: [usize; 6],
    clock: f32,
}

const COUNTED: [&str; 6] = ["entities", "plumes", "puffs", "pieces", "shots", "missiles"];

pub fn plugin(app: &mut App, options: Options) {
    let Some(path) = options.script else { return };
    let text = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| usage(&format!("cannot read {}: {e}", path.display())));
    std::fs::create_dir_all(&options.out).expect("output directory can be created");
    let lines: Vec<_> = text
        .lines()
        .map(|line| line.split('#').next().unwrap_or("").trim())
        .filter(|line| !line.is_empty())
        .map(|line| {
            let mut words = line.split_whitespace().map(str::to_string);
            let time = words.next().and_then(|w| w.parse().ok());
            (
                time.unwrap_or_else(|| usage(&format!("script line needs a time: {line}"))),
                words.collect(),
            )
        })
        .collect();
    let mut lines = lines.into_iter();
    app.insert_resource(Script {
        next: lines.next(),
        lines,
        held: None,
        out: options.out,
        frames: Vec::new(),
        most: [0; 6],
        clock: -0.5,
    })
    // Scripted flights go on in the background.
    .add_systems(PreUpdate, |mut focus: ResMut<Messages<WindowFocused>>| {
        focus.clear()
    })
    .add_systems(
        PreUpdate,
        run_script
            .after(input::read_input)
            .run_if(not(in_state(GameState::Loading))),
    )
    .add_systems(
        Update,
        (
            (print_hits, print_changes, print_status).chain(),
            print_alerts,
            print_lock.after(target::switch),
            print_missiles,
            print_enemies,
            print_encounter,
            print_ending,
        ),
    );
}

/// One line whenever the encounter reaches another stage.
fn print_encounter(encounter: Option<Res<Encounter>>, mut last: Local<Option<Stage>>) {
    let Some(encounter) = encounter else { return };
    if last.replace(encounter.stage()) != Some(encounter.stage()) {
        println!("         {}", encounter_line(&encounter));
    }
}

/// One line when a flight is over, and when the pilot is asked or told something about that.
fn print_ending(
    state: Res<State<GameState>>,
    way: Res<WayOut>,
    tuning: Res<Tuning>,
    mut last: Local<(bool, String)>,
) {
    let state = *state.get();
    if state.over() && !last.0 {
        println!("         flight over: {state:?}");
    }
    // Without the seconds, which change all the time.
    let prompt = way.prompt(&tuning.combat).unwrap_or_default();
    let prompt = prompt.split("HOLD").next().unwrap_or_default().to_string();
    if prompt != last.1 && !prompt.is_empty() {
        println!("         prompt {prompt}");
    }
    *last = (state.over(), prompt);
}

fn encounter_line(encounter: &Encounter) -> String {
    format!(
        "encounter {:?} {:?}, {} of {} enemies left",
        encounter.profile,
        encounter.stage(),
        encounter.left(),
        encounter.enemies()
    )
}

/// One line whenever an enemy begins with something else, with its flight or its attack, and when it is gone.
fn print_enemies(
    player: Single<&FlightState, With<Player>>,
    enemies: Query<(Entity, &Pilot, &FlightState), Without<Player>>,
    mut gone: RemovedComponents<Pilot>,
    mut last: Local<EntityHashMap<(Phase, &'static str)>>,
) {
    for (entity, pilot, flight) in &enemies {
        let phase = pilot.phase();
        let attack = match (pilot.attack(), pilot.weapon()) {
            (Attack::Rest(_) | Attack::Watch(_), _) => "",
            (Attack::Aim(_), Weapon::Cannon) => ", aims",
            (Attack::Aim(_), Weapon::Missile) => ", aims a missile",
            (Attack::Fire(_), Weapon::Cannon) => ", fires",
            (Attack::Fire(_), Weapon::Missile) => ", launches",
        };
        if last.insert(entity, (phase, attack)) != Some((phase, attack)) {
            println!(
                "         enemy {} {phase:?}{attack} at {:.0}, {:.0} m away, {:.0} m/s",
                pilot.number(),
                flight.position,
                flight.position.distance(player.position),
                flight.speed
            );
        }
    }
    for entity in gone.read() {
        // Not those that a script replaced before anybody saw them.
        if last.remove(&entity).is_some() {
            println!("         enemy gone");
        }
    }
}

fn print_missiles(
    launched: Query<&Missile, Added<Missile>>,
    released: Query<&Decoy, Added<Decoy>>,
    mut gone: RemovedComponents<Missile>,
    mut impacts: MessageReader<Impact>,
    tuning: Res<Tuning>,
    player: Single<(&Rack, &Dispenser), With<Player>>,
) {
    let (rack, dispenser) = *player;
    for missile in &launched {
        let weapon = &tuning.profiles.missile(missile.weapon()).id;
        match missile.team() {
            Team::Player => println!("         missile launched, {} left, {weapon}", rack.left()),
            Team::Enemy => println!("         enemy missile launched, {weapon}"),
        }
    }
    for decoy in &released {
        match decoy.team {
            Team::Player => println!("         flares released, {} left", dispenser.left()),
            Team::Enemy => println!("         enemy flares released"),
        }
    }
    for impact in impacts.read() {
        println!("         missile impact at {:.0}", impact.position);
    }
    for _ in gone.read() {
        println!("         missile gone");
    }
}

/// One line whenever the lock reaches another stage or another target, or something else is in its way.
fn print_lock(
    targeting: Res<Targeting>,
    places: Query<&Transform>,
    mut last: Local<Option<(Option<Entity>, String)>>,
) {
    // Without the place, which changes all the time when the target flies.
    let stage = targeting
        .state()
        .map_or_else(String::new, |(_, lock)| lock_stage(lock, targeting.aim()));
    let now = Some((targeting.state().map(|(target, _)| target), stage));
    if *last != now {
        println!("         {}", lock_line(&targeting, &places));
        *last = now;
    }
}

fn lock_stage(lock: Lock, aim: Aim) -> String {
    let stage = match lock {
        Lock::Acquiring(_) => "Acquiring".into(),
        lock => format!("{lock:?}"),
    };
    match aim {
        Aim::Clear => stage,
        aim => format!("{stage} ({aim:?})"),
    }
}

fn lock_line(targeting: &Targeting, places: &Query<&Transform>) -> String {
    let Some((target, lock)) = targeting.state() else {
        return "no target".into();
    };
    let stage = lock_stage(lock, targeting.aim());
    let place = places.get(target).map_or(Vec3::NAN, |p| p.translation);
    format!("target at {place:.0} {stage}")
}

fn print_hits(mut hits: MessageReader<Hit>) {
    for hit in hits.read() {
        println!(
            "         {:?} hit by {}, {:?} on {}, health {}{} at {:.0}, {:.0} m/s",
            hit.team,
            hit.attacker,
            hit.source,
            hit.part,
            hit.health_left,
            if hit.destroyed() { ", destroyed" } else { "" },
            hit.position,
            hit.velocity.length()
        );
    }
}

fn print_changes(mut changes: MessageReader<ConditionChanged>) {
    for change in changes.read() {
        println!(
            "         {:?} {} {:?} -> {:?}",
            change.team, change.part, change.from, change.to
        );
    }
}

fn print_status(mut news: MessageReader<StatusChanged>) {
    for news in news.read() {
        println!("         {:?} is {:?} now", news.team, news.to);
    }
}

/// One line whenever other warnings are in the middle of the picture, and one for each radio cue.
fn print_alerts(
    alerts: Res<Alerts>,
    mut radio: MessageReader<RadioCue>,
    mut last: Local<Vec<Alert>>,
) {
    if *last != alerts.now() {
        *last = alerts.now().to_vec();
        println!("         warnings {:?}", alerts.now());
    }
    for cue in radio.read() {
        println!("         radio {}: {}", cue.id(), cue.text());
    }
}

/// Every part that is not as new, nothing for an aircraft that is.
fn damage_line(state: &DamageState, t: &CombatTuning) -> String {
    let worn = state.parts().filter(|(_, left)| *left < 1.0);
    let line = worn.map(|(part, left)| format!(" {part} {left:.2} {:?}", Condition::of(left, t)));
    let mut line: String = line.collect();
    if let Some(left) = state.fuel_time(t) {
        line += &format!(" fuel for {left:.0} s");
    }
    line
}

/// Frame times in milliseconds: the average, how long the slow ones take, and how many miss 60 FPS. `1% low`
/// is the frame rate of the slowest hundredth.
fn frame_line(frames: &mut [f32]) -> String {
    if frames.is_empty() {
        return "no frames".into();
    }
    frames.sort_by(f32::total_cmp);
    let mean = |frames: &[f32]| frames.iter().sum::<f32>() / frames.len() as f32;
    let share = |p: f32| frames[((frames.len() - 1) as f32 * p) as usize];
    let slowest = &frames[frames.len() - frames.len().div_ceil(100)..];
    let average = mean(frames);
    // A little more than 1000 / 60, because a clock is never exact.
    let missed = frames.iter().filter(|ms| **ms > 16.8).count() as f32 / frames.len() as f32;
    format!(
        "{:5.1} fps  avg {average:5.2} ms  median {:5.2}  95% {:5.2}  99% {:5.2}  max {:5.2}  1% low {:5.1} fps  over 16.8 ms {:.1} %  ({} frames)",
        1000.0 / average,
        share(0.5),
        share(0.95),
        share(0.99),
        share(1.0),
        1000.0 / mean(slowest),
        missed * 100.0,
        frames.len()
    )
}

fn run_script(
    mut commands: Commands,
    time: Res<Time<Real>>,
    tuning: Res<Tuning>,
    mut script: ResMut<Script>,
    mut controls: ResMut<Controls>,
    mut actions: ResMut<Actions>,
    mut aircraft: Single<&mut FlightState, With<Player>>,
    mode: Res<camera::CameraMode>,
    kind: Res<Aircraft>,
    state: Res<State<GameState>>,
    counts: (
        Query<()>,
        Query<(), With<Shot>>,
        Query<(), With<Missile>>,
        Single<(&Rack, &Dispenser), With<Player>>,
        Query<&Plume>,
        Query<(), With<Piece>>,
    ),
    combatants: Query<(Entity, &Team, &DamageState, &HitRadius)>,
    mut targets: (
        ResMut<TestTargets>,
        Res<Targeting>,
        Query<&Transform>,
        ResMut<Squadron>,
        Option<Res<Encounter>>,
    ),
    mut next: ResMut<NextState<GameState>>,
    mut exit: MessageWriter<AppExit>,
) {
    // A hitch must not swallow the time between two commands.
    script.clock += time.delta_secs().min(0.05);
    script.frames.push(time.delta_secs() * 1000.0);
    let now = [
        counts.0.iter().count(),
        counts.4.iter().count(),
        counts.4.iter().map(Plume::puffs).sum(),
        counts.5.iter().count(),
        counts.1.iter().count(),
        counts.2.iter().count(),
    ];
    for (most, now) in script.most.iter_mut().zip(now) {
        *most = now.max(*most);
    }
    while script
        .next
        .as_ref()
        .is_some_and(|(at, _)| *at <= script.clock)
    {
        let (at, words) = script.next.take().unwrap();
        script.next = script.lines.next();
        let number = |i: usize| {
            words
                .get(i)
                .and_then(|w| w.parse::<f32>().ok())
                .unwrap_or(0.0)
        };
        match words.first().map(String::as_str).unwrap_or("") {
            // pose X Y Z HEADING SPEED
            "pose" => {
                let position = Vec3::new(number(1), number(2), number(3));
                **aircraft =
                    FlightState::at(position, number(4).to_radians(), number(5), &tuning.flight);
                commands.run_system_cached(camera::reset);
                commands.run_system_cached(effects::reset);
                commands.run_system_cached(combat::reset);
                next.set(GameState::Flying);
            }
            // input TURN CLIMB THROTTLE AFTERBURNER [ROLL] [FIRE]
            "input" => {
                script.held = Some(Controls {
                    turn: number(1),
                    climb: number(2),
                    throttle: number(3),
                    afterburner: number(4) > 0.0,
                    roll: number(5) > 0.0,
                    fire: number(6) > 0.0,
                });
            }
            // target X Y Z HEADING [friend]
            "target" => {
                let place = Transform::from_xyz(number(1), number(2), number(3))
                    .with_rotation(Quat::from_rotation_y(-number(4).to_radians()));
                let friend = words.get(5).is_some_and(|word| word == "friend");
                let team = if friend { Team::Player } else { Team::Enemy };
                targets.0.0.push((team, place));
                commands.run_system_cached(combat::reset);
            }
            // enemy X Y Z HEADING
            "enemy" => {
                let place = Vec3::new(number(1), number(2), number(3));
                targets.3.0.push((place, number(4).to_radians()));
                commands.run_system_cached(combat::reset);
            }
            // damage FROM TO AMOUNT [PART]
            "damage" => {
                let find = |i: usize| {
                    let team = match words.get(i).map(String::as_str) {
                        Some("player") => Team::Player,
                        Some("enemy") => Team::Enemy,
                        _ => return None,
                    };
                    combatants.iter().find(|(_, side, ..)| **side == team)
                };
                // The hull, or a part that the target has.
                let part = |state: &DamageState| {
                    let wanted = words.get(4).map_or("hull", String::as_str);
                    let mut parts = state.parts().map(|(part, _)| part);
                    parts.find(|part| part.to_string() == wanted)
                };
                let everybody = words.get(2).is_some_and(|to| to == "enemies");
                let targets: Vec<_> = if everybody {
                    let all = combatants.iter();
                    all.filter(|(_, team, ..)| **team == Team::Enemy).collect()
                } else {
                    find(2).into_iter().collect()
                };
                let hits: Vec<_> = targets
                    .into_iter()
                    .filter_map(|(target, _, state, _)| Some((target, part(state)?)))
                    .collect();
                if let Some((attacker, &team, ..)) = find(1)
                    && !hits.is_empty()
                {
                    for (target, part) in hits {
                        commands.write_message(DamageRequest {
                            attacker,
                            team,
                            target,
                            source: Source::Script,
                            spot: Spot::Only(part),
                            amount: number(3),
                        });
                    }
                } else {
                    println!(
                        "[{at:6.2}] nobody or no such part there for: {}",
                        words.join(" ")
                    );
                }
            }
            "camera" => actions.camera = true,
            "next_target" => actions.next_target = true,
            "launch" => actions.launch = true,
            "next_weapon" => actions.next_weapon = true,
            "flares" => actions.flares = true,
            "eject" => actions.eject = true,
            "pause" => actions.pause = true,
            "restart" => actions.restart = true,
            "confirm" => actions.confirm = true,
            "fps" => actions.toggle_fps = true,
            "help" => actions.toggle_help = true,
            "shot" => {
                let path = script.out.join(format!(
                    "{}.png",
                    words.get(1).map_or("shot", String::as_str)
                ));
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(path));
            }
            // state LABEL: print where the aircraft is
            "state" => println!(
                "[{at:6.2}] {} {} pos {:.0} heading {:.0} speed {:.0} bank {:.0} throttle {:.2} burner {:.1} {:?} {:?} entities {} plumes {} puffs {} pieces {} shots {} missiles {} + {} flares {} weapon {} {}{}{}",
                kind.id(),
                words.get(1).map_or("", String::as_str),
                aircraft.position,
                aircraft.heading.to_degrees(),
                aircraft.speed,
                aircraft.bank(&tuning.flight).to_degrees(),
                aircraft.throttle,
                aircraft.afterburner,
                *mode,
                state.get(),
                counts.0.iter().count(),
                counts.4.iter().count(),
                counts.4.iter().map(Plume::puffs).sum::<usize>(),
                counts.5.iter().count(),
                counts.1.iter().count(),
                counts.3.0.left(),
                counts.2.iter().count(),
                counts.3.1.left(),
                counts.3.0.selected().map_or_else(
                    || "none".into(),
                    |(kind, left)| format!("{} {left}", tuning.profiles.missile(kind).id)
                ),
                lock_line(&targets.1, &targets.2),
                combatants
                    .iter()
                    .map(|(_, team, state, radius)| format!(
                        " {team:?} health {} radius {}{}",
                        state.health(),
                        radius.0,
                        damage_line(state, &tuning.combat)
                    ))
                    .collect::<String>(),
                targets
                    .4
                    .as_deref()
                    .map_or_else(String::new, |e| format!("; {}", encounter_line(e)))
            ),
            // stats LABEL: print and reset frame times
            "stats" => {
                let label = words.get(1).map_or("", String::as_str);
                let mut frames = std::mem::take(&mut script.frames);
                let most = std::mem::take(&mut script.most);
                println!("[{at:6.2}] {label:<14} {}", frame_line(&mut frames));
                let most = COUNTED
                    .iter()
                    .zip(most)
                    .map(|(name, most)| format!(" {name} {most}"));
                println!("         most at once:{}", most.collect::<String>());
            }
            "quit" => {
                exit.write(AppExit::Success);
            }
            other => warn!("unknown script command: {other}"),
        }
    }
    if let Some(held) = script.held {
        *controls = held;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_times_are_summed_up_correctly() {
        // 198 even frames and two slow ones, in any order.
        let mut frames = vec![10.0; 200];
        frames[3] = 40.0;
        frames[150] = 60.0;
        let line = frame_line(&mut frames);
        for part in [
            " 96.2 fps",
            "avg 10.40 ms",
            "median 10.00",
            "99% 10.00",
            "max 60.00",
            "1% low  20.0 fps",
            "over 16.8 ms 1.0 %",
            "(200 frames)",
        ] {
            assert!(line.contains(part), "{part} in {line}");
        }
        assert!(frame_line(&mut [16.7]).contains("over 16.8 ms 0.0 %"));
        assert_eq!(frame_line(&mut []), "no frames");
    }
}
