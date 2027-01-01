//! Stages: how a building goes up, piece by piece, in working hours, and how it comes down or changes again.
//!
//! A plan is a list of steps. Each step adds or removes exactly one box and takes whole work-minutes. The day runs from 07:00 to
//! 18:00 (eleven hours, `WORK_HOURS`); the minutes count from the first one of the job, and only work-minutes are counted.
//!
//! The minutes are the module hours of `shells::cost`, spread over the boxes of each stage: the shell six (or eight, or ten) hours
//! for the ground, a floor four (three for its walls and floor, one for its stairs), a roof two or three, a garage two, the
//! workshop six, the pool four, each stone wall one, the fittings what they cost, plus three for a store room. The site hoarding
//! takes an hour to put up and an hour to take down. Nothing else is counted, so a finished build takes its module hours plus two.
//!
//! Upgrades and demolition are the same kind of job: what is not in the new build comes down first, from the top, and then what is
//! new goes up from the bottom. A roof therefore comes off before a floor is added under it.

use crate::plots::{DRIVE_HALF, Plot};
use crate::shape::{BRICK_C, CRANE_C, MIXER_C, POST_C, Part, Piece, Role, SIGN_C, TRIM_C, Tag, VAN_C, WOOD_C, front_v, shape};
use crate::shells::{Build, Roof, Use, WORK_HOURS, cost, refund};
use std::collections::BTreeMap;

/// Work-minutes in a day: 07:00 to 18:00.
pub const DAY_MINUTES: u32 = WORK_HOURS * 60;
/// The hour the day starts.
pub const START_HOUR: u32 = 7;
/// Hours the hoarding takes to put up, and again to take down, in minutes.
const FENCE_MINUTES: u32 = 60;
/// How high the hoarding stands.
const HOARD_HIGH: f32 = 1.2;
const POST_HIGH: f32 = 2.4;
const POST_SPACING: f32 = 6.0;
const POST_HALF: f32 = 0.07;
const MIXER_HIGH: f32 = 1.5;
const BRICK_HIGH: f32 = 0.8;
/// The height of the pallet under the bricks.
const PALLET_HIGH: f32 = 0.12;
/// How high the van stands, and the crane's mast.
const VAN_HIGH: f32 = 2.6;
const CRANE_HIGH: f32 = 12.0;
/// What the workers do besides the one who leads the stage.
const SUPPORT: [&str; 3] = ["mixing mortar", "carrying materials", "holding the level"];

/// A part of the job. The stages follow each other in this order, from the site hoarding to the fittings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Stage {
    /// The hoarding goes up, round the plot and not across the driveway.
    Hoarding,
    Ground,
    /// The walls and floor of a storey above the ground.
    Storey(u8),
    /// The stairs up to the storey after this one.
    Stairs(u8),
    Roof,
    Garage(u8),
    Workshop,
    Pool,
    Side(u8),
    Fittings,
    /// The lawn, the path, the drive and the hedges: the last work, once the house is done.
    Garden,
    /// The hoarding comes down again.
    Clear,
}

impl Stage {
    /// The stage a box of a build belongs to.
    pub fn of(tag: Tag) -> Stage {
        match tag {
            Tag::Hoarding => Stage::Hoarding,
            Tag::Ground => Stage::Ground,
            Tag::Storey(j) => Stage::Storey(j),
            Tag::Stairs(j) => Stage::Stairs(j),
            Tag::Roof => Stage::Roof,
            Tag::Garage(i) => Stage::Garage(i),
            Tag::Workshop => Stage::Workshop,
            Tag::Pool => Stage::Pool,
            Tag::Side(i) => Stage::Side(i),
            Tag::Fitting(_) => Stage::Fittings,
            Tag::Garden => Stage::Garden,
        }
    }

    /// The order the stages are built in. Storey 1 comes before its stairs, and the stairs before storey 2.
    fn rank(self) -> u32 {
        match self {
            Stage::Hoarding => 0,
            Stage::Ground => 1,
            Stage::Storey(j) => (20 * j as u32).saturating_sub(10),
            Stage::Stairs(j) => 20 * j as u32 + 15,
            Stage::Roof => 50,
            Stage::Garage(i) => 60 + i as u32,
            Stage::Workshop => 70,
            Stage::Pool => 80,
            Stage::Side(i) => 90 + i as u32,
            Stage::Fittings => 100,
            Stage::Garden => 150,
            Stage::Clear => 200,
        }
    }

