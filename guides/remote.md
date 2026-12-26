# Private rendering

Use the configured EonMakers API key or the cloud builder connection. Only specifically enabled admin keys and active cloud builds have this service. Check availability with `eon media models motion/render`. Keep the job file and repeat the same command to resume.

Save this as scene.json and run `eon media motion scene.json --out clip`.

```json
{"width":1280,"height":720,"fps":24,"scenes":[{"frames":72,"background":"#112846","layers":[{"type":"circle","color":"#FFBD61","size":84,"from":{"x":200,"y":220},"to":{"x":1080},"ease":"smooth"},{"type":"text","color":"#FFFFFF","text":"A day in orbit","size":56,"from":{"x":640,"y":470,"opacity":0},"to":{"opacity":1}}]}]}
```

Use solid six-digit hex colours. Coordinates are centres in pixels. A circle's size is its radius. Rectangles use width and height. Text uses size in pixels. Animate x, y, rotation in degrees, scale or opacity. Frames are counted per scene. Supply ordered scenes with exact cuts. The MP4 is silent. Add narration and sound using film tools. Do not submit scripts, HTML, keys or URLs inside scenes.

For a reviewed Blender shot use `eon media build shot.json --key unique-shot-001`. For example use `{"shot":"1-1","timing":{"seconds":3}}`. Keep the same key on retry. Use the returned view's scene_url and frame count with `eon media run blender/render --set scene_url=URL --set last_frame=72 --out shot` or use `--file scene_url=packed.blend` for an existing file. EEVEE is the default. Add `--set renderer=cycles` only on an explicit request for Cycles. Never switch engines on failure. Check status or cancel with `eon media status` or `eon media cancel` and the output name.

For custom geometry add an objects list inside timing. Use up to 100 shapes. For example, `{"shape":"box","at":[-2,0,0],"end":[2,0,0],"scale":[1,1,1],"color":[0.25,0.6,1]}`. Shapes include box, sphere, cylinder and cone. Use positive scale and RGB values from zero to one. The optional end position animates the shape. To request Cycles explicitly include renderer in timing and in the render command.
