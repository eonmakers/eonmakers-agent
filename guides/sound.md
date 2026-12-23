# Sound effects and ambience

One clear source for each file. Layer several files in the edit.

```sh
eon media sound --prompt "Steady raindrops tapping and drumming crisply against a glass window pane" --duration 12 --out sfx/rain
```

**Write the action, then its texture**, in 10 to 30 words. A listener should know the sound within three seconds with their eyes closed.

| Instead of | Write |
|---|---|
| Light rain from inside a quiet room | Steady raindrops tapping crisply against a glass window pane |
| Calm ancient library mood | Soft rustle of turning paper pages, a wooden chair creaking now and then |
| Quiet 1905 study | Wooden pendulum clock ticking slowly, warm resonant tick-tock |
| Pouring water, a splash, then stillness | Clear water pouring steadily into a ceramic basin |

- **Ask for a direct, close sound.** Requests for silence, room tone or muffled sound come back as hiss. Make it quiet or distant in the edit.
- **Say what to keep out with `--exclude`**, never with "no…" in the prompt. It replaces the usual list, so repeat that list from `eon media models ntense/sound`.
- **Length:** the exact length for an event, 12 to 15 seconds for a loop.

If you hear hiss or mush, rewrite the prompt around a clearer action. Another seed seldom helps. Also check for voices, music or clicks you did not ask for. Files often come back quiet, so set the level in the edit. Keep ambience well under speech.