    /// The work-minutes the stage takes in a build.
    pub fn minutes(self, build: &Build) -> u32 {
        match self {
            Stage::Hoarding | Stage::Clear => FENCE_MINUTES,
            Stage::Ground => build.shell.map_or(0, |s| s.cost().hours * 60),
            Stage::Storey(_) => 180,
            Stage::Stairs(_) => 60,
            Stage::Roof => match build.roof {
                Some(Roof::Pitched) => 180,
                Some(Roof::Flat) => 120,
                None => 0,
            },
            Stage::Garage(_) => 120,
            Stage::Workshop => 360,
            Stage::Pool => 240,
            Stage::Side(_) => 60,
            Stage::Garden => 120,
            Stage::Fittings => {
                let fitting = match build.fitting {
                    Some(Use::Home) | Some(Use::Shop) => 4,
                    Some(Use::Club) => 6,
                    None => 0,
                };
                fitting * 60 + if build.store { 180 } else { 0 }
            }
        }
    }

    /// How many workers are on the stage at once: two to four.
    pub fn workers(self) -> usize {
        match self {
            Stage::Hoarding | Stage::Clear | Stage::Stairs(_) | Stage::Side(_) | Stage::Fittings | Stage::Garden => 2,
            Stage::Garage(_) | Stage::Workshop | Stage::Pool => 3,
            Stage::Ground | Stage::Storey(_) | Stage::Roof => 4,
        }
    }

    /// What the leading worker does, in dry, friendly English.
    pub fn text(self) -> &'static str {
        match self {
            Stage::Hoarding => "putting up the hoarding",
            Stage::Ground => "pouring the slab and building the ground walls",
            Stage::Storey(_) => "laying blocks and the floor",
            Stage::Stairs(_) => "fixing the stair treads",
            Stage::Roof => "fixing the roof",
            Stage::Garage(_) => "building the garage",
            Stage::Workshop => "building the workshop",
            Stage::Pool => "digging and lining the pool",
            Stage::Side(_) => "building the stone wall",
            Stage::Fittings => "fitting out the rooms",
            Stage::Garden => "laying the lawn and the hedges",
            Stage::Clear => "taking the hoarding down",
        }
    }
}

/// One step of the work: one box goes up (`add`) or comes down, and takes `minutes` from `start`.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub add: bool,
    pub stage: Stage,
    pub piece: Piece,
    pub start: u32,
    pub minutes: u32,
}

/// The whole job from one build to another. `money` is what the owner pays (positive) or is paid back (negative).
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub steps: Vec<Step>,
    pub minutes: u32,
    pub money: i64,
}

/// A worker on the plot: where they stand, in the plot's `u` and `v`, and what they do.
#[derive(Clone, Debug, PartialEq)]
pub struct Worker {
    pub at: [f32; 2],
    pub activity: &'static str,
}

/// The day's clock for a work-minute.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clock {
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
}

/// What one sees on the plot at a work-minute: the boxes standing, the van and crane, and the workers.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub standing: Vec<Piece>,
    pub machines: Vec<Part>,
    pub workers: Vec<Worker>,
    pub stage: Option<Stage>,
    pub clock: Option<Clock>,
}

pub fn clock(minute: u32) -> Clock {
    Clock { day: minute / DAY_MINUTES, hour: START_HOUR + (minute % DAY_MINUTES) / 60, minute: minute % 60 }
}

