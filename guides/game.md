# Games about real events and real skills

The player learns what a place, a time or a skill was like by doing it. The game is true (checked facts, real places, real rules) and worth playing (a clear goal, real difficulty, results they can read). For one idea in a few minutes, make a lab: `eon guide lab`.

| Type | The player | Truth comes from |
|---|---|---|
| History | is present at a dated event | archives, dated photos, historians |
| Simulation | does a real activity under real rules | physics, the law, instructors, accident data |

## Rules

1. **Never assume how something looks.** Find real photos of the place, vehicle, uniform or sign first. Without one, mark it `photo needed` and do not build it.
2. **Every fact and rule has a source.** Keep a table: claim, link, date checked, and whether it is confirmed, estimated or disputed.
3. **Photos are for looking at** unless their licence allows more. Record the origin and terms of every file that ships.
4. **The rules of the world are data, not code:** speed limits, side of the road, dates, names. A new city is a new set of data and models.
5. **Test how it plays before making it beautiful.** Grey shapes are for tests only. Mark them in the code, and have a test stop an unfinished place from being published.
6. **Ask before** publishing, uploading or spending.

## Order of work

Stop for the user where it says so.

1. One page: who plays, what they learn, which day, where, what they do. For history, one exact date and hour.
2. Facts and photos: `eon guide game-look`.
3. The design, below. **Show the user.**
4. The engine with grey shapes, tests and robot players. **The user judges the feel.**
5. Models others have shared: `eon guide library`. The real look of one small area at noon, sunset and night, not the whole city. **Show the user.**
6. Voices, effects and music for that area. **The user picks the voices.**
7. One complete route or scene. **Show the user.**
8. Film clips where they earn their place, then more places, then the checks in `eon guide game-look`.

## Design

- **One sentence of learning:** "After playing, you know why beginners drift out of the lane."
- **A whole journey** with a start, a goal and an ending. A drive leaves home and comes home.
- **What does the player do every few seconds?** If the answer is "watches", make a film.
- **Difficulty comes from the real thing:** slow reactions, weight, blind spots, several things at once. Easier means more time and forgiveness, never false physics or facts.
- **A companion** speaks like a person there: short, about now. One warning before a mistake, one remark after it, then silence. Give every line a pause before it can come again.
- **A failure** ends the moment, says why, and restarts a few seconds earlier at a safe point.
- **The ending** shows what went well and two or three things to practise. For history, it shows what really happened and what the game invented.
- **Other people have their own business.** They follow the rules, react to the player and vary with the hour.
- Keys, touch and gamepad. Captions for every line. Pause at any time. Playable without sound, and with less camera movement.
- War and disaster: no points for casualties, no victims as obstacles. Show the human cost.

## Engine

Keep three layers apart: the **engine** (motion, traffic, judging, time) without drawing or place names, the **pack** for one place (route, rules with sources, lines, look), and the **view** (scene, camera, sound, controls) without rules.

- The engine runs without a browser, so tests play hundreds of games in seconds. Use a fixed time step, metres and seconds.
- A missing rule is `null`, which means "not judged". Never borrow another country's.
- **Two robot players:** a careful one that finishes everything at every level, and a human-like one with key presses 0.2 s late, whose mistakes rise with the level.
- Test each rule by breaking it on purpose. A test that waits for a rare event must create it, or it passes without testing.
- Run the careful robot over the whole route at least 100 times with different seeds, and trace every crash and long wait. Two hazards never start in the same second.
- Hold the vehicle still until the first input. Make traffic wait for an empty junction, not only for a green light.
- Add links for development that set the place, the hour and the robot.
