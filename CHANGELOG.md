# What changed in each version

The newest version stands first. Only what a player notices is listed; every single change is in the commit log
(`git log`), where each version begins with a commit called `Version 0.5.NN`. How the numbers work is in
[docs/ROADMAP.md](docs/ROADMAP.md).

## 0.5.91 · 2 January 2027

Playing together gets smoother, and the controller does more.

- **Everybody needs 0.5.91 to play together.** It cannot play with 0.5.90 or older.
- A friend who joins no longer brings a second set of cars, police and buses to your street. Their game clears its own street as it comes, and the traffic and passers-by are yours.
- Playing together, the others see the stretcher with its patient on it, and the fire hose with its water.
- Officers and medics who change hands go on their way: an officer goes back to the car and drives off, a medic drives home, and the one they were tending gets up. A police car that changes hands goes to the new keeper's police, with its officers.
- Playing together, the host's Season and Snow choices show greyed: the host decides while you play together, and your own choice comes back when you leave.
- Controller: the road under the wheels can be felt. Tarmac hums, flags and kerbs knock at each joint, grass sways, and planks knock harder, with the rhythm following the speed. Gravel, sand, rails and cobbles are not felt yet.
- Controller: the brake is firmer the faster the car goes, the accelerator a little heavier at top speed, and the wheels buzz lightly when they lock under hard braking or the handbrake at speed.
- Controller: Fine vibration in Settings adds finer shakes through the pad's own audio device. It is off by default.
- Controller: the pad goes quiet at once when the game is paused, loses focus, the player dies or the pad is unplugged, and when the player leaves the car.
- Controller: nearly everything can be played with a pad; tennis, the card table and the shops have not been tested with one yet. Hide a tip is X + B, and show the car's keys is X + Y. The last weapon in a car is reached through the weapon wheel.
- Known limit: the controller has been tested with a simulated pad only. Nothing has been felt on a real pad yet, fine vibration included.

## 0.5.90 · 2 January 2027

The year has seasons now, and friends see further when they play together.

