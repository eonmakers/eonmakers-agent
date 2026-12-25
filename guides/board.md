# Whiteboard videos

A pen draws each scene on one large board, and the camera moves along. You write no page: each scene names a `template` and fills its `visual`. Start with `eon motion new FOLDER --board`, and read `eon guide motion` and `eon guide motion-plan` for everything else in the plan. It is always 16:9, with two scenes or more, each with a line.

Almost any item can have `"line_id": "l02"`, so that it is drawn while that line is spoken, and `"span": [0, 0.5]` for part of it. `tone` is dark, primary or accent. Keep texts short: a title of up to 6 words, a line of up to 5.

| Template | `visual` |
|---|---|
| `split_media_notes` | `side`, `media` {asset_id, caption, highlight_circle}, `strike_box` {text, badge, strike_line_id}, `notes_box` {title, bullets, footer} |
| `comparison_split` | `mode` columns or lanes, `sides`: two of {title, tone, bullets, verdict, circled} |
| `erase_myths` | `myths`: 1 to 4 of {text, stamp}, `erase_line_id`, `truth_card` {title, subtitle, bullets, footer} |
| `concept_grid` | `cards`: 2 to 6 of {badge, title, lines, highlight, tone} |
| `code_anatomy` | `header_label`, `code_lines` of {text, tone}, `callouts`: 1 to 4 of {title, lines, highlight}; or `media` with `callouts` |
| `pipeline_flow` | `nodes`: 2 to 5 of {badge, title, subtitle, detail}, `takeaway` {text, circled}; or `media` with `left_node`, `right_node`, `bottom_cards` |
| `live_clip_showcase` | `side`, `clip` {asset_id, label, caption, start_offset}, `intro_box` {title, subtitle}, `pills` of {text}, `footer_box` {text} |
| `scorecard_table` | `headers`, `rows`: 2 to 6 of {cells}, `takeaway` {text} |
| `freeform` | nothing: draws the scene's `annotations` |

A bullet is {icon: check or cross, text, subtext, tone}.

```json
{"id": "s2", "title": "Which one should I use?", "purpose": "The same page both ways.", "template": "comparison_split",
 "lines": [{"id": "l03", "speaker": "host", "text": "Page elements suit text and forms."}, {"id": "l04", "speaker": "host", "text": "A canvas suits games."}],
 "visual": {"mode": "columns", "sides": [
  {"title": "Page elements", "tone": "dark", "line_id": "l03", "bullets": [{"icon": "check", "text": "The browser remembers them"}], "verdict": "Text and forms"},
  {"title": "Canvas", "tone": "primary", "line_id": "l04", "bullets": [{"icon": "check", "text": "Fast, plain pixels"}], "verdict": "Games", "circled": true}]}}
```

## Annotations

They add marks to any template, or make a whole `freeform` scene: a timeline, a map, a graph. x runs from −800 to 800, and y from −320 under the title to 420.

- `text`: x, y, text, size, w, align, mono
- `box`: x, y of the top left corner, w, h, fill
- `circle`: x, y of the middle, rx, ry
- `arrow`, `strike`: x, y to x2, y2; an arrow may `curve`
- `path`: points [[x, y], …], dashed
- `check`, `cross`: x, y, size
- `card`: asset_id, x, y of the middle, w, h, rot

They are drawn in the order of the list.

## The rest of the plan

- `assets`: pictures and clips, {id, kind: image or clip, file, fit}. A clip also has `duration`, and `in` to start later in the file.
- `topic`: a small label at the top. `badge` on a scene replaces its label.
- `palette`: `preset` classic, forest or navy_teal, or `dark`, `primary` and `accent` colours.
- `design`: `board`, `paper` and `frame` colours, `texture` grain, grid, dots or none, `font`, `mono_font`.
- `finale`: the camera shows the whole board and draws `banner`, one sentence to remember, with an optional `badge` and `line_id`.

Use a different template for scenes next to each other. On the stills, check that no text leaves its box and that arrows end where they should. Shorten a text that is cut.
