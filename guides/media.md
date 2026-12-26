# Making media

| Need | Command | Guide |
|---|---|---|
| A video clip with its own sound | `eon media video` | `video` |
| A spoken line | `eon media speech` | `speech` |
| A song or score | `eon media music` | `music` |
| A sound effect or ambience | `eon media sound` | `sound` |
| A 3D shot | drawn on this computer | `scene` |

```sh
eon media speech --text-file line-01.txt --voice voices/mara.flac --voice-text-file voices/mara.txt --out lines/line-01
eon media video --prompt-file shot-03.txt --image refs/mara.png --duration 6 --out shots/shot-03 --no-wait
eon media fetch shots/shot-03 shots/shot-04
```

- **`--out` names the result without its ending.** The command adds `.mp4`, `.flac` or `.mp3` and prints the path.
- **Running the same command again is safe.** The request is recorded in `NAME.job.json` beside the result. The command continues from it and nothing is made twice. Keep these files.
- **`--replace` makes it again** and replaces the earlier result. Use a new `--out` to keep both takes.
- **Several at once:** add `--no-wait` to each, then `eon media fetch` with all of them. `status` looks without waiting. `cancel` stops one.
- **Stopping the command does not stop the request.** Use `cancel`.
- **Limits and usual values** come from `eon media models ntense/video` and the like. Leave an option out to get the usual value.
- **Other models:** `eon media models` lists them. Use `--model NAME`, or `eon media run NAME --set input=value --file input=path`. Do not swap a model the user asked for. Say when it is unavailable.

## Before you call it done

A saved file is a take, not an approved result. Look at frames from the video and check people, framing, motion and any writing. Compare the spoken words with the script. Listen when you can. Say plainly what you did not check.

For private motion renders and Blender builds, read `eon guide remote`.
