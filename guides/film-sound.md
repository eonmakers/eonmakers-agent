# The sound of a film

| Sound | Where it goes in the plan |
|---|---|
| Spoken lines | `dialogue`. They are recorded in the character's voice, and the clip follows the recording |
| Music under the whole film | `music` |
| Music for one scene | a `music` cue |
| Rain, a room, a door | an `ambience` or `effect` cue |
| A phone, a device, a voice from nowhere | an `effect` cue with `caption`, never `dialogue`, or someone on screen mouths it |

Give every clip music and sound, or say in `quiet` why it has none.

## Voices

- Each speaker needs a recording in `voice_asset_id` and its exact words in `voice_text`, at most 30 seconds. Make it with `eon guide speech`.
- A voice copies its recording's pace and mood. Record it in flowing sentences. Long gaps are shortened for you, unless `audio.condition_voices` is false.
- For strong feeling, record the line yourself in that mood and give the line a `recording`.
- A pause needs punctuation. A long one also needs `timing.pause_seconds`.
- For a name said differently from its spelling, use `"pronunciations": {"Sonija": "Sonya"}` in `audio`, or `spoken_text` for one line.
- `"gate": "report"` accepts a line with a problem. Use it only for an effect you want.

## Music

- `caption` describes the music and `lyrics` holds its sections, such as `[Intro]`, `[Build]`, `[Outro]`, each on its own line. See `eon guide music`.
- One score suits one mood. When the mood changes, make a piece of about a minute for each and place them as cues whose fades overlap.
- A score may come back shorter than the film. Add sections, or set `allow_short`.
- Leave `placement` alone. The score is then laid over the clips. With `reference`, each clip makes its own version and the music jumps at every cut.

## Sound cues

```json
{"id": "rain", "kind": "ambience", "asset_id": "sfx-rain", "description": "Steady rain on a metal roof.",
 "clip_id": "c01", "start_frame": 0, "frames": 690, "loop": true, "level_db": -32,
 "fade_in_frames": 12, "fade_out_frames": 24, "placement": "post"}
```

- Record one physical source in each: `eon guide sound`. Add the file to `assets`.
- `start_frame` counts from the start of its clip, and the cue may play on into later clips. Parts of a frame are allowed, so a knock can land exactly.
- `level_db` sets how loud it is: about -32 for background, -26 for something to notice, -21 for music. `gain_db` is added after that.
- `source_start_seconds` and `source_end_seconds` choose part of a recording. Parts of one song share a `level_group`.
- `"placement": "post"` lays the recording over the clip exactly. Without it, an ambience or effect is followed by the clip, which makes its own version.
- Speech lowers music by 8 dB and ambience by 3. `duck_db` changes that.

## The finished mix

`mix` is optional. For loud, even sound:

```json
{"duck": {"style": "breathe"}, "master": {"soft_clip": 0.9, "loudness_lufs": -14, "true_peak_db": -1.3}}
```

`hold` keeps music down through a conversation. `breathe` lets it rise in each pause, like a trailer.

## When the recording must be heard exactly

Clips speak the lines again, following the recording. To keep the recording itself, set `"output_mode": "sync"` in `audio`. The clips' own sound is then not used, so every sound needs a cue. For a finished track or song, use `"mode": "source_track"` with its `asset_id`.
