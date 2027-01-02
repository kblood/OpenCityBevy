# Hacking: what is missing before it leaves early()

Status at 2027-01-02, branch `lane/hacking-cars`. Done and tested: the phone's Hacking list and Shop rows fit the HUD at 720p and 1080p
(one shared rule, `oc_hud::pages::list_shown`, tested); reasons for greyed rows are short; a guest is refused every hack for now.

Still open, in the order to do them:

1. Open bonnet is not readable. At 10 m from the side, day and dusk, the opened bonnet is a dark shape at best. Check the bonnet panel
   angle in the car model and the camera distance for the look (5-6 m with the avatar clear of the car). The fault is the bonnet until
   a picture shows it open.
2. Stopped car framing. The avatar stands in the lower centre and covers the car at 6 m; at 10 m the car is small. Add a play-only
   camera offset (or a free look) so the car is centred and the avatar is to one side. Hide subtitles and city-talk lines in play
   pictures (`no calls` covers calls only).
3. Bobbin_city (no bonnet) stop is not verified. The bobbin play passed its steps, but its picture shows another car. Find out which
   car the row chooses and make the play name it by its full label.
4. Shop picture after the width fix is not retaken; the last one is from the build before the fix.
5. The car stop can miss its reach: the car drives on during the shopping and the phone, so the play waits too long. Stop the car when
   the player is near, or have the play keep the car in reach (a `near` that holds).
6. Co-op: the guest is refused every hack. The plan for a shared city (which hacks a guest may do and how the host sees them) is not
   written yet; it waits for the co-op lane's plan in docs/COOP.md.
7. Doors: the unlock frame is at night with the avatar over the car; retake it at day from the side.
8. Every play used here passes with 0 failed steps on its own; a full run of all hacking plays is not done.