/// The hoarding round the plot: low wooden boards on posts, open above so the walls going up can be seen from the pavement.
/// The front has a gate under a header beam, with a blue sign on the boards beside it, so anyone on the plot can walk out.
pub fn hoarding(plot: &Plot) -> Vec<Piece> {
    let (hw, hd) = (plot.wide / 2.0, plot.deep / 2.0);
    let board = |u: [f32; 2], v: [f32; 2]| Piece {
        tag: Tag::Hoarding,
        part: Part { role: Role::Hoarding, min: [u[0], 0.0, v[0]], max: [u[1], HOARD_HIGH, v[1]], colour: WOOD_C },
    };
    let bit = |u: [f32; 2], y: [f32; 2], v: [f32; 2], colour: u32| Piece {
        tag: Tag::Hoarding,
        part: Part { role: Role::Trim, min: [u[0], y[0], v[0]], max: [u[1], y[1], v[1]], colour },
    };
    let mut out = vec![
        board([-hw + 0.1, -hw + 0.3], [-hd, hd]),
        board([hw - 0.3, hw - 0.1], [-hd, hd]),
        board([-hw, -DRIVE_HALF], [-hd + 0.1, -hd + 0.3]),
        board([DRIVE_HALF, hw], [-hd + 0.1, -hd + 0.3]),
        board([-hw, hw], [hd - 0.3, hd - 0.1]),
        // The gate header beam and the sign on the front-left boards.
        bit([-DRIVE_HALF, DRIVE_HALF], [HOARD_HIGH + 0.9, POST_HIGH], [-hd + 0.1, -hd + 0.3], POST_C),
        bit([-hw + 0.5, -DRIVE_HALF - 0.3], [HOARD_HIGH + 0.2, HOARD_HIGH + 0.9], [-hd + 0.06, -hd + 0.1], SIGN_C),
    ];
    // Posts every 2.4 m along the three runs of boards, and at the gate.
    let run = |from: f32, to: f32| -> Vec<f32> {
        let n = (((to - from).abs() / POST_SPACING).ceil() as usize).max(1);
        (0..=n).map(|i| from + (to - from) * i as f32 / n as f32).collect()
    };
    for z in run(-hd, hd) {
        for x in [-hw + 0.2, hw - 0.2] {
            out.push(post([x, z]));
        }
    }
    for x in run(-hw, hw) {
        out.push(post([x, hd - 0.2]));
    }
    for x in run(-hw, -DRIVE_HALF).into_iter().chain(run(DRIVE_HALF, hw)) {
        out.push(post([x, -hd + 0.2]));
    }
    out
}

/// One post of the hoarding, standing at `at` (x, z) on the plot.
fn post(at: [f32; 2]) -> Piece {
    let r = POST_HALF;
    Piece {
        tag: Tag::Hoarding,
        part: Part { role: Role::Trim, min: [at[0] - r, 0.0, at[1] - r], max: [at[0] + r, POST_HIGH, at[1] + r], colour: POST_C },
    }
}

/// The cement mixer, on the front-left side of the plot, where a crew member stands beside it: a frame on four low wheels, a drum of
/// two stepped boxes on top, and a motor box on the side. Each is a box, in the mixer's colour or the dark of its frame.
pub fn mixer(plot: &Plot) -> Vec<Part> {
    let hd = plot.deep / 2.0;
    let (x0, x1, z0, z1) = (-DRIVE_HALF - 1.35, -DRIVE_HALF - 0.1, -hd + 0.5, -hd + 1.9);
    let part = |min: [f32; 3], max: [f32; 3], colour: u32| Part { role: Role::Machine, min, max, colour };
    let mut out = Vec::new();
    for (u, v) in [(x0, z0), (x1 - 0.25, z0), (x0, z1 - 0.25), (x1 - 0.25, z1 - 0.25)] {
        out.push(part([u, 0.0, v], [u + 0.25, 0.45, v + 0.25], TRIM_C));
    }
    out.push(part([x0 + 0.15, 0.4, z0 + 0.2], [x1 - 0.15, 0.9, z1 - 0.2], MIXER_C));
    out.push(part([x0 + 0.3, 0.9, z0 + 0.35], [x1 - 0.3, MIXER_HIGH, z1 - 0.35], MIXER_C));
    out.push(part([x1 - 0.5, 0.45, z0 + 0.1], [x1 - 0.1, 0.9, z0 + 0.4], TRIM_C));
    out
}

