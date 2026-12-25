# Interactive labs

A lab is a small world that answers back. The visitor touches it within five seconds, something surprising happens, they ask "what if?", and the lab lets them find out. It teaches one real idea in two to five minutes. For a longer journey through a real place, event or skill, read `eon guide game`.

```sh
eon lab new spark
eon lab open spark
eon lab check spark --out check --lang en,zh-Hans
```

`eon lab new` writes **One spark**, a complete lab: how many trees does it take before one lightning strike burns the whole forest? Play it, then copy its method and not its look.

| File | Holds |
|---|---|
| `kit.js`, `kit.css` | words in several languages, spoken guide, sound with stand-ins, buttons, one loop. Nothing about the subject |
| `model.js`, `model.test.mjs` | the science only, tested without a page: `node --test model.test.mjs` |
| `lab.js` | the world, the acts, hands and keys |
| `sprites.png` | pixel art |
| `stage3d.js` | a stage for 3D labs |

It works with no media. Files in `media/` (`opening.mp4`, `music.mp3`, `say-*.mp3` and the effects) are used when they are there.

## Rules

1. **One idea, one surprise.** Write down the moment the visitor will say "oh!" before you design anything.
2. **Play before words.** At most 40 words on the first screen, and no start card that explains.
3. **Touch the thing itself.** Drag the planet, cut the tree, pluck the string. Sliders come second.
4. **The world fills the screen.** Controls float on it, and each arrives when it becomes useful.
5. **Every touch gets an answer** they can see and hear within 0.1 s, as large as its cause.
6. **A real challenge** that only understanding wins, and a reason to try once more.
7. **True.** Check the science against a source. Say in the "about" text what is simplified.
8. **No tricks to hold people:** no false timers, streaks, random rewards or nagging.

## Order of work

1. **Design** the question, the surprise and the acts: `eon guide lab-design`.
2. **Think of three main interactions** and take the best, preferably the one without a slider. Show the user before you build it.
3. **Choose the medium:** `eon guide lab-media`. Look for models and sounds to use again: `eon guide library`.
4. **Write the model and test it.** Then build the first act with rough art. If touching it is dull, go back to 2. Better art will not save it.
5. **Add real art, sound, music, voice and film.**
6. **Look at pictures of every act** as a harsh critic. Fix the three worst faults, and repeat.
7. **Check,** then ask the user to play it.

## The check

`eon lab check` opens the lab as a laptop and as a phone both ways up. It counts the words before the first touch, checks that a touch changes something, finds cut-off text and small buttons, and plays to the end through `window.__lab`, which has `solve()` and `state().done`. Look at its pictures too. A pass means that nothing is broken, not that the lab is fun.

Then check by hand:

- A finger, a mouse and the keys can each finish it. So can someone with the sound off or who asked for less movement.
- Fast taps, turning the phone, leaving the tab and a restart do not break it. Nor does a phone's address bar that hides.
- In a larger site, its class names cannot clash with the site's own.
- Missing sound or film files still leave a working lab.

Tell the user what you did not test: real people, a real phone, the sound by ear. To test with people, say only "try this", watch in silence, and ask "what would you tell a friend?" If the answer is not the surprise, change the lab. Three people find most of the trouble.
