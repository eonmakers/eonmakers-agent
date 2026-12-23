# Music and songs

Music only. Effects and ambience come from `eon media sound`.

```sh
eon media music --prompt-file score.txt --lyrics "[Intro]
[Instrumental]
[Outro]" --max-duration 45 --out music/score
```

## Prompt

Write about 250 to 450 words of English under three headings:

- **Global Metadata:** style, tempo, how the mood develops, overall sound. Give an exact tempo or key only if it was asked for.
- **Vocal Details:** the singer's range, tone and delivery, and any harmonies. For an instrumental, say so and name the lead instrument.
- **Arrangement:** section by section, what enters, leaves, changes or grows.

Describe what is heard. Do not name or imitate a living artist. Do not copy lyrics into the prompt.

## Lyrics

Tags mark the sections: `[Intro] [Verse] [Pre-Chorus] [Chorus] [Bridge] [Instrumental] [Solo] [Outro]`. Below a tag, put only words to be sung. Keep the user's lyrics exactly. For no singing, use tags alone.

## Length

`--max-duration` is a limit, and a piece often ends sooner. Measure what came back.

- A take that reaches the limit may stop mid-phrase. For a 15-second cue, ask for 20 and cut where a phrase ends.
- For a natural ending, ask for 45 or more and use the end.
- For a longer score, use several tags, each followed by `[Instrumental]`.

Use one recording across all the shots that share a mood. Fade once, after cutting. For a song that leads the film, fit the shots to the song.
