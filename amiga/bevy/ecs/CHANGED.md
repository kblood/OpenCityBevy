# What is changed here

This is `bevy_ecs` 0.20.1 as published (MIT or Apache-2.0, see the two licence files), without its examples and its
packages for tests. `amiga/Cargo.toml` puts it in the place of the published one for the Amiga alone; the game on a PC uses Bevy's own.

Why: the game has about a thousand systems in `Update`. Before the first turn Bevy works out which of them must run before which,
and writes every pair down, several times over: 180 MB for a moment and 42 MB for good, on a machine with 256 MB.

| File | Change |
|---|---|
| `src/schedule/graph/dag.rs` | `DagAnalysis` holds one bit for each pair of nodes. The pairs are read from the bits when somebody asks. |
| `src/schedule/graph/mod.rs` | `index` and `row_col` had no more use. |
| `src/schedule/schedule.rs` | Reads the bits. Systems that get in each other's way are only listed if the schedule wants to be told of them. |
| `src/schedule/schedule.rs`, `src/schedule/config.rs` | `schedule::leave_out` keeps systems out of every schedule by name, for things a slow machine does without. A tuple with nothing left in it is as good as not there, and a chain around it stays a chain. |
| `src/schedule/config.rs`, `Cargo.toml` | With the feature `slim` the systems of eleven crates of the game are not in the program at all. The compiler works that out from their names, so nothing refers to their code any more. |
| `src/schedule/executor/single_threaded.rs` | Works out once which sets with conditions a system is in, instead of going through the bits of all 900 sets for every system, and looks for put off work only in systems that can have any. |
| `src/schedule/slow.rs`, `src/schedule/mod.rs`, `src/schedule/executor/single_threaded.rs` | New: notes which systems were running, and which files were opened, while a round took very long. With `--times` of the program it times every system. |
| `src/system/watched.rs` | New: systems that take only resources and messages are left out while none of these changed. |
| `src/system/idle.rs` | New: rules about somebody who is not there, by a list the program hands in, are left out while that is so. |
| `src/message/message_writer.rs` | `write_batch` with an empty batch does not mark the messages as changed. |
| `src/system/plan.rs`, `src/system/function_system.rs`, `src/system/system_param.rs`, `src/message/*.rs`, `../ecs-macros` | The parameters of all systems are collected by one piece of code that follows a list. In Bevy every system has a copy of its own of that, a third of all code that runs in a round. `Res`, `ResMut` and `Query` got a fixed order of their fields for it. The macro `SystemParam` writes the two functions `plan` and `watch` too, and is otherwise as published. |
| `src/query/state.rs`, `src/system/plan.rs`, `src/query/fetch.rs` | When something with a new set of components turns up, one piece of code looks for all queries whether it is for them. In Bevy each query has a copy of its own, and all of those run in the same round. |
| `src/schedule/node.rs` | Goes through the pairs instead of a list of them. |
| `src/archetype.rs` | `Edges` lists only the bundles that were put on or taken off that archetype, sorted. It was an array over all bundles in each of 880 archetypes. |
| `src/storage/sparse_set.rs` | `SparseSet` keeps places in two bytes, so it holds at most 65,535 values. Each table and each archetype has one place for every component there is. |

The order in which the systems run is the same as Bevy's. On 400 random graphs both give the same order, the same reduced graph
with its edges in the same order, and the same connected and unconnected pairs.
