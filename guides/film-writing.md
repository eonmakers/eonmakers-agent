# Writing the shots of a film

These rules come from clips that went wrong.

## People

- **Not talking:** write "lips pressed together and jaw still for the whole shot", and act with eyes and brows. "Lips parted" looks like talking.
- **Face size:** a face takes at most half the frame. Write "framed from the chest up, with space above the head". "Move closer" beats the framing words. Give the reason in `close_view` when a closer face is needed.
- **Portrait films:** centre a speaker: "centred in the frame, the whole head inside with clear space on both sides". Show direction by where they look.
- **List everyone seen** in `visible_character_ids`, even small in a wide shot. Someone who is only described comes out as a stranger.
- **Name only who is there.** Leave out the names of people and rooms that this shot does not show, or they may appear.
- **Extras** described only in `action` have no steady face. Give them no lines.
- **Count, do not exclude:** "exactly 2 people on the bench", not "nobody else".
- **Two people at a table:** give each a side and a chair for the whole film, and a different wall behind each.
- **A face in a mirror** keeps the age of its picture. Start from a frame that already shows the older face.

## Words in the picture

- Quote the exact text in the shot that shows it: `the sign reads "Bakery"`. The mockup lists it as TXT.
- Keep badges and signs out of a character's or prop's description, which goes into every clip.
- Put shots with writing together in their own clip.
- A screen or sign without given words gets invented ones. Turn it away, or say it glows one deep colour, evenly lit and blank.
- Keep writing beside a person, never across the face. Split a long sentence into short quoted lines.
- Add numbers that change after the clip is made. See `eon guide screen-text`.

## Pictures

- Make one clear picture of each person (`eon guide image`): whole head, visible face, steady clothes. See `eon guide person`. Make each place without people.
- Keep places plain. A laptop in the picture and another in the words gives two laptops.
- A sign in the picture must already carry its exact words.
- A child's hands and body must be child-sized.
- `first_frame_asset_id` and `last_frame_asset_id` guide how a clip opens or ends. Neither is an exact copy, and two unrelated pictures melt into each other.

## Action

- Describe light, smoke, glow and other effects in words. Pictures only fix who and where.
- Say what happens in this shot only. "Cut from the kitchen" draws a kitchen.
- A `locked` shot does not pan, tilt or zoom.
- For a video on a screen, name the picture where it was first shown, as a prop.
