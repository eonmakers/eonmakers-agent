# Education films

A film of 3 to 15 minutes that teaches one idea, so that anyone can follow it and wants to keep watching. It mixes media, and each does what it is best at. People and places come from video clips, the idea comes from moving graphics and 3D, and proof comes from real footage.

The whole film is one plan for `eon motion`: `eon guide motion-plan`. Its page draws the graphics, and plays the clips, 3D shots and footage as clips.

## Script

1. **Hook in the first 5 seconds**: a scene or a question, not a title.
2. **Turn it into one question** the viewer can answer at the end, and promise a countable payoff: "with three clues".
3. **One clue in each act:** a story moment, what was seen, why it proves the point, and the takeaway in a line.
4. **The hardest idea comes after a breather**, with real numbers: "a stadium race, 185 m".
5. **End on the answer**, then one new question.

- Spoken language. A narrator's line is at most 13 s, a character's 3 to 5. At most three new terms a minute, each on screen as it is said.
- Keep a list of facts with sources: dates, who said what, numbers, what existed then. Mark a simplification on screen: "not to scale". Keep fact, theory and story apart.
- Read it once as a cold viewer. Write down where you would leave, and fix that before anything is recorded. Show the user.

## Which medium

| On screen | Use |
|---|---|
| People talking, a surprise, a doubt | A clip with speech: `eon guide video`, or `eon guide film` for several |
| A place, a period, a mood | A clip without speech, with its own sound |
| The idea: steps, numbers, comparisons, titles, recaps | Moving graphics: `eon guide motion-page` |
| A 3D diagram in the same style, with sharp labels | three.js in the page |
| A model, light and shadow, a camera that moves around it | A 3D shot: `eon guide scene` |
| Proof from the real world | Free footage, with its credit |

- The moment of understanding is always drawn, never filmed. Clips cannot show exact diagrams, numbers or much writing. Keep them under about 40% of the film.
- Use 3D only when the answer depends on another angle: a shadow, a cross-section, an orbit.
- One medium in each scene, except for labels on top. Cut between them on a phrase.
- **Footage** must be free for commercial use: public domain, or CC BY with its credit on screen. Read each item's own page, and keep a `credits.md` with the link, licence and exact credit. Skip NC, ND, "editorial use", broadcasts, logos, and anything whose licence you cannot find.

## Order of work

1. Script, facts, and the user's agreement.
2. Voices, then `eon motion sound`, because the recorded voice sets the length of everything else.
3. Tell the user which clips you will make, how many and why. Make them, the 3D shots and the footage. `eon motion when plan.json LINE "PHRASE"` says when words are spoken, so that a 3D shot can follow them.
4. Build the page scene by scene, with one script file for each act. Use a plain picture in place of a clip that is not ready.
5. Stills, then render. After a change, `--only SCENE` draws one scene again.
6. Look at a sheet of every act, then at frames around each cut. Check for flashing.

```sh
eon motion sound plan.json
eon motion when plan.json shadow-2 "one curved line"
eon motion render plan.json --out film.mp4 --only shadow,orbit
eon media frames film.mp4 --from 60 --to 120 --count 12 --out act-2.jpg
eon media flash film.mp4
```

## In the plan

- **Clips that speak:** `"sound": "voice"`, with `said` for the captions: the words with their `start` and `end` in the file. Keep whole lines inside a scene, and cut at the clip's own changes of shot.
- **Clips of a place:** `"sound": "under"`.
- **Music by act:** `parts` in `music`, each with `from` and `to`. Make one piece for each act, serious in tone, without `[Verse]` or `[Chorus]`, which bring singing.
- **The sound of a place** under several scenes: `ambience`. Shots without a sound of their own need one, or an effect for what the viewer sees happen.
- A name on screen fades before the cut to the next person.
- Nothing is empty for long: in the first 6 s of an act something new happens every 1.5 s.

Give the user the film, its captions and the credits. Say what you checked, what you reused, and that nobody has listened to it yet.
