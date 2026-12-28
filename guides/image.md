# Pictures

## Which tool

1. **Your own image tool first**, if you have one.
2. **Then `codex` or `agy` on this computer.** Look with `codex --version` and `agy --version`. Ask one of them to make the picture and save it at a path you name, with your reference pictures attached.
3. **Only when neither can make pictures**, use `eon media image`. If it answers "not found", the service has no picture model now. Tell the user, and do not put another kind of picture in its place without asking.

A user's choice of tool comes before this order. The writing advice below is for `eon media image`.

```sh
eon media image --prompt-file art/market.txt --size 1280x720 --out art/market
eon media image --prompt "Change the red door to dark green. Keep the wall, the light and the framing the same." --image art/door.png --out art/door-green
eon media image --prompt-file art/scene.txt --image refs/mara.png --image refs/coat.png --image refs/harbour.png --out art/scene
```

- **Without `--image`** it makes a new picture, square unless you give `--size`. Each side must be 256 to 2048 pixels in steps of 16, with at most 2,097,152 pixels in total.
- **With `--image`** it edits. Give at most four. The result has the shape of the first one, at about one megapixel, unless you give `--size`.
- The result is a PNG. `--seed` makes a take you can return to. `eon guide media` explains saving and batches.

## Write a new picture

Write sentences, not a list of tags. What comes first counts most:

1. the subject, and what it is doing
2. the place, and what is near and far
3. the look: photograph, oil painting, flat drawing, clay model
4. the light: where it comes from, hard or soft, warm or cool
5. the view: close or wide, from which height

> A barge woman in a patched blue wool coat coils a wet rope on the deck of a wooden canal boat. Behind her, brick warehouses fade into river mist. Documentary photograph, waist up, at eye level. Low winter sun from the left, long soft shadows, muted browns with one bright blue.

- **Forty to seventy words** suit most pictures. Beyond a hundred, details are lost. It does not add detail for you: what you leave out, it chooses.
- **Always describe the light.** Nothing else changes the quality as much.
- **Say what is there, not what is missing.** There is no exclusion list. "No people" may bring people: write "an empty street at dawn".
- **Count and place things in words:** "three clay jars in a row, the middle one broken".
- **Colours** can be exact: "the sail is #C8102E". Tie each colour to one thing.
- **Writing:** put the exact words in double quotes, early, with their place, letter style and colour. Keep it to a few words and check each letter. For signs that must be right, and for anything long, draw the text yourself.

## Edit a picture

- **Say what changes, then what stays.** "Replace the plastic chairs with wooden benches. Keep the room, the people, the camera and the light the same."
- **One change at a time.** Make a second edit from the first result. After several, start again from the original, because small faults add up.
- **Name the thing, not "it":** "the woman in the yellow scarf".
- **Use a clear verb:** replace, add, remove, move, recolour. "Transform" may change everything.
- **A person who drifts:** add "Keep the exact face, hair, age and clothes of the woman in image 1."
- **Something added** needs the light and scale of the scene: "lit from the left like the wall, its shadow on the floor".

## Use two to four pictures

The order of `--image` gives the numbers: image 1, image 2, image 3, image 4. Image 1 is the one to change, or the one whose shape the result needs.

Give each picture one job, and say it:

> The woman from image 1 wears the coat from image 2 and stands on the quay from image 3. Keep her exact face and hair. Take only the coat from image 2, not the person wearing it. Evening light from the right, as in image 3.

- **Say where each thing goes in the picture:** "in the right half", "clear of her, on the left". Without that, a thing may be hidden or left out. Which hand holds something often comes out wrong.
- Fewer pictures are followed better. If one is ignored, remove another, or do it in two edits.
- Use pictures with one clear subject, sharp and evenly lit. To keep a face, show it from the front. A face looking down comes back only roughly the same. Crop away what must not be copied.
- For a look, name what to take: "the brush strokes and colours of image 2, not its objects".
- For more than four sources, combine some first and use the result as image 1.

## Check it

Open every picture at full size. Look at hands, faces, the number of things, writing, and edges where something was added. For an edit, compare it with the original: what should stay must be the same. A picture is an illustration, never evidence of how a real place or person looked.
