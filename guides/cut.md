# Cutting a video by hand

```sh
eon cut film.mp4
eon cut film.mp4 film-short.mp4
eon web status
eon web stop cut
```

`eon cut` opens a page in the user's browser. They mark the parts to delete and press **Save**. The command returns at once and the page keeps running.

- **Without a second name, Save writes over the video.** Give a second name to keep the original.
- **Lossless** is the usual way to save. It is fast and does not change the picture, but cuts move to the nearest keyframe, often 1 to 6 seconds apart. For an exact cut, such as one line of speech, use `--mode reencode`.
- **One page at a time.** If the page is already running, the same command shows it the new video and opens the browser. Do not choose another port. Use `--new` only when the user asks for a second one.
- **If it says there are unsaved cuts,** ask the user to save or remove them. Do not use `--force` without their yes.
- **When the user has finished,** `eon web status` shows whether it was saved. Then stop the page. **Done** on the page also stops it.

It needs ffmpeg. If it is missing, the command says how to install it.
