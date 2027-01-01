# Murmelbahn Changelog

## 2027-01-01

- The menu has four entries: Build, Courses, Sets and Pieces. "Box" is now "set" everywhere
- Count your sets right in the list of sets. It finds a set by the number on its box and filters by PRO, POWER, SkyTrax and movies
- Action sets with their own base plates, such as Spider-Man and Death Star, stand next to the starter sets
- Collections: courses that belong together, such as the dragon tracks, with the way to the previous and next one on each course page. The course list can filter by them
- The home page says what to do when a course code is not found
- On low screens every filter of the course list can be reached

## 2026-12-31

- Every course page says in a few sentences what sets the course apart: size, rare pieces and what you need for it
- Course cards say in a few words how the simulation went, and a slow connection sees that the 3D view is loading
- After a finished build, "Build now" starts from the beginning again
- The pages of the straight rails say how far down each can go
- Courses that need PRO, POWER or SkyTrax pieces say so in the lists, and the course list can be filtered by PRO
- With your boxes counted, the course list starts with the courses you are closest to
- "Courses to start with" on the home page all fit one Starter-Set
- "Which box next?" lists small and large boxes apart, says how many pieces each has and leaves out advent calendars
- The home page shows a course whose marbles all finish, and pages load fewer files
- Printed building instructions read well in black and white: a large plan per step with new pieces outlined and
  numbered, their height on the piece, and columns and rows to find the cell. Parts have pictures and tick boxes,
  and every page has a number and the course code
- The course page on phones is less than half as long: building steps open in full screen,
  top view and parts list unfold when you tap them
- The same building steps everywhere, small ones of up to five pieces. In full screen every piece has a link to its page,
  and at the end there is something to celebrate
- Swaps are offered when at most six pieces are missing. With more there is hardly ever a way
- Courses that need PRO, POWER or SkyTrax pieces say so in the lists, and the course list can be filtered by PRO
- With your boxes counted, the course list starts with the courses you are closest to
- "Courses to start with" on the home page all fit one Starter-Set
- "Which box next?" lists small and large boxes apart, says how many pieces each has and leaves out advent calendars
- The home page shows a course whose marbles all finish, and pages load fewer files
- The table of all sets and pieces has a compact view: numbers only, shaded by how many there are, with at least
  30 sets and 30 pieces on a computer screen at once. A click marks a row or a column. Phones can switch
  from the list to this table
- Courses made for your boxes use double balconies when you own them: two pieces high up on one tower. They
  show in the top view, and the building steps say which pieces stand on them
- Rails in the 3D view meet the right piece where two pieces on one double balcony stand at different heights

## 2026-12-30

- One page for "What can I build?": count your boxes and see below what you can build, what is nearly possible,
  which box to get next, and have a new course made. Links to the old generator page still work