/// The pile of bricks on the front-right side of the plot, on a wooden pallet, waiting for the masons.
pub fn bricks(plot: &Plot) -> Vec<Part> {
    let hd = plot.deep / 2.0;
    let (u0, u1, v0, v1) = (DRIVE_HALF + 0.3, DRIVE_HALF + 1.5, -hd + 0.5, -hd + 1.3);
    vec![
        Part { role: Role::Machine, min: [u0, 0.0, v0], max: [u1, PALLET_HIGH, v1], colour: WOOD_C },
        Part { role: Role::Machine, min: [u0 + 0.05, PALLET_HIGH, v0 + 0.05], max: [u1 - 0.05, BRICK_HIGH, v1 - 0.05], colour: BRICK_C },
    ]
}

/// The van, parked on the pavement beside the driveway, where the kerb is.
pub fn van(plot: &Plot) -> Part {
    let kerb = -plot.deep / 2.0 - plot.drive;
    Part {
        role: Role::Machine,
        min: [-(DRIVE_HALF + 0.6 + 5.2), 0.0, kerb - 6.0],
        max: [-(DRIVE_HALF + 0.6), VAN_HIGH, kerb],
        colour: VAN_C,
    }
}

/// The crane, in the side gap on the right: a base, a tower with a cab on top, a jib out over the plot with its counter-jib behind,
/// and a cable hanging from the tip to a hook. Each is a box, so the crane is made of several pieces and not one bar.
pub fn crane(plot: &Plot) -> Vec<Part> {
    let (u, v) = (plot.wide / 2.0 - 1.5, -plot.deep / 2.0 + 2.0);
    let top = CRANE_HIGH;
    let part = |min: [f32; 3], max: [f32; 3]| Part { role: Role::Machine, min, max, colour: CRANE_C };
    vec![
        part([u - 0.9, 0.0, v - 0.9], [u + 0.9, 0.5, v + 0.9]),
        part([u - 0.25, 0.5, v - 0.25], [u + 0.25, top, v + 0.25]),
        part([u - 0.5, top - 0.4, v - 0.4], [u + 0.5, top + 0.2, v + 0.4]),
        part([u - 9.0, top - 0.2, v - 0.2], [u + 0.4, top + 0.2, v + 0.2]),
        part([u - 0.4, top - 0.2, v - 0.2], [u + 2.5, top + 0.2, v + 0.2]),
        part([u - 8.95, top - 6.0, v - 0.04], [u - 8.85, top - 0.2, v + 0.04]),
        part([u - 9.2, top - 6.4, v - 0.25], [u - 8.6, top - 5.8, v + 0.25]),
    ]
}

/// Where worker `i` stands: two at the front wall being built, either side of the door, one in the opening with something to carry,
/// and one on the driveway strip, so that from the gate the crew is in view and not behind the hoarding.
pub fn spot(plot: &Plot, i: usize) -> [f32; 2] {
    let wall = front_v(plot) - 0.8;
    let strip = -plot.deep / 2.0 + 0.9;
    match i {
        0 => [-1.2, wall],
        1 => [1.2, wall],
        2 => [0.0, strip],
        _ => [-1.2, strip],
    }
}

/// The boxes of a build on the plot, in the order they go up.
fn pieces_of(plot: &Plot, build: &Build) -> Vec<Piece> {
    let mut v = shape(plot, build).pieces;
    v.sort_by_key(|p| Stage::of(p.tag).rank());
    v
}

/// Minutes for each item, in order: the stage's minutes spread over its boxes, at least a minute each.
fn durations(build: &Build, items: &[(Stage, Piece)]) -> Vec<u32> {
    let mut count: BTreeMap<Stage, u32> = BTreeMap::new();
    for (s, _) in items {
        *count.entry(*s).or_default() += 1;
    }
    let mut seen: BTreeMap<Stage, u32> = BTreeMap::new();
    items
        .iter()
        .map(|(s, _)| {
            let n = count[s];
            let total = s.minutes(build);
            let i = seen.entry(*s).or_default();
            let extra = u32::from(*i < total % n);
            *i += 1;
            (total / n + extra).max(1)
        })
        .collect()
}

