# The plan of an explainer video

`eon motion new FOLDER` writes a plan that works. `eon motion fields` lists everything a plan can hold, and `eon motion fields scenes.sfx` one part.

```json
{
 "title": "What a load balancer does",
 "language": "EN",
 "speakers": [{"id": "host", "name": "Ava", "voice": "voice.wav", "voice_text": "The exact words of voice.wav."}],
 "music": {"style": "lofi", "mood": "calm"},
 "scenes": [
  {"id": "problem", "title": "One server, too many visitors", "purpose": "Dots fill one server until it glows.",
   "lines": [{"id": "problem-1", "speaker": "host", "text": "What happens when one server gets more visitors than it can serve?"}],
   "sfx": [{"sound": "riser", "line": "problem-1", "phrase": "more visitors"}]},
  {"id": "idea", "title": "Share the work", "purpose": "The dots split into three equal streams.",
   "lines": [{"id": "idea-1", "speaker": "host", "text": "A load balancer shares them between several servers."}],
   "sfx": [{"sound": "whoosh", "at": 0}, {"sound": "pop", "line": "idea-1", "phrase": "load balancer"}]}
 ]
}
```

Files are named by their path inside the plan's folder.

## Voices

- `voice` is a recording to copy and `voice_text` its exact words. Make one with `eon guide speech`. Two speakers need two different voices.
- `spoken` on a line says how to say it when that is not how it is written: "config dot json".
- `recording` on a line uses a file instead of making one.
- To make a bad line again, change its words or give it a `seed`.

## Time

The voice decides. `eon motion when plan.json idea-1 "load balancer"` says when words are spoken. `lead_in` (0.6 s) is the quiet before a scene's first line, `tail` (0.8) after its last, and `pause` (0.35) before a line. `seconds` is the least a scene lasts. A scene without lines needs it.

`fps` is 24, or 30 or 60 for fast type and camera moves, which take longer to make.

## Music

- The program writes music: `style` is lofi, acoustic, electronic, ambient, cinematic or chiptune; `mood` is calm, bright, warm or tense. `tempo`, `key` and `seed` are optional. Another seed gives another tune.
- `file` uses a track, from `start` seconds. `eon guide music` makes one.
- `style: none` leaves it out, if the user wants none.
- The mix keeps music under the voice and lower while someone speaks. `gain_db` moves it from −9 to 6. Leave it at 0 at first.

- `parts` gives each stretch its own piece: `{"parts": [{"from": "problem", "to": "idea", "file": "music/act-1.mp3", "loop": true}]}`. `from` and `to` are scenes, and `style` works here too.
- `ambience`, beside `music`, lays the sound of a place under some scenes: `[{"file": "sfx/waves.flac", "from": "idea", "to": "idea", "loop": true}]`.

## Sound effects

Give each thing that moves or lands one sound, and most words none. `sound` is whoosh (scene change), pop (something lands), click, tick (a list grows), ding, chime (the payoff), thud, riser (ends on its moment), glitch or typing. `file` uses your own. Place it by `line` and `phrase`, whose words are copied exactly, or by `at`, from 0 to 1 of the scene. `{"sfx": {"mode": "none"}}` turns them all off.

## Pictures and clips

`images` lists pictures for the scene. `clips` lists videos: `file`, `duration` on screen (15 s at most), `purpose`, and if needed `start` in the scene, `in` within the file, and `rate`. Use a clip only for something real that a drawing cannot explain. A clip is silent unless `sound` is `under` (a place, below the voice) or `voice` (someone speaks). Give a speaking clip its words for the captions: `"said": [{"text": "Look!", "start": 1.2, "end": 1.8}]`, in seconds of the file.

## A song

Leave out `speakers`, `lines` and `music`. Give `song` a `file`, or `caption`, `lyrics` and `seconds` to make one (`eon guide music`). Each scene has the `lyrics` it shows, and a `weight` for its share of the song. The words of a scene are lines called `SCENE-lyric-0`, `SCENE-lyric-1`.
