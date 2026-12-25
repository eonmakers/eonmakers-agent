# Speech and voices

**Design a voice once, then reuse it.** Describing the voice again for each line gives a different speaker.

## 1. Design

```sh
eon media speech --text-file audition.txt --voice-description-file mara-voice.txt --seed 17 --out voices/mara
```

Describe in one to three sentences what a listener would hear. Choose the traits that set this voice apart: apparent age, pitch, texture, pace, mood, purpose. Leave out appearance, famous names and praise such as "beautiful".

> A mid-range adult voice with light grain and warm, close resonance. Clear consonants, an even pace and brief thoughtful pauses. A quietly confident explainer, lifting gently on questions.

Use an audition with a statement, a question, a number and a longer sentence:

> The last train leaves at nine. Can you see the blue door? If the signal changes, wait beside it and call me.

| Heard | Change |
|---|---|
| Too ordinary | Add one texture or resonance |
| Rushed | Ask for a measured pace with pauses between phrases |
| Flat | Name the feeling and how strong it is |
| Mixed delivery | Keep one mood and remove the others |
| Right manner, wrong person | Try another seed |

Change one thing at a time and keep the audition the same.

## 2. Reuse

```sh
eon media speech --text-file line-01.txt --voice voices/mara.flac --voice-text-file audition.txt --out lines/line-01
```

- `--voice-text-file` holds the words spoken in the recording. Without it the match is weaker.
- One clean speaker works best, with no music, echo or long silence. Only the first 30 seconds are used, so end on a whole phrase.
- Use a real person's voice only with their permission.

**With a feeling.** `--feeling` takes a second recording, of anyone, and follows its mood while keeping the voice. It has no `--voice-text`.

```sh
eon media speech --text-file line-02.txt --voice voices/mara.flac --feeling refs/worried.flac --feeling-strength 0.6 --out lines/line-02
```

Start near 0.6. Higher follows the mood more closely, and the voice less. For English, Chinese, Japanese, Arabic and Spanish.

## The text

The text holds only the words to say. Punctuation shapes the pauses. Directions such as `[sighing]` or "pause here" are read aloud. Set `--language` when it is not English.

For a long passage, make one file for each sentence or two. Check each file's words and length before editing.
