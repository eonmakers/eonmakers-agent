# Making media

| Need | Command | Guide |
|---|---|---|
| A video clip with its own sound | `eon media video` | `video` |
| A local picture or edit | Codex CLI → agy CLI → FLUX API (`eon media image`) | `image` |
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
- **Several at once:** Prefer a batch for a project. For individual requests use `--no-wait` and give all the names to `eon media fetch`. It collects ready results first. `status` looks without waiting. `cancel` stops one.
- **Stopping the command does not stop the request.** Use `cancel`.
- **Limits and usual values** come from `eon media models ntense/video` and the like. Leave an option out to get the usual value.
- **Other models:** `eon media models` lists them. Use `--model NAME`, or `eon media run NAME --set input=value --file input=path`. Do not swap a model the user asked for. Say when it is unavailable.

For pictures, read `eon guide image` before selecting a tool. An explicit tool or model choice overrides the default order. Never silently substitute another provider.

## Before you call it done

A saved file is a take, not an approved result. Look at frames from the video and check people, framing, motion and any writing. Compare the spoken words with the script. Listen when you can. Say plainly what you did not check.

For private motion renders and Blender builds, read `eon guide remote`.

## Make a batch

Write a local plan such as `scenes.json`. Use the model and input fields from a command's `--dry-run`. Give each cue a stable ID. To supply local files, use a separate `files` object on the cue, mapping an input name to a path inside the plan folder.

```json
{"jobs":[
  {"id":"opening","model":"ntense/video","priority":1,"input":{"prompt":"A paper boat on a pond","duration":4}},
  {"id":"line","model":"ntense/speech/voice-design","input":{"text":"The boat floats.","voice_description":"Warm and clear"}},
  {"id":"splash","model":"ntense/sound","retry_silent":true,"input":{"prompt":"A single splash in a quiet pond","duration":2}}
]}
```

```sh
eon media batch run scenes.json
eon media batch status scenes.json
```

Use `--background` on the run command to keep working locally. In the cloud run it in the foreground. Let the program handle polling and downloads. Read `scenes.media/summary.json` when you need a result, then use the file paths in `results.json`. Check the batch log if a background process exits early. Rerun the same plan after a disconnection. Unchanged cues reuse their saved records. Check the files before final use. Keep the project and its records private.

Local batches normally keep up to three requests in flight, leaving one account slot for a separate job. On resume, collect already accepted jobs first. Higher priority runs first among new jobs. A sound with `retry_silent` may use one additional paid attempt on a confirmed silent result. An explicit seed always prevents that retry. To request a deliberate new take, change the ID or seed.