/// The job from `from` to `to`: the hoarding goes up, what is not wanted comes down (top first), what is new goes up (bottom first),
/// and the hoarding comes down. Going from nothing to a build is the first case, demolition the last.
pub fn plan(plot: &Plot, from: &Build, to: &Build) -> Plan {
    let before = pieces_of(plot, from);
    let after = pieces_of(plot, to);
    if before == after {
        return Plan { steps: Vec::new(), minutes: 0, money: 0 };
    }
    let mut removed: Vec<Piece> = before.iter().filter(|p| !after.contains(p)).cloned().collect();
    removed.reverse();
    let added: Vec<Piece> = after.iter().filter(|p| !before.contains(p)).cloned().collect();

    let fence = hoarding(plot);
    let up: Vec<(Stage, Piece)> = fence.iter().map(|p| (Stage::Hoarding, p.clone())).collect();
    let down: Vec<(Stage, Piece)> = fence.iter().map(|p| (Stage::Clear, p.clone())).collect();
    let rem: Vec<(Stage, Piece)> = removed.iter().map(|p| (Stage::of(p.tag), p.clone())).collect();
    let add: Vec<(Stage, Piece)> = added.iter().map(|p| (Stage::of(p.tag), p.clone())).collect();

    let mut steps = Vec::new();
    let mut t = 0;
    let mut run = |steps: &mut Vec<Step>, add_it: bool, items: &[(Stage, Piece)], mins: Vec<u32>| {
        for ((stage, piece), minutes) in items.iter().zip(mins) {
            steps.push(Step { add: add_it, stage: *stage, piece: piece.clone(), start: t, minutes });
            t += minutes;
        }
    };
    run(&mut steps, true, &up, durations(to, &up));
    run(&mut steps, false, &rem, durations(from, &rem));
    run(&mut steps, true, &add, durations(to, &add));
    run(&mut steps, false, &down, durations(to, &down));

    let money = if *to == Build::default() { -refund(from) } else { (cost(to).price - cost(from).price).max(0) };
    Plan { steps, minutes: t, money }
}

