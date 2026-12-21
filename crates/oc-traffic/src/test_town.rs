//! A small town for tests: three by three junctions, 150 m apart. The middle street along z has two lanes each way; the
//! middle has lights, its neighbours have lights, stop signs or give way, and the corners are bends.

use crate::graph::{Graph, Raw, RawJunction, RawLane, RawPoint, RawSpot, RawWalk, right_of};
use glam::Vec2;

const GAP: f32 = 150.0;
const LINE: f32 = 13.0;

pub fn grid() -> Graph {
    Graph::new(&raw()).expect("the test town is sound")
}

fn at(x: i32, z: i32) -> Vec2 {
    Vec2::new((x - 1) as f32, (z - 1) as f32) * GAP
}
fn arterial(x: i32, dz: i32) -> bool {
    x == 1 && dz != 0
}

pub fn raw() -> Raw {
    let mut raw = Raw::default();
    // (lane, from its junction, direction, start, end, index)
    let mut lanes: Vec<(String, (i32, i32), (i32, i32), Vec2, Vec2, usize)> = vec![];
    let ways = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    let inside = |x: i32, z: i32| (0..3).contains(&x) && (0..3).contains(&z);
    for x in 0..3 {
        for z in 0..3 {
            for (dx, dz) in ways {
                let to = (x + dx, z + dz);
                if !inside(to.0, to.1) {
                    continue;
                }
                let way = Vec2::new(dx as f32, dz as f32);
                let wide = arterial(x, dz);
                for index in 0..if wide { 2 } else { 1 } {
                    let side = if wide { 4.125 } else { 2.05 } + 3.35 * index as f32;
                    let (a, b) = (at(x, z) + way * LINE, at(to.0, to.1) - way * LINE);
                    let (a, b) = (a + right_of(way) * side, b + right_of(way) * side);
                    let id = format!("lane:{x},{z}>{},{}:{index}", to.0, to.1);
                    let link = format!("{},{}-{},{}", x.min(to.0), z.min(to.1), x.max(to.0), z.max(to.1));
                    raw.lanes.push(RawLane {
                        kind: "lane".into(),
                        from: format!("{id}:start"),
                        to: format!("{id}:end"),
                        path: vec![RawPoint::Pair(a.into()), RawPoint::Pair(b.into())],
                        speed_limit: if wide { 17.9 } else { 11.2 },
                        class: if wide { "arterial" } else { "local" }.into(),
                        link,
                        lane_index: index as i32,
                        id: id.clone(),
                        ..RawLane::default()
                    });
                    lanes.push((id, (x, z), (dx, dz), a, b, index));
                }
            }
        }
    }
    for x in 0..3 {
        for z in 0..3 {
            let mode = match (x, z) {
                (1, 1) | (1, 0) => "signal",
                (0, 1) => "stop",
                _ => "yield",
            };
            let ends = |l: &&(String, (i32, i32), (i32, i32), Vec2, Vec2, usize)| (l.1.0 + l.2.0, l.1.1 + l.2.1) == (x, z);
            let middle = at(x, z);
            raw.intersections.push(RawJunction {
                id: format!("j:{x},{z}"),
                x: middle.x,
                z: middle.y,
                incoming: lanes.iter().filter(ends).map(|l| l.0.clone()).collect(),
                mode: mode.into(),
            });
            for i in lanes.iter().filter(ends) {
                for o in lanes.iter().filter(|o| o.1 == (x, z)) {
                    let (d, e) = (Vec2::new(i.2.0 as f32, i.2.1 as f32), Vec2::new(o.2.0 as f32, o.2.1 as f32));
                    let most = |l: &(String, (i32, i32), (i32, i32), Vec2, Vec2, usize)| {
                        if arterial(l.1.0, l.2.1) { 1 } else { 0 }
                    };
                    let turn = match (d.dot(e) as i32, right_of(d).dot(e) as i32) {
                        (1, _) => "straight",
                        (0, 1) if i.5 == most(i) && o.5 == most(o) => "right",
                        (0, -1) if i.5 == 0 && o.5 == 0 => "left",
                        _ => continue,
                    };
                    let control = if d.x != 0.0 { [o.3.x, i.4.y] } else { [i.4.x, o.3.y] };
                    raw.lanes.push(RawLane {
                        id: format!("turn:{}:{}", i.0, o.0),
                        kind: "connector".into(),
                        from: format!("{}:end", i.0),
                        to: format!("{}:start", o.0),
                        turn: turn.into(),
                        lane_shift: i32::from(turn == "straight" && i.5 != o.5),
                        speed_limit: if turn == "straight" { 11.2 } else { 5.0 },
                        control: Some(control),
                        ..RawLane::default()
                    });
                }
            }
            if mode == "signal" {
                for (dx, dz) in ways.into_iter().filter(|w| inside(x + w.0, z + w.1)) {
                    let way = Vec2::new(dx as f32, dz as f32);
                    let name = format!("w:{x},{z}:{dx},{dz}");
                    for (end, side) in [("a", 12.0), ("b", -12.0)] {
                        let p = middle + way * 11.0 + right_of(way) * side;
                        raw.walk.nodes.push(RawSpot { id: format!("{name}{end}"), x: p.x, z: p.y });
                    }
                    raw.walk.edges.push(RawWalk {
                        kind: "crossing".into(),
                        junction: Some(format!("j:{x},{z}")),
                        controlled: true,
                        a: format!("{name}a"),
                        b: format!("{name}b"),
                    });
                }
            }
        }
    }
    raw
}
