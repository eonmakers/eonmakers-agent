# Making a film of several clips

Plan the whole film first, and let the user see and hear it before any video is made. A clip takes many minutes to make. A mockup takes seconds.

1. **Script.** Write it and have the user agree to it.
2. **Plan.** Write `plan.json`: `eon guide film-plan`, then `eon guide film-writing` for the shots and `eon guide film-sound` for voices, music and sounds.
3. **Check.** Fix every error. For each note, fix it or keep it on purpose.
4. **Pictures and voices.** Make the files the plan names, and look at each picture.
5. **Mockup.** Show it to the user and work through their notes until every clip is approved. No clip is made before that.
6. **Clips and finish.** Make the clips, look at each one, join them and add captions: `eon guide film-clips`.

```sh
eon film check plan.json
eon film storyboard plan.json --out storyboard
eon film mockup plan.json --out mockup --dry-run
eon film mockup plan.json --out mockup
eon film review mockup
```

## The mockup

It records every line and the score, mixes them with the sound cues, and plays the result over the plan's pictures. The page opens in the browser, where the user approves each clip or says what to change. **Approve the rest** approves every clip they have not reviewed.

- **Read what the command prints.** It names each line that is too long for its place, with the `end_frame` it needs. Move that frame and everything after it, then build again.
- **A line with a problem** was recorded three times and the best one is used. Fix its text or the voice's recording. These checks hear sound and silence, not words, so ask the user to listen.
- **Pictures that do not exist yet** show as placeholders, so the user can review the story early.
- **`eon film review` prints the decisions.** Change the plan for each note and run the same mockup command again. Only what changed is made again. Clips that did not change stay approved, and the open page updates itself.
- **Do not edit the mockup's files.** Change the plan.
- Recordings are kept in `made/` beside the plan. Keep that folder.
- `eon film show mockup` opens the page again. `eon web stop film` stops it when the user has finished.
- For several chapters, name each chapter's plan in order.

The mockup needs ffmpeg. If it is missing: `eon setup ffmpeg`.
