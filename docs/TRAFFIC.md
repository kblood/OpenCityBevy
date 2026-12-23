# How the traffic flows: what was measured

These figures come from throw-away branches that only measured and were never joined. The branches are gone; what they found is here.
Each comparison ran inside the same job or on the same machine, before and after. Between two builds the rounds differ, so small
differences mean nothing.

## 24 seeds of two minutes with the bot

| | sign posts as they were | posts behind the kerb |
|---|--:|--:|
| Seeds that pass | 19 | 24 |
| Seeds with a car in a wall | 5 | 0 |
| Mean speed, m/s | 4.38 | 4.25 |
| Standing still, share of checks | 33.3 % | 34.4 % |
| Cars that stood a minute | 31 | 20 |
| Longest standstill | 91 s | 109 s |

| | before `traffic-3` | with it | with `traffic-4`, joined |
|---|--:|--:|--:|
| Mean speed, m/s | 4.19 | 4.50 | 4.51 |
| Standing still, share of time | 35.7 % | 30.4 % | 29.8 % |
| At red lights and in their queues | not recorded | not recorded | 10.4 % |
| Longest standstill | 84 s | 66 s | 94 s, 69 s without red lights |
| Cars that stood a minute | 30 | 4 | 8 |
| Crashes | 804 | 691 | 779 |
| Traffic, ms per frame, average / p95 | 2.15 / 2.86 | 1.98 / 2.65 | 2.00 / 2.65 |

691 and 779 crashes are not a real difference: +3.7 ± 5.9 for each seed, and one seed alone went from 17 to 123. With 24 seeds only a
change of about 40 % would show. A run like these was prepared for `traffic-5` and never started.

## Finding the nearest lane

120 seconds with the bot on one thread, ms per frame. The search in squares of 40 m gave the same answer to all of 1.06 million questions.

| | seed 1, every lane | in squares | seed 2, every lane | in squares |
|---|--:|--:|--:|--:|
| `Graph::nearest` | 0.099 | 0.010 | 0.083 | 0.009 |
| Traffic | 0.18 | 0.09 | 0.155 | 0.08 |
| Whole frame | 1.35 | 1.24 | 1.28 | 1.19 |

## Cars that stand for no visible reason

Seven rounds of 180 seconds at the places where the cars of earlier builds got stuck. No visible reason means: no red light, no queue at
one, nothing else that anybody would see. Each step is a measurement of its own with its own "before".

| | before | after |
|---|--:|--:|
| Cars over 30 s, `traffic-jams-2` half way | 49 | 15 |
| Cars over 30 s, `traffic-jams-2` at its end | 51 | 24 |
| Cars over 30 s, first part of `traffic-jams-3` | 54 | 13 |
| Cars over 30 s, `traffic-jams-3` but for its last repair | 54 | 4 |
| Standing for no reason, share of time, the same build | 18.7 % | 8.4 % |
| Traffic, ms per frame, average, the same build | 0.385 | 0.371 |
| Traffic, ms per frame, mean of the rounds' p95, the same build | 0.698 | 0.532 |

The four that were left: two bicycles behind each other at a parked car, repaired afterwards and not measured again; one car that waited
32.5 s for a gap past a police car; one behind a police car that crept in its queue.

## Cars of the missions at the lights

The cab the phone calls, whoever brings the player's car, the fire truck on its way home and every mission car whose job is over stop at
red, wait for the arrow where there is one, and do not go round a queue before a red light. So does a car that is followed and does not
know it: `"lawful": true` in the goal, as for the grey car of `exhibit-b` and Leopoldine's in `keys`. Through red go: cars that hunt the
player, all others the player chases, the fire truck on a call, and the rivals of a street race, whose street is closed. Core copies the
lines from `Street::stop_lines` to `oc_missions::wants::StopLines` in `src/join/stops.rs`.

No time limit of a mission depends on it: the goals with a followed car have none, and the rivals in `collect` goals drive boats. Such a
goal is lost by hitting that car at more than 7 m/s or falling far behind, not by standing close behind it at a red light.
At the longest a light stays red for about 50 seconds. The cab starts some 130 m away, with one light or two on its way.