- [All sets and pieces in one table](https://murmelbahn.app/sets/table), with filters, a search for pieces,
  your own boxes added up and a CSV file. On phones it is a list of pieces that open to their sets
- "Save or share" next to your boxes: a link with your whole list, a QR code or a file.
  When the list has changed since you saved it, a line there tells you
- A course you are short of pieces for names the fewest boxes that make it buildable
- And it can look for swaps: which of the missing pieces you can replace with your own so that the marbles still
  go the same way, with your version in 3D and in the building steps
- With your boxes counted, every course in the list says how many pieces you are short
- On the plan, the height pieces and rail lengths lie above the marble routes, so they can be read
- The building steps open in full screen at the step you are on, and on phones the picture there is larger
- In the building steps, every part has a small picture and leads to its page
- The course cards on the Build page have the right height in Firefox on phones
- One search on every page for codes, courses, pieces and sets, by their English or German name
- The menu is shorter: Build, Courses, Boxes & pieces
- Links look like links everywhere, and a set in the list opens its page straight away
- The site has its own address: [murmelbahn.app](https://murmelbahn.app).
  Old links lead there and take your boxes and favourites along, and the API still answers at the old address
- New look, with a small picture for every set
- Every piece has its own 3D model, and levers, hammers, bridges, turntables and other moving parts follow the marbles
- Courses on several levels: a slider in the 3D view hides them from the top, and a marble you pick is followed while the pieces above it make way
- Every set has its own page with its pieces, article numbers, a link to the manual and what the box adds to yours
- Compare the pieces of two to four sets
- Checked the set contents against the official manuals
  - New: two Spider-Man sets, Ball Box, Magnetic Stick, Adapter-Set and the second editions of five action pieces
  - Corrected: Elevation, Race and GO Rotative, and marbles that are part of a weight no longer count as loose ones
- Generator
  - Builds with SkyTrax pieces ([#30](https://github.com/lfrancke/murmelbahn/issues/30))
  - Keeps ropes clear of other pieces, lets ziplines go down and starts no slide right after a fall
- Mark favourite courses, and find courses by their pieces or by how many you are missing
- Enter lost and extra pieces for your boxes ([#29](https://github.com/lfrancke/murmelbahn/issues/29))
- On phones, the main pages are in a bar at the bottom
- The marbles of a course are one line that opens
- Fixed: printing a very large course could take the whole site down for a moment
- The code and data have a [NOTICE](NOTICE) file with the attribution to pass on

## 2026-12-22

- Every piece has a page that explains it and shows it at work in 3D
- Pictures of all stored courses in the course list
- Full-screen build mode for a phone next to the table
- Copy your boxes to another device with a link or QR code, without an account
- German pages have their own addresses under `/de`
- Corrected the contents of seven boxes, added The Game: Switch and German names for 24 boxes
- The simulation knows the Splitter, Helix, Carousel and Dipper
- Generated courses have more slope and room for error

## 2026-12-08

- The generator places many more kinds of pieces

## 2026-12-06

- Building instructions to print, with a picture per step
- Generated courses are built on several levels, in five sizes, and you get up to three different suggestions
- The simulation knows the Turntable and the Volcano
- Removed the Tunnels Expansion set, which was a copy of Expansion Tunnel

## 2026-12-05

- See any course in 3D, with marbles running through it in our own simulation, which also says why a marble stops
- Building instructions step by step on the course page
- Generate new courses from your boxes
- A list of all stored courses with filters, and a statistics page
- "What can I build?" also shows courses you are only a few pieces short of
- The site is available in German
- API: the old endpoint for buildable courses is gone, `/api/courses/index` has the parts of all courses

## 2026-06-26

- New website, rendered on the server
- Added the missing GraviTrax sets
- SkyTrax pieces count when checking what you can build
- Light stackers are counted separately from ordinary ones
- Fixed the wall lengths, rail lengths and heights of SkyTrax courses, and errors on some of them

## 2026-06-13

- Support for the GraviTrax 2.8 "SkyTrax" update
  - SkyTrax courses (save format version 7) now parse
  - The bill of materials and GraviSheet output include the SkyTrax tiles and the connector piece
- GraviSheet output now matches the current "Tracks to Build" columns, including the 2025 Advent Calendar slope tiles and the Electric Cannon
- Courses using the 2023 Light Stones pieces (light stackers, light bases, releasers) no longer risk a crash, and the warning that they might not work has been removed
- The parser now tolerates unknown tile and enum values from future app updates instead of failing to read the whole course
- Updated to Rust edition 2024 and refreshed dependencies
- Still open (carried over from the entries below): the height-dependent
  calculations (rail lengths, stacker counts) for releasers, Space Tube and
  Vertical Cannon are still not verified, so piece counts for courses that use
  them may be off even though they no longer fail to load

## 2025-01-01

- Tracks from Gravitrax Autumn 2024 update should now be readable or at least not cause failures anymore
  - New tiles are not fully supported yet though (in height calculation etc.): Space Tube and Vertical Cannon
  - The same still goes for the "releasers" from Autumn of 2023
- GraviSheet output has been adjusted

## 2023-12-28

- Better support for the 2023 update, but it's probably not finished yet.
  I assume calculating heights/rails etc. with releasers won't yet work properly.
- Added Balance Starter Set
- Sets are now ordered alphabetically in the "Buildable" section
- Add a disclaimer at the top, including contact information
- Add docs for how to add a course

## 2023-11-02

- Initial support for the 2023 Gravitrax Update (Lightstones)

## 2023-05-01

- [#24](https://github.com/lfrancke/murmelbahn/issues/24): Show more details for buildable courses

## 2023-03-18

- [#17](https://github.com/lfrancke/murmelbahn/issues/17): The buildable courses now return a table with links to the app and other things instead of just a list

## 2023-02-21

- [#9](https://github.com/lfrancke/murmelbahn/issues/9): Store inventory in localStorage
- Return buildable courses ordered by creation date (in the database), this means that newly added courses will always appear at the end of the list

## 2023-02-15

- [#15](https://github.com/lfrancke/murmelbahn/issues/15): Fix Gravisheet output
- [#12](https://github.com/lfrancke/murmelbahn/issues/12): Support ZiplineAdded2019 courses
- [#14](https://github.com/lfrancke/murmelbahn/issues/14): Better guess the number of marbles needed
- [#8](https://github.com/lfrancke/murmelbahn/issues/8): Adds all remaining sets

## 2023-02-11

- Added Starter-Set Obstacle and Starter-Set Race
- Started changelog :)