/// What is on the plot at a work-minute. A box appears or goes when its step is done, never half way.
pub fn scene_at(plot: &Plot, plan: &Plan, minute: u32) -> Scene {
    let mut standing: Vec<Piece> = Vec::new();
    for s in &plan.steps {
        if s.start + s.minutes > minute {
            break;
        }
        if s.add {
            standing.push(s.piece.clone());
        } else if let Some(i) = standing.iter().position(|p| *p == s.piece) {
            standing.remove(i);
        }
    }
    let working = minute < plan.minutes;
    let stage = plan.steps.iter().find(|s| s.start <= minute && minute < s.start + s.minutes).map(|s| s.stage);
    let mut machines = Vec::new();
    let mut workers = Vec::new();
    if working {
        machines.push(van(plot));
        machines.extend(mixer(plot));
        machines.extend(bricks(plot));
        if matches!(stage, Some(Stage::Storey(_)) | Some(Stage::Stairs(_)) | Some(Stage::Roof)) {
            machines.extend(crane(plot));
        }
    }
    if let Some(stage) = stage {
        for i in 0..stage.workers() {
            let activity = if i == 0 { stage.text() } else { SUPPORT[(i - 1) % SUPPORT.len()] };
            workers.push(Worker { at: spot(plot, i), activity });
        }
    }
    Scene { standing, machines, workers, stage, clock: working.then(|| clock(minute)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plots::PLOTS;
    use crate::shape::front_v;
    use crate::shells::{Shell, Walls, allowed};

    fn plot(id: &str) -> Plot {
        *PLOTS.iter().find(|p| p.id == id).unwrap()
    }

    /// A build with most things in it: a medium shell, a floor, two garages, a workshop, a shop with a store room, a stone wall.
    fn full() -> Build {
        Build {
            shell: Some(Shell::M),
            floors: 1,
            garages: 2,
            workshop: true,
            walls: Walls { left: true, right: false, back: false },
            roof: Some(Roof::Pitched),
            fitting: Some(Use::Shop),
            store: true,
            ..Build::default()
        }
    }

    fn covers(p: &Part, u: f32, v: f32) -> bool {
        u >= p.min[0] && u <= p.max[0] && v >= p.min[2] && v <= p.max[2]
    }

    #[test]
    fn a_build_goes_up_one_box_at_a_time_and_ends_as_it_is_drawn() {
        let p = plot("cellar-street");
        let to = full();
        assert!(allowed(&p, &to));
        let work = plan(&p, &Build::default(), &to);
        let mut standing: Vec<Piece> = Vec::new();
        for s in &work.steps {
            assert!(s.minutes >= 1);
            if s.add {
                assert!(!standing.contains(&s.piece), "a box goes up once");
                standing.push(s.piece.clone());
            } else {
                let i = standing.iter().position(|x| *x == s.piece).expect("only what stands comes down");
                standing.remove(i);
            }
        }
        let want = shape(&p, &to).pieces;
        assert_eq!(standing.len(), want.len());
        assert!(want.iter().all(|w| standing.contains(w)));
    }

    #[test]
    fn a_job_takes_the_module_hours_plus_the_fence_and_its_clearing() {
        let p = plot("cellar-street");
        let to = full();
        let work = plan(&p, &Build::default(), &to);
        // The fence and its clearing, the house's hours, and the garden made last.
        assert_eq!(work.minutes, (cost(&to).hours + 2) * 60 + Stage::Garden.minutes(&to));
        assert_eq!(work.money, cost(&to).price);
    }

    #[test]
    fn work_only_runs_between_seven_and_six() {
        let p = plot("cellar-street");
        let work = plan(&p, &Build::default(), &full());
        for m in 0..work.minutes {
            let c = clock(m);
            assert!((START_HOUR..START_HOUR + WORK_HOURS).contains(&c.hour), "minute {m} is at {c:?}");
            assert!(c.minute < 60);
        }
        assert_eq!(clock(DAY_MINUTES).day, 1);
        assert_eq!(clock(DAY_MINUTES).hour, START_HOUR);
    }

    #[test]
    fn two_to_four_workers_stand_on_open_ground_and_the_van_waits_at_the_kerb() {
        let p = plot("cellar-street");
        let work = plan(&p, &Build::default(), &full());
        for s in &work.steps {
            let sc = scene_at(&p, &work, s.start + s.minutes / 2);
            let stage = sc.stage.expect("a step is under way");
            assert!((2..=4).contains(&sc.workers.len()), "{stage:?} has {} workers", sc.workers.len());
            assert_eq!(sc.workers.len(), stage.workers());
            for w in &sc.workers {
                assert!(w.at[0].abs() < DRIVE_HALF, "a worker stands on the driveway strip");
                assert!(w.at[1] >= -p.deep / 2.0 && w.at[1] < front_v(&p));
                assert!(
                    !sc.standing.iter().any(|pc| pc.part.role.blocks() && covers(&pc.part, w.at[0], w.at[1])),
                    "a worker is not in a box"
                );
            }
            assert!(sc.machines.iter().any(|m| m.max[0] < -DRIVE_HALF && m.role == Role::Machine), "the van is parked beside the driveway");
            // The crane is up only while lifting; the van and the crew's mixer and bricks stand on the plot all day.
            let crane_up = sc.machines.iter().any(|m| m.colour == CRANE_C);
            assert_eq!(
                crane_up,
                matches!(stage, Stage::Storey(_) | Stage::Stairs(_) | Stage::Roof),
                "the crane is up only while lifting: {stage:?}"
            );
        }
    }

    #[test]
    fn the_van_and_the_workers_leave_when_the_work_is_done() {
        let p = plot("cellar-street");
        let work = plan(&p, &Build::default(), &full());
        let end = scene_at(&p, &work, work.minutes);
        assert!(end.machines.is_empty() && end.workers.is_empty() && end.clock.is_none() && end.stage.is_none());
    }

    #[test]
    fn a_roof_comes_off_before_a_floor_is_added_under_it() {
        let p = plot("cellar-street");
        let from = Build { shell: Some(Shell::S), roof: Some(Roof::Flat), ..Build::default() };
        let to = Build { floors: 1, ..from.clone() };
        assert!(allowed(&p, &to));
        let work = plan(&p, &from, &to);
        let first_add = work.steps.iter().position(|s| s.add && s.stage != Stage::Hoarding).expect("something goes up");
        let last_removal = work.steps.iter().rposition(|s| !s.add && s.stage != Stage::Clear).expect("something comes down");
        assert!(last_removal < first_add, "everything that comes down is down before the new work starts");
        let roof_off = work.steps.iter().position(|s| !s.add && s.stage == Stage::Roof).expect("the roof comes off");
        let storey_up = work.steps.iter().position(|s| s.add && s.stage == Stage::Storey(1)).expect("the floor goes up");
        assert!(roof_off < storey_up);
    }

    #[test]
    fn demolition_takes_the_top_first_and_pays_back_forty_per_cent_less_the_fee() {
        let p = plot("cellar-street");
        let from = full();
        let work = plan(&p, &from, &Build::default());
        let built_down: Vec<Stage> = work.steps.iter().filter(|s| !s.add && s.stage != Stage::Clear).map(|s| s.stage).collect();
        assert_eq!(built_down.first(), Some(&Stage::Garden), "the garden, built last, comes down first");
        let rooms_first = built_down.iter().find(|s| **s != Stage::Garden);
        assert_eq!(rooms_first, Some(&Stage::Fittings), "then the rooms");
        assert_eq!(built_down.last(), Some(&Stage::Ground), "the ground goes last");
        let roof_off = work.steps.iter().position(|s| !s.add && s.stage == Stage::Roof).unwrap();
        let storey_off = work.steps.iter().position(|s| !s.add && s.stage == Stage::Storey(1)).unwrap();
        assert!(roof_off < storey_off);
        assert_eq!(work.money, -refund(&from));
        assert!(refund(&from) > 0);
        assert!(scene_at(&p, &work, work.minutes).standing.is_empty());
    }

    #[test]
    fn nothing_to_nothing_is_no_work() {
        let p = plot("cellar-street");
        let work = plan(&p, &full(), &full());
        assert!(work.steps.is_empty());
        assert_eq!(work.minutes, 0);
        assert_eq!(work.money, 0);
    }

    #[test]
    fn every_allowed_build_on_every_plot_ends_as_it_is_drawn() {
        for p in PLOTS.iter() {
            for shell in Shell::ALL {
                for floors in 0..=1 {
                    for roof in [Roof::Flat, Roof::Pitched] {
                        let to = Build { shell: Some(shell), floors, roof: Some(roof), ..Build::default() };
                        if !allowed(p, &to) {
                            continue;
                        }
                        let work = plan(p, &Build::default(), &to);
                        let end = scene_at(p, &work, work.minutes).standing;
                        let want = shape(p, &to).pieces;
                        assert_eq!(end.len(), want.len(), "{} {shell:?} floors {floors} {roof:?}", p.id);
                        assert!(want.iter().all(|w| end.contains(w)));
                    }
                }
            }
        }
    }

    #[test]
    fn the_hoarding_is_low_open_above_and_has_a_gate() {
        let p = plot("cellar-street");
        let fence = hoarding(&p);
        let boards: Vec<&Part> = fence.iter().map(|x| &x.part).filter(|x| x.role == Role::Hoarding).collect();
        assert!(!boards.is_empty());
        assert!(boards.iter().all(|b| b.max[1] <= HOARD_HIGH + 1e-4), "boards must stay below the head");
        // Nothing solid crosses the driveway gap, so somebody on the plot can walk out.
        let (hd, gap) = (p.deep / 2.0, DRIVE_HALF);
        let blocks_gate = boards.iter().any(|b| b.min[0] < gap && b.max[0] > -gap && b.min[2] < -hd + 0.5);
        assert!(!blocks_gate, "a board stands across the gate");
        // The gate has its header beam and posts at both sides.
        let posts = fence.iter().filter(|x| x.part.colour == POST_C).count();
        assert!(posts >= 6, "posts: {posts}");
    }

    #[test]
    fn the_crew_has_a_mixer_and_bricks_while_it_works() {
        let p = plot("cellar-street");
        let plan = plan(&p, &Build::default(), &full());
        let working = scene_at(&p, &plan, 0);
        assert!(working.machines.iter().any(|m| m.colour == MIXER_C));
        assert!(working.machines.iter().any(|m| m.colour == BRICK_C));
        let done = scene_at(&p, &plan, plan.minutes + 1);
        assert!(!done.machines.iter().any(|m| m.colour == MIXER_C));
    }
}