- **Everybody needs 0.5.90 to play together.** It cannot play with 0.5.89 or older.
- Spring, summer, autumn and winter: in spring some trees blossom, in autumn they turn orange, and in winter they stand bare. Summer days are longer and winter days shorter. The beach is full in summer; in autumn and winter the towels, parasols and swimmers are gone and only the walkers remain.
- The Christmas lights go up in the shopping streets on the last three days of winter, with the bulbs lit after dark. Two Christmas trees stand on open walking places in town.
- A new game starts in spring. An old one keeps its day, so it may already be summer or winter in it.
- Settings has a Season choice: *Automatic* follows the calendar, or pick Spring, Summer, Autumn or Winter to keep one. It snows only in winter, and *Off* in Snow means no snow in any season.
- Playing together: people are seen 200 m away and cars 250 m away.
- Playing together: where you are within about 220 m of each other, one of you runs the people and cars for both, so that you see the same.
- Playing together: you are in the same season and weather as the host. Your own Season and Snow settings come back when you leave.
- Playing together: dog walks and shop visitors are not cleared away in front of a friend, and friends wear jackets of their own colour.
- Cost, honestly: alone, on Middle each picture takes about 0.6 ms longer (5.55 to 6.19 ms on the owner's PC) because of the extra people and cars further out. On High it is about 0.8 ms longer, and on Low there is no change. Two players send the host 27 to 28 kB/s instead of 23 to 27.

## 0.5.89 · 1 January 2027

What you asked for after playing: look up, shoot helicopters down, a menu for everything in a vehicle, and games that can be played with the mouse.

- To play together it is best that everybody has 0.5.89. It still lets 0.5.88 in, but that mix has not been tried.
- You can look up 80 degrees, on foot and in a car, so you can aim at a helicopter overhead.
- The police helicopter can be shot down: some seven rounds from a pistol, nine from a submachine gun, six from a rifle, or one rocket. The rocket steers towards it.
- Weapons that were dropped could be hidden under the one who dropped them. Now they turn in the air over the spot, where you see them.
- Officers and criminals drop their weapon when they are knocked out too, and officers who die drop theirs even if it was in the holster.
- *Tab* in a car, boat, aircraft or on a motorbike opens a ring with everything you can control: radio, lights, horn, sails and more, each with its key on it. Help shows the same.
- The radio says why it is quiet when the engine is off.
- The game of pairs is played with the mouse: you point at a card and click, and the camera stays still.
- Darts give points, and a dart over what is left no longer counts as one too many: it counts nothing and the turn goes on.
- Paintings on walls no longer flicker, and doors and other thin things on walls flicker less when seen at a slant.
- Cars keep their indicators on steadily while they change lanes.
- In a game with friends, a car that changes hands drives on at its speed.

## 0.5.88 · 31 December 2026

Playing together: what one of you sees, the other sees too.

- **Everybody needs 0.5.88.** It cannot play with 0.5.87. The game says which version each of you has.
- You see each other open the car door, climb in and shut it again.
- Flames and smoke on a burning car are the same for all of you, and so are dogs out for a walk. Soot is shared too, so far only tried on a black car.
- Shopkeepers and city buses with their passengers no longer vanish near a friend. When you go separate ways, each of you has as many people and cars around you as when you play alone.
- Known limit: when a friend is moved a long way at once, as when they come back to life at the hospital or take a taxi ride, some people and cars near you can vanish while you look at them. That is next.
- With a friend about 150 m away the host's game runs a little slower on Low, about 20 % in our measurements, and still above 60 pictures a second there.
- Not shared yet: boats, aircraft, horses and rooms.

## 0.5.87 · 31 December 2026

Playing together gets better, and two new people in Larkhaven.

- Playing together has now been tried between two computers, with each of them as the host.
- **Everybody needs 0.5.87.** It cannot play with 0.5.86. If the versions differ, the game now says which one each of you has.
- You see your friends in their own clothes and in their diving gear.
- People, traffic, parked cars, buses, boats, police and ambulances no longer vanish while a friend can still see them.
- Dents, broken windows and open doors on a car are the same for all of you.
- A guest sees their real ping, not 0. A key pressed several times fast, as when pulling a driver out of a car, counts fully on a friend's car too.
- *Ambrose Tulley* rents out deckchairs in Larkhaven. He has two errands, and in one of them you choose how it ends. Afterwards he gives you a lift in his van.
- *Agatha Crewe* has lost her tortoise, Mr Dunstable, and has had a letter from the council. She has two errands too, one of them with a choice. Afterwards you can sleep at her place until morning.
- Not shared yet: flames and soot on a friend's burning car. Now and then a passer-by still vanishes some way off.

## 0.5.86 · 30 December 2026

Play together: two to four friends in one city.

- *Play together* on the title page and the pause page. One opens their game, the others type its address and join. On the same network that is all; over the internet the host opens UDP port 47800 in the router, or you all use a network like Tailscale. Everybody needs the same version.
- Go where you like, also to different towns. You see each other in the street and on the map with your names, fight side by side, and drive or ride along in the same car.
- Everybody has their own money and their own stars, and can hand money to a friend. The host decides whether you share one purse and whether friends can hurt each other.
- The missions and the saved game are the host's. What a guest owns in their own game is not touched, and a guest who comes back finds their money again.
- This is the first version of it, tried with two games on one computer, not yet between two. Boats, aircraft, horses and rooms are not shared yet, and films are shown to the host only.

## 0.5.85 · 30 December 2026

The PS5 controller, and films in which people look at each other.

- The PS5 controller (DualSense) is supported over USB and Bluetooth. You feel the engine, the road, cars that pass close by, your own shots and crashes, and the triggers resist according to the weapon and the car. Other controllers get the same rumble without the triggers.
- Settings for it: *Controller feel* from 0 to 100 %, and the triggers *Off*, *Light* or *Full*. Not yet tried with a real controller in the hand: tell us how it feels.
- In the films people turn their heads to whoever speaks, and every picture of every film is checked for faces outside the picture and walls in the way.
- The ground work for cars and police on hills and bridges.

## 0.5.84 · 30 December 2026

Work, property and four stories in Larkhaven.

- Fixed: the game could not be saved in most of Larkhaven, neither by hand nor by itself. It said "Save failed".
- Four new missions: *Over the Bay*, *Harrow Row Run*, *Quiet Hands* and *Slack Water*.
- Work in Larkhaven: taxi, ambulance and fire engine, from the hospital and the streets there.
- Three races: Gannet Mile, Larkfield Sprint and Larkfield Scooter Dash.
- Three shops and three flats to buy in Larkhaven. What your businesses and tenants pay goes into your bank account each morning; nobody has to go round and collect it any more.
- Fifteen tin crickets are hidden across the bay, with a reward for whoever finds all fifty-five.
- The small events of the street happen in Larkhaven too.

## 0.5.83 · 29 December 2026

Larkhaven opens its doors.

- Harrow Row has seven places to go in: Tin Oven Pizza, the gun shop Breech & Bolt, Second Tide Pawn, Dry Dock Liquor, Harrow Savings Bank, Gannet Diner and Low Road Burger. There is a grocer in Saltmarket.
- Two filling stations with pumps and shops, and cash machines on the walls.
- A hospital and a police station. Whoever goes down or is arrested in Larkhaven wakes up in Larkhaven, and the ambulances and police cars there drive to their own.
- Flats and office towers with lifts to the roof, and names over more than a hundred doors.
- Fixed: somebody arrested on foot in Larkhaven could be led off towards the station in Port Wren, across the bay.

## 0.5.82 · 29 December 2026

Larkhaven, a second town across the bay.

- A ferry sails from the new pier at the end of the mole to Larkhaven, two minutes away over open water. It costs $12. No road leads there, but your own boat or a helicopter gets there too.
- Larkhaven has four quarters: Harrow Point, Saltmarket, Gannet Road and Larkfield. It has its own streets with names, traffic, people, parked cars and police, and it is on the map.
- The taxi shift works over there with fares of that town, and a cab you phone for goes to the ferry and to the four quarters.
- Out on the bay one sees farther, so the town grows out of the haze from halfway.
- There are no shops, missions or hospital in Larkhaven yet. Who is badly hurt there wakes up in Port Wren.
- A driver no longer stands in the street beside a car that has just come into the traffic. Cars were left empty there because of it, with a queue behind them.

## 0.5.81 · 29 December 2026

The city comes and goes with you.

- Only the part of the city that can be seen is on the graphics card. The rest is built beside the game before you get there, and let go of behind you. Nothing looks different.
- The game starts sooner, and needs about 300 MB less of the graphics card's memory.
- It is the ground for a second town across the bay.

## 0.5.80 · 29 December 2026

Customers in the shops, and the order to lie down.

- One to three customers walk about in the shops near you while they are open. They go from shelf to shelf and take a thing down now and then.
- A gun, a shot or a robbery frightens them: hands go up, some cower and some run for the door. Leave them alone for long, and somebody phones the police.
- With a gun in your hand, E orders everybody in the room down on the floor, the guard too. They stay down for a while, and longer as long as you or your friend aims at them.
- A blow meets the one it was meant for. Before, whoever stood a little nearer got it, such as the friend you were protecting.
- Whoever threatens the friend you protect strikes once and then waits, as was always meant. Two blows at once left you no time to step in.
- After you have been knocked down, you have a moment on your feet before the next blow comes.
- A helicopter has to stand on the ground before a delivery counts. "Set it down." says so.
- Somebody who flees by car no longer gets away at the end of the way while you are right behind.
- Cars that had come to stand beside their lane find back into it.
- For testers: every one of the 25 side stories now has a script that plays it from the first ring to the pay.
- For testers: the script that plays the whole story counts a mission won that runs straight on into the next, and gets into the car of the mission and not into another of the same make.

## 0.5.79 · 28 December 2026

Lights and an anchor for the boats.

- Every boat has its lanterns: red to port, green to starboard, white over the stern and a lamp in the bow that lights the water ahead. They come on by themselves in the dark, and L puts them out.
- The brake drops the anchor once the boat lies still, with a splash and a chain at the bow. It comes up as soon as you sail on.
- The list of keys at the wheel of a boat names the anchor.
- For testers: one script plays all 32 main missions in a single game, tries a lost one again and tells how each went.

## 0.5.78 · 28 December 2026

Two new friends, and houses that look lived in.

- Sami opens locks. Point out a parked car or a shut shop, and Sami walks over, takes out the picks and opens it while you keep watch. Sami stops when an officer looks that way, and takes care of the alarm of a car.
- Jo drives like the devil: faster than the others when you are in a hurry, and far harder to catch when drawing the police off.
- A friend at the wheel brakes for cars that come from the side at a crossing.
- The blocks of flats have balconies with flowers and washing, shutters, small awnings and cooling units. Every house has its own style.
- The way to a mark leads through shut doors now, and guards and officers find their way through them too.
- A police car that is stuck in the traffic is left behind, and its crew goes on foot.
- Rivals of the story arrive by road.

## 0.5.77 · 28 December 2026

Nobody is safe on the fifth floor.

- The police take the lift. They see from its lamps where you went, fill the cabin and come after you to the fifth floor or the roof, while others watch the street. When it is over they ride down again.
- Seven flats on the fifth floors downtown are lived in now. Pick the lock of number 51 or kick the door in, and search the drawers, the bed and the wardrobe.
- Whoever lives there comes home up the lift and in at the door, and phones the police when they find you. In the evening they sit before the television.
- People on the pavement walk round the open doors and the open boot of a parked car.

## 0.5.76 · 28 December 2026

A day out with a friend.

- Play against your friend: tennis, pool, darts, basketball, golf, the mugs at the fair and the table games. They walk over, take their turns and keep their own score.
- Ride the big wheel together, side by side. The wheel now stops while people climb in and out, and everybody steps in and down instead of jumping there.
- A cab waits until your friend has got in too, and you both get out at the other end.
- Eat at a counter and your friend has the same.
- "Any rounds to spare?" Once a day your friend hands you some for the gun you hold.
- With a friend beside you there is room for six more fish.
- A friend who gets stuck far away finds their way back to you.

## 0.5.75 · 28 December 2026

Two for one job.

- Rob a shop together. Your friend keeps a gun on the keeper, who then phones nobody and reaches for nothing, while you see to the till and the safe.
- Share what you took. "Split the money" on the phone gives your friend half. Send them home without it and they stay away until you have paid.
- "Draw them off" when the police are after you: your friend takes a car and drives away with the horn on, and the search goes with them. They may be caught. Then you can bail them out.
- A friend carries some of the loot: four more things than you can carry alone.
- Sit down on a bench or a chair and your friend sits down beside you. Time together makes you closer.
- Friends come out on the pontoons and the jetty and get into your boat. They ride on motorcycles and in small planes too.
- A close friend shoots, drives and keeps watch better, and gets away from the police more often.

## 0.5.74 · 28 December 2026

More to do with a friend.

- Let your friend drive. Choose "You drive" on the phone: they take the wheel and you ride along. They drive to your marker on the map, or just round the city without one. E has them stop at the kerb and drive on again. "Let me drive" gives you the wheel back.
- Have them wait at the wheel, and ring "Pick me up" when you need them. They come to the street nearest to you, sound the horn and call you over. A car on your map shows where they are.
- When there is no seat for them, on a bicycle for instance, they take a parked car and drive after you.
- Point somebody out: aim at them and press E. Your friend goes for them, but not for people who did nothing or who gave up, and for the police only when they are after you already or your friend trusts you well.
- Your friend takes cover behind a car in a gunfight, comes up to shoot, and shoots out of the window when you drive. "Hold your fire" makes them stop.

## 0.5.73 · 28 December 2026

People remember you.

- The driver whose car you got going may stop when you stand there with a wreck, and drive you to a workshop.
- Whoever lost a race against you at the lights may ask for another one, and knows your quick way now.
- A fare may forget a bag in your taxi. Ring them and bring it back, or keep it and meet its owner again.
- Used cars have a past. Read the short list of damage, take one for a trial drive, and choose between a cheap car with a bent frame, which pulls to one side, and a dearer one that runs straight. The bonnet card shows a bent frame.
- A new errand for Juno, The Last Metres: swim beside Mr Pim to the ninth buoy, make no waves, and give him a hand only if he asks.
- The car radio tells what a witness saw of you. Change what they saw, and the description no longer fits.
- Drive a stranded musician to the ferry, fast with the risk of dents or slowly round. If you miss it, look for another skipper.

## 0.5.72 · 28 December 2026

- Lifts. Call one with E in the entrance hall of the flats and the office towers, step in, and choose a floor. Your friend steps in with you, or comes up after you.
- The flat at Alder Apartments is on the fifth floor now, with a landing, a view, and its own front door. You buy it at the door in the street as before.
- Knock at the neighbours' doors. Somebody may answer, but nobody opens.
- The roofs of those houses and towers can be reached by lift, and one can walk about up there.

## 0.5.71 · 28 December 2026

- A friend can come along. Ring Max, Robin or Kim under Friends on your phone. They walk up to you, follow you indoors, take a free seat in whatever you drive, fight back when somebody attacks the two of you, and keep a look-out while you work at a lock. Look at them and press E, or use the phone, to have them wait, come along or go home. When they are down you can help them up.
- Shops are locked outside their opening hours, and the door says when they open. Pick the lock quietly, or break the glass and wake the alarm. What is left in the till is less than by day. Whoever is inside at closing time can always get out.
- At four stars the police set up roadblocks again and again, two at a time, one of them on your other way out.
- At five stars the army comes much sooner: soldiers in lorries, a second helicopter, roadblocks, tanks and an armoured car.

## 0.5.70 · 28 December 2026

- The shops, flats, towers and homes have real front doors. Glass doors slide aside, others swing, for you and for everybody else, and they shut again. A shut door stops looks and bullets.
- Sit down with E on benches in the streets, the zoo and along the sea, and on the chairs, stools, booths and sofas indoors. Get up with E, with a jump, or by walking off. From a stool at the diner's counter you can order.
- In photo mode you choose how blurred the background is and what is sharp. Close pictures in the story sequences blur their background by themselves, but not on Low.

## 0.5.69 · 28 December 2026

- One can tell that a car is locked: you pull at the handle, it gives a clunk, and LOCKED stands there with the kind of lock. An open door says so too, and fewer are left open.
- One driver in four has locked themselves in. Break the window, or let them go.
- Breaking into a car is simple and takes longer: hold one key to work quietly with the right tool, or hold fire and let go to break the window. Let go to wait while somebody looks; what is done stays done. Starting it without a key works the same way.
- A flat bar wakes the alarm of a car that has one; picks do not, but one pick lasts for two cars only.
- People at a car being opened wonder more the longer they see you at it, and calm down when you stop.
- The small games of the hand are at the safes now: feel for three numbers on the dial, then draw five bolts in the order they are shown, at a calmer pace.
- Alleys, passages and corners that see little of the sky are darker. Strong light fades out softly and is no longer cut off.

## 0.5.68 · 28 December 2026

- Three more workshops: Plumb Line Motors, Second Gear Garage and Mudguard & Co. All four are marked on the map by their names.
- The workshops mix twelve new colours, from Vanilla to Violet: 24 in all.
- Your own van or box lorry can bear a name on its sides, up to twelve letters of your own.
- There is a locker on the deck of your own trawler, cruiser and every other boat one can walk about on. It holds the same as the boots of your cars, and a change of clothes.

## 0.5.67 · 28 December 2026

- Police boats haul whoever they caught out of the water and over the side, step by step.
- The lorries in the traffic carry the names of the city's shops, one shop to a colour. Paint one over, and the name is gone.
- What you work with is in your hands: the flat bar, the picks, the key reader, the cutters and the drill.
- Somebody who rings shows on the phone's screen, with their name and the key that answers.
- Boats bear only their own name; the old ones under it are gone, and no letters go missing at a distance.
- From behind a trawler or a cruiser you see over the wheelhouse and the nets.
- Street races: drive off during the count and you are called back to the line. The second time ends the race.
- A car alarm that has gone quiet is ready again while the car is still locked, and one that is hooting cannot be set off twice.
- The dealer calls the Vireo Coupé and the Tolvan Box Truck by the names on their doors.

## 0.5.66 · 28 December 2026

- A wall too high to climb is caught at the top of a jump: you hang by the hands, go aside along the edge, pull yourself up, or let go. Low walls are taken faster at a run.
- Whoever runs off a roof rolls on landing and gets hurt less.
- Into a saddle and down again, out of a plane, and over the side of a Hangline car: each is climbed and seen, for everybody.
- From one boat to another beside it you step over both sides and walk to the helm. A skipper whose boat is taken gets up, goes to the side and jumps in.
- The stretcher rolls out of the rear doors of the ambulance and down, the medics lift the patient over, and it goes in again the same way.

## 0.5.65 · 28 December 2026

- A mug along the long table, between the table games and the pool hall: push yours as near to the far edge as you dare. The card player pushes against you, and the first with three points wins and drinks.
- A courier's trip: the hut PARCELS beside the basketball court hands you a parcel for a shop. Carry it, or put it in the boot of a car, drive there, and hand it over at the counter before the time is up.

## 0.5.64 · 28 December 2026

- Play against somebody: the regular on the basketball court shoots by turns with you, and a golfer beside the greenkeeper's desk plays the six holes of the mini golf with you, stroke by stroke.
- Balls into crates, south of the mini golf: a lamp burns over one of five crates, and the ball must go into that one. You have 45 seconds.
- A swim round the lilies of the lake, against the clock: six marks, with bronze, silver and gold.
- A dive against the clock in the harbour: five red cases stand on the bed beside the pontoon with the diving gear. Touch them all and come up at the ring.

## 0.5.63 · 28 December 2026

- Three tables beside the arcade, and somebody to play against: four in a row and pairs for nothing, with $5 for the first win of the day in each, and the highest card for $5 where the winner takes $10. They play better the more you win.
- Follow the lights at the air-gun range: lamps light over the boards, and you hit the boards in the same order. It costs nothing, and all four rounds win $15 once a day.
- A driving yard on the open ground south of the city, with three things to do in a car: weave round cones and park in a bay, stop right before three lines, and go down a lane as slowly as you can. Clean runs pay $10 to $15 once a day, and the cones fall when you hit them.

## 0.5.62 · 28 December 2026

- A deep cleft in the bay with steep rock walls, and on its bed the Halcyon, a freighter 37 metres down. Take a suit and a lamp.
- The freighter has doors. Two are only stuck; the engine room is locked, and the key is on board. Behind them lie an arms crate, smuggled bales and the owners' gold, and the ship's log tells why she sank.
- A grotto in the wall of the cleft, with something old at its end.
- Bottles drift ashore now and then. The paper inside puts a cross on your map, and there is treasure under it.
- An echo sounder for your motor boats, sold on the board at the pontoons. It shows the depth, pings faster near a wreck or something lost, tells which way it lies, and puts wrecks you pass over on the map.
- Some finds show where the next wreck lies.
- Old wrecks groan, and a storm stirs up the bed so one sees less far.
- Three new games in the arcade beside Keeper's Light: Harbour Run, Rooftops and Fireflies. A go is $1, and a good score wins $5 once a day.
- Darts in the pool hall against its regular: 201 points down to nothing for $5, and the winner takes $10.
- Swimmers slide along steep rock instead of being lifted over it.

## 0.5.61 · 27 December 2026

- The fish buyer sells two better rods, worms and squid. Better rods throw further and hold stronger fish; bait brings them sooner, and the big ones like squid.
- Nine new kinds to catch, among them a swordfish out on the bay, a sturgeon at the end of the mole by night, and a golden trout in the lake at dawn. Each rare one has its place and its hours.
- What you catch hangs on the hook where you can look at it, and goes into a catch book with your heaviest of each kind. Whoever fills the book gets $2,000.
- Every day the buyer looks for one kind of fish and pays well for it.
- Lobster pots: set them from a pier or a boat, and haul them hours later. A buoy and a mark on the map show where they lie.
- The trawler has a net. Let it out on the bay, tow it slowly, haul it in, and sell what it brought.
- Fish can go into your fridge at home, and become meals.
- "Fishing" on the phone tells what bites now and where, what is wanted today, and how full your pots are.
- With the best rod a throw no longer ends on the far shore of the lake.

## 0.5.60 · 27 December 2026

- Diving gear hangs on a board by the harbour: fins, a lamp, a suit with a bottle, and a larger set with two bottles.
- Without a suit you can dive to 20 metres, with one to 45. The bottle holds air for two minutes, the two bottles for four.
- An old wooden ship lies in a trench 30 metres down. Whoever buys a suit gets it on their map. There is a chest in it, and old rum.
- Sharks hunt near the light only. Down by the ship they leave you alone.

## 0.5.59 · 27 December 2026

- Tennis: walk up to the court where two people play, and one of them makes room for you. To five points. Run to the ring, swing just
  before the ball is there, and look where it shall go. The first win of a day pays $15.
- A pool hall has opened by the arcade. Eight-ball against a rival for $10, and the winner takes $20. The rival gets better the more you
  win.
- You and the rival walk round the table to the ball, bend over the cue and strike; nobody is moved in sight.

## 0.5.58 · 27 December 2026

- Spun Gold, the jeweller, can be robbed: break the glass cases by day, or come at night for the safe in the staff room. A guard walks
  the floor.
- What you take there are things and not money. Three Rings Pawn buys them, and so the money only comes when you have got away.
- A stranger's home can be burgled. By day nobody is in until the owner comes home; in the evening they sit at the television. Look in
  the kitchen, under the mattress and in the wardrobe.
- Whoever finds you there is startled, and phones the police unless you see to it that they do not.

## 0.5.57 · 27 December 2026

- Wren Corner Market and Quay Credit Bank have a staff room with an alarm, a recorder for the cameras and a safe.
- Quiet way in: silence the alarm, wipe the recorder and open the safe by ear. Slant Motor Works also sells a drill and charges,
  which are quicker and louder.
- Loud way in: hold the keeper at gunpoint, take the bag, and order the safe opened. The keeper walks in front of you to the staff room
  and opens it.
- The bank has a guard, who comes to work, walks the floor and usually gives up when a gun is out, but not always.
- A camera that has seen you gives the police your picture, unless the recorder is wiped.
- The staff door swings, and falls shut behind whoever went through.

## 0.5.56 · 27 December 2026

- Parked cars are locked, from a plain lock to a coded one with alarm and tracker. The door shows what guards the car.
- Four ways in: break the window, a flat bar, lock picks or a key reader. Each is a small game of its own, and Slant Motor Works sells
  the tools. An engine without a key has to be started by hand.
- People who see you at a lock grow suspicious. A slip, a mask or a run makes it worse, and in the end they call the police.
- A tracker tells the police where the car is, but not who drives it. Take it out yourself, or have the workshop do it.
- Practice on different cars makes your hand steadier. A setting makes the small games easier, or leaves them out.
- A car that has not been started has no radio and no exhaust.

## 0.5.55 · 27 December 2026

- Goods stand on the shelves and are taken by hand: paid for, carried in your pocket, eaten or stolen.
- Twenty more shops are open, with OPEN signs and their names on the map.
- Weapons lie on the counter to be looked at before you buy.

## 0.5.54 · 27 December 2026

- Homes you can live in, with front doors to walk through.
- A hall with room for six cars.
- Parts for cars: boost, bumpers, bonnets, skirts, exhausts, lights and seats.

## 0.5.53 · 27 December 2026

- The phone looks like a phone: icons, contacts, messages, the time, and it is in your hand.
- Your own cars share a boot for weapons, rounds and vests. Bought weapons are kept after an arrest.
- A stolen car can be registered at the workshop.
- Boats have names you choose, number plates take your own text, and there are more paint schemes.
- A ring outside the searched area shows where the police may still spot you.

## 0.5.52 · 27 December 2026

- People get in and out of cars, boats and buses step by step instead of jumping into place.
- Car doors, bumpers, mirrors and windows break where they are hit, and can come off.
- The bonnet opens and shows what the car can do. The phone has a scanner for price, locks and alarm.
- Police take cover behind their open car doors from three stars on.
- On the four big boats you can walk about the deck and go to the helm.
- The last four vehicles you took wait where you left them.
- Engine and tyres can be mended beside a petrol pump. Shops take the rest from your account when the cash does not reach.
- The dead drop the weapon they held.

## 0.5.51 · 26 December 2026

- Fewer long stops in the picture on some Windows PCs, and less work for the graphics card.
- Police cars no longer block the street or the junction when they park.

## 0.5.50 · 25 December 2026

- A police car that backed off in the wrong lane gets back into its own.

## 0.5.49 · 25 December 2026

- Police notice that you drive a car that was parked.
- Cars that wait for each other in a junction sort it out faster.
- A car that the story lends you says GET IN, not STEAL.

## 0.5.48 · 25 December 2026

- Whoever is arrested near the station is walked in through its door.
- Police cars keep out of junctions and drive in their own lane.
- The cars that missions need stay until they are wanted.
- Drawing is quicker on slow machines.

## 0.5.47 · 25 December 2026

- A second try at a mission gives back your car and weapons as they were, and nothing twice.
- About half the work for the processor in crowded places.

## 0.5.46 · 25 December 2026

- Automatic picture quality, chosen from how fast your machine really is.
- Drivers come back to their cars, and an empty car in a lane is cleared sooner.
- The stretcher always has a medic, and the patient has their own face.

## 0.5.45 · 25 December 2026

- Menus and conversations take the row the mouse points at.
- A mission ends properly when you are arrested, and loading a game clears what belonged to the old one.
- Pilots can be seen in other people's aircraft.

## 0.5.44 · 24 December 2026

- Arrests run from the first word to the station: kneeling, handcuffs, a fine or a warning.
- Medics come to somebody who is hurt in handcuffs.

## 0.5.40 to 0.5.42 · 24 December 2026

- Drivers are seen behind the wheel in every kind of vehicle, and any of them can be stolen from every side.
- Motorcycles and bicycles are steered by their lean.
- Hints have a second line and stand clear of the dials.
- Late calls to the police open no second case about somebody who is already caught.

## 0.5.33 to 0.5.39 · 24 December 2026

- The browser version saves at once and says when it is stored.
- Signs in the wetland village, at the beach kiosk and on cash machines have letters and light up at night.
- E skips a line while somebody talks, and does nothing else then.
- Cats come to streets without garden walls.

## 0.5.28 to 0.5.32 · 23 December 2026

- The first builds with a version number, shown in a corner of the title page.
- The view from the driver's seat has a wheel, hands and instruments that move.
- The police helicopter has a searchlight.
- Everything can be played with a gamepad.
- Saving no longer stops the picture.
- Traffic gets past an ambulance that stands in its lane.
