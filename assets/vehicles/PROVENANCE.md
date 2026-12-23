# Vehicles

Everything in this folder is made by our own script from numbers: `node crates/oc-vehicles/tools/make-vehicles.mjs`
(the ten later ones are in `more-vehicles.mjs` beside it).
No outside mesh, texture or photo is used. Licence: MIT, like the code.

| File | What it is |
|---|---|
| `police_saloon` | Patrol saloon in our own navy and white with a band of checks. No real force, badge or insignia. |
| `city_taxi` | Yellow taxi on the same hull. |
| `ambulance_van` | Van cab with a box body, orange band, no emblem. |
| `fire_engine` | Fire engine with lockers and a ladder. |
| `dray_box` | Small box truck; the cab takes the body paint. |
| `bobbin_city` | Small city car. |
| `harrow_pickup` | Pickup with an open bed. |
| `marlow_cabrio` | Open car without a roof. |
| `brannock_muscle` | Long bonnet, short tail, wide rear tyres. |
| `merrow_sedan` | Big sedan. |
| `tarn_offroad` | Off-roader with the spare wheel at the back. |
| `carter_van` | Delivery van whose load space is open at the back. |
| `sirel_sport` | Low sports car with the engine behind the seats. |
| `city_bus` | Low-floor city bus in cream and body paint, from `node crates/oc-transit/tools/make-transit.mjs`. No real operator. |
| `tow_truck` | Truck with a deck and a crane; the cab takes the body paint. |
| `burdock_tractor` | The farm's tractor with a harrow behind; the bonnet and the mudguards take the paint. |
| `tallow_city`, `tallow_sprint` | A town bicycle with a basket and a light racer, from `crates/oc-vehicles/tools/bicycles.mjs`, sized from the same file as the motorbikes. |
| `basalt_roadster`, `pip_commuter`, `wisp_scooter`, `drover_chopper` | The motorbikes, sized from `crates/oc-vehicles/src/bikes.rs`. |

Names, makes and liveries are invented. Cars have the format `opencity-bevy.car.v1` of `assets/cars`; bikes have
`opencity-bevy.bike.v1` (`body`, `front` turned about `steer`, and two `wheels` about their own axle; a bicycle also
has `cranks`: the cranks about their axle, the left and the right pedal about theirs, and the stand about its hinge).
