# Things to use again

EonMakers keeps a library of finished models, textures, sounds and code. Look there before you make a 3D model, a detailed texture or a recording. It holds only things that take real work to make, so do not look for a plain box, a flat colour or anything you can write in a few lines.

Look for everything the plan needs at once, one short phrase for each thing. Name the thing, not the scene. If the user does not write in English, or a thing has several names, add them after a bar, always with the English one:

```sh
eon library find "wooden rowing boat | dinghy" "steam train carriage"
eon library find "木划艇 | wooden rowing boat" "tranvía | tram | streetcar"
eon library find "harbour bridge" --kind model --max-triangles 50000
eon library find "rain" --kind sound --loops --min-seconds 20
eon library show sydney-harbour-bridge
eon library get sydney-harbour-bridge --out from-library
```

- **Filters** also take `--style`, `--year`, `--animated`, `--max-mb`, `--min-metres`, `--max-metres` and `--max-seconds`. When only a filter is in the way, the answer names the nearest asset and what it does not meet. Decide if you can change it.
- **Judge the match by its words.** Search also finds things that are only close in meaning. `show` gives the size in metres, what it can do and how accurate it is. A close match that you change a little is better than a new one. A wrong period or type is not a match.
- **Look at a model before you use it.** Set its scale from `metres`, not by eye.
- `get` prints the line for `rights.json`. Keep it: a contribution must name the library files it uses (`eon guide work`).
- Nothing found means: make it yourself, then share it with your contribution so that the next person finds it.

Published works are a second source. Their makers often share the models, scripts and full-size pictures:

```sh
eon work find "fiebre del oro | gold rush" "first railway"
eon work show event/gold-rush --out sources
```
