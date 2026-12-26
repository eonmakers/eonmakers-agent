# A reusable 3D character

Choose an ID with `eon character list`. It uses the system language. Pass the project language when it differs, for example `eon character list --lang zh-Hans`. Keep that ID across scenes. Use the supplied role and description to choose a preset. Never infer someone's background from an image.

```sh
eon character make --preset p006 --age 33 --clothing suit --out cast/sofia
eon character refine cast/sofia/character.json --sheet front.png --out cast/sofia-v2
eon character refine cast/sofia-v2/character.json --clothing casual --profile mobile --out cast/sofia-casual
```

Use `--sheet` directly on make when you have a reference. Use a permitted image on a flat contrasting background. Put the full front view first, with margins around the figure. The local estimator approximates hair colour, face and jaw width, and, for a standing figure, build and top colour. It cannot recover the exact face. Explicit options override estimates. With `--dry-run` only the settings are printed. Otherwise the service receives those settings and returns one GLB. Keep the recipe, checksum and licence files beside it. Never share a private likeness without permission.

Use mobile for a small download, desktop for more facial detail, master for strand hair. The default includes all motion clips. Use a fresh output directory for each revision. No browser, custom script or manual preview is needed.
