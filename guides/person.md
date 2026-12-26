# Keeping a person the same in every clip

For a reusable 3D person, use `eon guide character`.

Each clip is made afresh and remembers nothing. **Pictures say who it is. Words say what changes.**

## 1. The pictures

Make them once, show the user, and keep them. Give a clip only those that it needs.

| Picture | What it shows | Give it |
|---|---|---|
| Portrait | Head and shoulders from the front, level, looking at the camera, lips closed. Hair, ears and both eyes clear. Soft even light, plain grey behind, sharp to the hairline | Every clip where the face is seen |
| All round | The whole body from the front, three-quarter, side and back, same size in each, arms a little away from the body | Wide shots, turning heads, a moving camera |
| Other clothes | The whole body in the second outfit | Only scenes with that outfit. Leave out pictures of the first one |
| Everyone in a row | The cast side by side at true heights | Making first frames with several people |

- One picture has one job. Ten mixed photos are averaged into a stranger.
- A soft, shadowed or coloured portrait cannot be mended with words. Replace it.
- Nobody else, no writing and no reflection in any of them.
- **Always go back to the first portrait.** Never use the last frame of one clip as the portrait for the next: small changes add up.
- No side view? Make a 5-second clip of the person turning slowly on a plain grey background, and take frames from it: `eon media frames`.
- Use a real person's likeness only with their permission.

## 2. The words

Write one line for each person: age, build, hair, clothes, one lasting sign such as glasses. Copy it **word for word** into every prompt.

> `<Subject 1>` is Mara, the woman in `<Picture 1>`: 38, slim, black shoulder-length hair tied low at the nape, a long oatmeal cardigan over a navy top.

- Do not describe the nose, jaw or eyes. The picture does that, and words pull against it.
- "Slim" in one clip and "slender" in the next are two people.
- Close and speaking shots: a still or slow camera, the whole head in frame, turned less than about 40 degrees, hands below the chin.
- For a hard shot, such as two people talking or strong coloured light, make a still first, check the faces, and give it as the first frame together with the portraits.
- Inserts too: a hand or sleeve has the age, size and clothes of its owner.

## 3. Check

```sh
eon media frames shots/shot-03.mp4 --count 8 --out look/shot-03.jpg
```

Compare the start, the turn of the head, the middle of the speech and the end with the portrait. The first frame alone proves nothing.

| Seen | Cause and cure |
|---|---|
| Another face from the start, or for good after a turn | The pictures or the line. Sharpen the portrait, remove pictures that disagree, use the exact line, add the side view |
| Right at rest, warped for a moment | The movement. Slow the camera, lower the hands, shorten the spoken line. Keep the pictures |
| An extra person | A name, or a person in one of the pictures. Remove it, and state the number of people |

Change one thing at a time. The rest of the prompt is in `eon guide video`.
