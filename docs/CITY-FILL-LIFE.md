# People and cars on the filled lots

The parks, courts and car parks of [CITY-FILL.md](CITY-FILL.md) are used by the people and cars the city has anyway. No cap goes up.

## The plan, and what it builds on

| What | What is there already | What is new |
| --- | --- | --- |
| Walks through parks and woods, sitting on benches | The crowd of `oc-people` walks a net of lines; how many there are depends on the district and the hour, not on the length of the net. It sits down on any bench within 4 m of a line, and the benches of the parks are in its list. Dogs on a lead use the same lines. | `oc_city::fill` tells the paths of its parks, and `Streets::read` ties them to the nearest pavement. |
| Games on the courts by day | The places of `oc-citylife`: a cap for all of them together, the nearest first, passers-by join in, rain empties them. Its beach volleyball follows from the time alone. | The courts near the player as places, with a tennis rally, shots at the hoop and a kick-about told by the time in the same way. |
| Cars turn into the car parks and out | The traffic of `oc-traffic`: a car that its driver left stays until nobody looks, and at most six of them. The parked cars of `oc-economy` keep 4.5 m from any car that stands. | A car on the way past turns right into the car park, takes a free bay, and its driver walks off. Another comes out of a bay that nobody sees and joins the lane. |

26 of the 37 car parks have a lane at their mouth, all of them on the right hand, so nobody crosses the oncoming traffic. The others lie
behind houses or yards and keep only their parked cars.
