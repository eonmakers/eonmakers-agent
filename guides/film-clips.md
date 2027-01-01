# Making a film's clips and finishing it

Do this after the user has approved the mockup. A clip takes many minutes, so tell the user how many you are about to make.

```sh
eon film render plan.json --mockup mockup --dry-run
eon film render plan.json --mockup mockup --only c01
eon film render plan.json --mockup mockup
eon film inspect plan.json --out sheets
eon film assemble plan.json --out film.mp4
eon film finish film.mp4 --plan plan.json --out final/film.mp4
```

## Clips

- **Make one clip first**, look at it, then make the rest. Run the command again to carry on after a stop. A clip that is already made is never made again.
- **Only approved clips are made.** If the user said they want to skip the mockup, use `--no-mockup` in place of `--mockup mockup`. Never decide that for them, and never approve a clip yourself.
- **To change a clip,** edit its words in the plan, run the mockup command again and have that clip approved. Then render. Only that clip is made. If the words were right and only the take was poor, set `"seed": 2` on the clip.
- `eon film takes plan.json` lists every take. To go back to one, or to use a video of your own, set the clip's `"video": "made/clips/FILE.mp4"`.

## Look at every clip

`inspect` writes a sheet for each clip and prints what to read on it. Open each sheet and check:

- the same faces, clothes and places as in the pictures and in the clip before, whose last frame is marked red
- hands, objects and people that appear, vanish or join together
- every word that should be readable, letter by letter
- the action of the plan, in its shot

For a closer look: `eon media frames film.mp4 --from 3 --to 4 --count 6 --width 900 --out look.jpg`.

It also names flat noise and lines that were not heard. To check spoken words it needs a speech recogniser. If there is none it says how to add one; ask the user before installing it.

Fix the worst faults first. After two poor takes of the same words, change the shot, not the seed.

## Sound faults

To repair a moment instead of making the clip again, add this to the clip. `soften` lowers the sound, and `mute` removes it:

`"audio_repairs": [{"start_frame": 96, "end_frame": 110, "action": "soften", "reason": "a click"}]`

Then assemble again. It takes seconds.

## Finish

- `finish` enlarges the film, burns in captions and holds the sound at a safe level. It also writes an SRT file.
- **Open `final/film.captions.jpg`.** If a caption covers a face or other writing, set its `"place"` to `"top"` in `final/film.captions.json` and add `--captions-file final/film.captions.json`. Fix its words there too.
- `--captions file` keeps them out of the picture. `--cut 23.2-25` leaves a part out. `--end-line` and `--end-card` add an ending.
- For several chapters, name each plan in order in `assemble`, and give `finish` one `--plan` for each.
- Tell the user what you checked, what you could not check, and that a person should watch it with sound.

Words for a blank screen, such as one described as "glows a deep crimson, evenly lit and blank", go on before finishing. They follow the screen as the camera moves:

```sh
eon media letter film.mp4 --out lettered.mp4 --line "FULLY INSURED" --from 16.8 --to 22.3 --region 0.2,0.1,0.8,0.6
```
