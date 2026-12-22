# Vehicles

Everything in this folder is made by our own script from numbers: `node crates/oc-vehicles/tools/make-vehicles.mjs`.
No outside mesh, texture or photo is used. Licence: MIT, like the code.

| File | What it is |
|---|---|
| `police_saloon` | Patrol saloon in our own navy and white with a band of checks. No real force, badge or insignia. |
| `city_taxi` | Yellow taxi on the same hull. |
| `ambulance_van` | Van cab with a box body, orange band, no emblem. |
| `fire_engine` | Fire engine with lockers and a ladder. |
| `dray_box` | Small box truck; the cab takes the body paint. |
| `city_bus` | Low-floor city bus in cream and body paint, from `node crates/oc-transit/tools/make-transit.mjs`. No real operator. |
| `tow_truck` | Truck with a deck and a crane; the cab takes the body paint. |
| `basalt_roadster`, `pip_commuter` | The two motorbikes, sized from `crates/oc-vehicles/src/bikes.rs`. |

Names, makes and liveries are invented. Cars have the format `opencity-bevy.car.v1` of `assets/cars`; bikes have
`opencity-bevy.bike.v1` (`body`, `front` turned about `steer`, and two `wheels` about their own axle).
