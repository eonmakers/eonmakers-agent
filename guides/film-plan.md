# Writing a film's plan

`plan.json` holds one film or chapter, up to 180 seconds. Longer films are several chapters, each with its own plan. Times are frames, 24 to a second. `eon film fields` lists every field, and `eon film fields clips.shots` one part.

```json
{
  "schema_version": 2, "project_id": "clay-marks", "title": "Counting Sheep in Clay",
  "style": "Warm, natural historical drama with soft side light and fine film grain.",
  "assets": [
    {"id": "nin-face", "type": "image", "filename": "refs/nin.png"},
    {"id": "store-room", "type": "image", "filename": "refs/store-room.png"},
    {"id": "nin-voice", "type": "audio", "filename": "voices/nin.flac"}
  ],
  "characters": [{"id": "nin", "name": "Nin", "description": "Woman of about 40, dark plait, undyed linen dress.", "image_asset_ids": ["nin-face"], "voice_asset_id": "nin-voice", "voice_text": "The last train leaves at nine. Can you see the blue door?"}],
  "scenes": [{"id": "store", "description": "A mud-brick store room with a low bench and grain jars.", "image_asset_ids": ["store-room"], "camera_axis": "Whoever sits behind the bench faces the camera side.", "continuity": "Late afternoon light from one high window."}],
  "audio": {"mode": "lines", "language": "EN", "seed": 100},
  "clips": [{
    "id": "c01", "scene_id": "store", "frames": 226, "reference_asset_ids": ["nin-face", "store-room"],
    "beat": "The first count", "summary": "Nin presses marks into clay to count her flock.",
    "atmosphere": "Quiet and warm.", "quiet": "The scratch of the reed is the point.",
    "shots": [
      {"id": "c01-s1", "end_frame": 130, "kind": "speaker", "focus_character_id": "nin", "visible_character_ids": ["nin"], "size": "medium", "angle": "eye_level", "movement": "locked", "camera": "Framed from the waist up behind the bench.", "action": "Presses a reed into a palm-sized clay tablet, then looks up."},
      {"id": "c01-s2", "start_frame": 130, "end_frame": 226, "kind": "insert", "offscreen_speaker_ids": ["nin"], "size": "insert", "camera": "The tablet from above.", "action": "The reed adds one more wedge beside three others."}
    ],
    "dialogue": [{"id": "l01", "character_id": "nin", "text": "Each mark is one sheep.", "start_frame": 24, "end_frame": 96, "delivery": "Patient, as if to a child."},
      {"id": "l02", "character_id": "nin", "text": "And this one is a goat.", "start_frame": 140, "end_frame": 200, "delivery": "Amused."}]
  }]
}
```

An `id` is letters, digits, `-` and `_`.

## Clips

- **Fill them.** A clip is made in one go, at most 345 frames (14.4 s), and a short one takes nearly as long to make. Aim for 311 to 345 frames with two or three shots, except at the end. If a length cannot be made, `check` gives the nearest.
- **A new place or time starts a new clip.** Keep a cause, its event and the reaction in one clip.
- **Name its pictures** in `reference_asset_ids`, 1 to 9: everyone seen, the props its shots use, and all pictures of its scene. Give every scene a picture.
- **Say how it feels:** `beat` in a few words, `atmosphere` for light and mood, `continuity_in` and `continuity_out` for who stands where and holds what.

## Shots

- Shots follow each other without gaps and fill the clip. Each lasts at least 24 frames, usually 96 to 192.
- `pacing`: `transition` cuts every 2 to 6 s, `narrative` every 4 to 8, `payoff` holds for 4 to 10.
- `kind` `speaker` needs `focus_character_id` and a line. `reaction` needs `listener_actions` for that person. Someone heard but not seen goes in `offscreen_speaker_ids`.
- Set `size`, `angle` and `movement`, and use `camera` for the rest. Change size for a reason: show the place, move closer for the line that matters, cut to the listener.

## Lines

- About 2.5 spoken words a second, plus pauses. A chapter of 150 s holds 220 to 280 words.
- Leave 24 frames after a line before the next cut.
- Spoken words go only in `dialogue`. Everywhere else, describe what is seen.
- `delivery` guides the picture. It does not change the recorded voice.
