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

## The walks

`oc_city::fill::walks` gives the paths of the parks, woods and gardens and the lanes of the car parks that have a way in. `tie` in
`oc-people` joins each mouth to the nearest pavement it reaches in a straight line without a road, a fence or a tree between; a path that
reaches none is left out. 29 of the 40 parks, woods and gardens and 25 of the 29 car parks with a lane are joined. The others lie
behind houses.

## The games

`oc_citylife::games` holds three plays that follow from the time alone: a tennis rally between two, shots at the hoop with somebody who
fetches the ball, and four who pass a football round. `places::courts` makes a place of each of the 24 courts, open from between 8:30
and 10:30 until between 17:00 and 19:30. They share the cap of the city life with all its other places, the nearest first. Those who come
in their own clothes are passers-by who join in. Rain, shots and the evening empty a court; everybody goes out by the door in the fence
and is then one of the crowd again. All are adults.

What it looks like: `scripts/play/city-fill-life.txt`.
