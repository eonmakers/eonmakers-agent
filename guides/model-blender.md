# A model script for Blender

Read `eon guide model-script` first. Copy all of this into a file that ends in `.py`. Change only the lines under `the model`.

```python
import bpy, sys, math

bpy.ops.wm.read_factory_settings(use_empty=True)

# ---- tools: leave these as they are
def paint(name, colour, metal=0.0, rough=0.6, glow=0.0, solid=1.0):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    rgb = [int(colour[i:i + 2], 16) / 255 for i in (1, 3, 5)]
    rgb = [v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4 for v in rgb]
    look = m.node_tree.nodes["Principled BSDF"].inputs
    look["Base Color"].default_value = look["Emission Color"].default_value = (*rgb, 1)
    look["Metallic"].default_value = metal
    look["Roughness"].default_value = rough
    look["Emission Strength"].default_value = glow
    look["Alpha"].default_value = solid
    return m

def part(name, material, round=0.0, on=None):
    """Finish the thing that was added last."""
    o = bpy.context.object
    o.name = o.data.name = name
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    o.data.materials.append(material)
    if round:
        b = o.modifiers.new("round", "BEVEL")
        b.width, b.segments = round, 3
    bpy.ops.object.shade_smooth_by_angle(angle=math.radians(40))
    o.parent = on
    return o

def group(name, at):
    o = bpy.data.objects.new(name, None)
    o.location = at
    bpy.context.collection.objects.link(o)
    return o

def cut(target):
    """Take the thing that was added last out of the target."""
    hole = bpy.context.object
    m = target.modifiers.new("cut", "BOOLEAN")
    m.object, m.solver = hole, "EXACT"
    bpy.context.view_layer.update()
    bpy.context.view_layer.objects.active = target
    bpy.ops.object.modifier_move_to_index(modifier="cut", index=0)
    bpy.ops.object.modifier_apply(modifier="cut")
    bpy.data.objects.remove(hole)

def flat(outline, depth, at):
    """An outline of (x, height), made thick towards the back."""
    n = len(outline)
    points = [(x, y, z) for y in (0, depth) for x, z in outline]
    faces = [range(n), range(2 * n - 1, n - 1, -1)] + [(i, i + n, (i + 1) % n + n, (i + 1) % n) for i in range(n)]
    mesh = bpy.data.meshes.new("flat")
    mesh.from_pydata(points, [], [list(f) for f in faces])
    o = bpy.data.objects.new("flat", mesh)
    bpy.context.collection.objects.link(o)
    o.location = at
    bpy.ops.object.select_all(action="DESELECT")
    o.select_set(True)
    bpy.context.view_layer.objects.active = o

add = bpy.ops.mesh

# ---- the model
steel = paint("steel", "#445566", 0.8, 0.3)
brick = paint("brick", "#aa7755")
lamp = paint("lamp", "#ffee88", glow=1)

add.primitive_cube_add(size=1, location=(0, 0, 1), scale=(3, 0.2, 2))
wall = part("wall", brick, round=0.02)
add.primitive_cube_add(size=1, location=(0.7, 0, 0.8), scale=(0.8, 1, 1.7))
cut(wall)
hinge = group("door", (0.3, 0, 0))
add.primitive_cube_add(size=1, location=(0.4, 0, 0.8), scale=(0.8, 0.06, 1.6))
part("door-panel", steel, round=0.01, on=hinge)
for i in range(4):
    add.primitive_cylinder_add(vertices=16, radius=0.05, depth=1, location=(-1.5 + i, -1, 0.5))
    part(f"post-{i}", steel)
add.primitive_uv_sphere_add(segments=24, ring_count=12, radius=0.12, location=(0.7, -0.25, 1.75))
part("bulb", lamp)
flat([(-1.7, 0), (1.7, 0), (0, 0.8)], 0.6, (0, -0.3, 2))
part("roof", brick)

# ---- save: leave this as it is
bpy.ops.export_scene.gltf(filepath=sys.argv[-1], export_format="GLB", export_apply=True)
```

## How it works

Metres. **In Blender X is right, Z is up, and the front looks towards −Y.** The saved file is turned for three.js by itself: Y up, front +Z. Do not turn it yourself. The ground is Z 0. A place is the middle of the part.

1. Add one thing with `add.primitive_…_add`: `cube`, `cylinder`, `cone` (`radius1`, `radius2`), `uv_sphere`, `torus` (`major_radius`, `minor_radius`).
2. Call `part(name, material)` straight after it. `round` rounds the edges, by up to a quarter of the thinnest side.
3. For a hole, add a thing that is thicker than the wall, and call `cut(wall)` in place of `part`.

`rotation=(0, math.radians(90), 0)` lays a cylinder along X, as for a wheel. A place that is `on` a group is measured from that group.

## If it fails

- **"has no attribute"** or **"keyword … unrecognized"**: that name is from another version. Use the calls above.
- **`cut` leaves the part empty or whole**: the hole must go right through, and no two faces may lie in the same place.
- **A part has the wrong name or colour**: `part` was not called straight after adding it.
