# Writing a video prompt

One prompt makes one clip. Match its timing to `--duration`. Write in English, and keep dialogue and visible words in their own language.

## Files and labels

`--image` files are `<Picture 1>`, `<Picture 2>`… in the order given, `--audio` files are `<Audio 1>`…, and `--video` is `<Video 1>`. `--first-frame` and `--last-frame` have no label: describe them in words. Give a clip at least one picture. Look and cast drift without one.

- **Pictures** keep a person, place or object the same (`eon guide person`). A blurred or cropped face stays wrong, so fix the picture first.
- **Audio** guides a voice's sound or the music's style. The clip's audio is newly made and is not a copy.
- **Video** lends its motion or camera move. Say which.
- **First and last frames** are guides. The clip opens or ends on a frame like the picture, not on an exact copy.

## Structure

Use these six sections in this order. Give each label one meaning throughout.

```text
subject_definitions:
<Subject 1> is the woman in <Picture 1>, about 40, dark plait, undyed linen dress.
<Audio 1> is the voice reference for <Subject 1> (S1).

summary:
[reference generation + audio reference] <Subject 1> presses a mark into wet clay and explains it.

retention_analysis:
<Subject 1>: keep her face, hair and dress from <Picture 1>.
<Audio 1>: reference - her voice and pace.

detailed_description:
[Shot 1] From 00:00.000 to 00:06.000, a locked medium close shot. The frame holds 1 person, <Subject 1>, at a low wooden bench in warm side light, her whole head in frame. She presses a reed into a palm-sized clay tablet, then looks up toward screen left. From 00:01.000 to 00:04.500 she says: <d>[S1] Each mark is one sheep.</d> Then her lips close and her jaw stays still.

overall_soundscape:
A quiet room. The reed clicks softly against the clay. Her voice is clear above it.

non_diegetic_music:
None.
```

The prefix in `summary` says what the files do: `reference generation` for a person, place or motion, `audio reference` for a voice or music style, `keyframe completion` for a first or last frame. Join several with ` + `.

## Speech

- Put spoken words only inside `<d>`, with a speaker number and a start and end time. Words repeated in `summary` may be spoken too.
- Say that only these words are spoken, once.
- A person who must not talk: "lips pressed together and jaw still for the whole shot; only the eyes and brows move".
- For a speaking shot, use one locked close or medium view, one gaze and a still body, with space around the head.

## Picture

- **Count people in positive terms:** "The frame holds 2 people." Do not name anyone who is not in the shot.
- **Name only what you want seen.** A thing in a "no…" list can still be drawn. Describe an empty wall as an empty wall.
- **Say where, what and when** for each shot: framing, light, action, camera, sound. Words like "cinematic" say little.
- The camera may still drift after "locked". Leave room around faces.
- Any sign, screen, label or page needs `eon guide screen-text`.

## Sound

- Give every sound a source: "rain ticks on the window", not "restrained ambience". Put a timed sound in its shot.
- Steady rain and wind tend to come out as hiss. Make them with `eon media sound` and lay them under the clip.
- Music that crosses clips comes from one `eon media music` recording, added in the edit. Write `None.` under `non_diegetic_music`.
