# A model script for Godot

Read `eon guide model-script` first. Copy all of this into a file that ends in `.gd`. Change only the lines under `the model`. Indent with tabs.

```gdscript
extends SceneTree
var model = Node3D.new()
var solids = {}

# ---- the model
func make():
	var steel = paint("#445566", 0.8, 0.3)
	var brick = paint("#aa7755")
	var glass = paint("#9fc4d8", 0.0, 0.1, 0.0, 0.4)
	var lamp = paint("#ffee88", 0.0, 0.6, 1.0)

	var wall = add("wall", box(3, 2, 0.2), Vector3(0, 1, 0), brick)
	cut(wall, box(0.8, 1.6, 1), Vector3(0.7, 0.8, 0))
	add("window", box(0.9, 0.7, 0.05), Vector3(-0.8, 1.2, 0.1), glass)
	var hinge = group("door", Vector3(0.3, 0, 0))
	add("door-panel", box(0.8, 1.6, 0.06), Vector3(0.4, 0.8, 0), steel, Vector3.ZERO, hinge)
	for i in 4:
		add("post-%d" % i, cylinder(0.05, 1), Vector3(-1.5 + i, 0.5, 1), steel)
	add("bulb", ball(0.12), Vector3(0.7, 1.75, 0.25), lamp)
	add("roof", plate([[-1.7, 0], [1.7, 0], [0, 0.8]], 0.6), Vector3(0, 2, 0), brick)
	add("pot", spin([[0, 0], [0.2, 0], [0.3, 0.3], [0.25, 0.35], [0, 0.35]]), Vector3(-1.2, 0, 0.5), brick)
	add("handle", tube([[0.6, 0.7, 0.03], [0.6, 0.7, 0.1], [0.6, 0.9, 0.1], [0.6, 0.9, 0.03]], 0.015), Vector3.ZERO, lamp, Vector3.ZERO, hinge)

# ---- tools: leave these as they are
func _initialize():
	model.name = "model"
	root.add_child(model)
	await process_frame
	make()
	await process_frame
	for part in solids: part.mesh = solids[part].bake_static_mesh()
	var doc = GLTFDocument.new()
	var state = GLTFState.new()
	doc.append_from_scene(model, state)
	doc.write_to_filesystem(state, OS.get_cmdline_user_args()[0])
	quit()
func paint(colour, metal = 0.0, rough = 0.6, glow = 0.0, solid = 1.0):
	var m = StandardMaterial3D.new()
	m.albedo_color = Color(Color(colour), solid)
	m.metallic = metal
	m.roughness = rough
	m.emission_enabled = glow > 0
	m.emission = Color(colour) * glow
	if solid < 1: m.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	return m
func add(name, mesh, at, material, turn = Vector3.ZERO, on = model):
	var part = MeshInstance3D.new()
	part.material_override = material
	if mesh is Mesh: part.mesh = mesh
	else: solid(part).add_child(mesh)
	return place(part, name, at, turn, on)
func group(name, at, turn = Vector3.ZERO, on = model):
	return place(Node3D.new(), name, at, turn, on)
func place(part, name, at, turn, on):
	part.name = name
	part.position = at
	part.rotation_degrees = turn
	on.add_child(part)
	return part
func box(x, y, z):
	var m = BoxMesh.new()
	m.size = Vector3(x, y, z)
	return m
func cylinder(radius, height, top = radius, steps = 24):
	var m = CylinderMesh.new()
	m.bottom_radius = radius
	m.top_radius = top
	m.height = height
	m.radial_segments = steps
	m.rings = 0
	return m
func ball(radius, steps = 24):
	var m = SphereMesh.new()
	m.radius = radius
	m.height = radius * 2
	m.radial_segments = steps
	m.rings = steps / 2
	return m
func plate(outline, depth):
	var p = CSGPolygon3D.new()
	p.polygon = PackedVector2Array(outline.map(func(v): return Vector2(v[0], v[1])))
	p.depth = depth
	return p
func spin(outline, steps = 24):
	var p = plate(outline, 1)
	p.mode = CSGPolygon3D.MODE_SPIN
	p.spin_sides = steps
	p.smooth_faces = true
	return p
func tube(points, radius, steps = 8):
	var path = Path3D.new()
	path.curve = Curve3D.new()
	for p in points: path.curve.add_point(Vector3(p[0], p[1], p[2]))
	root.add_child(path)
	var ring = range(steps).map(func(i): return [radius * cos(TAU * i / steps), radius * sin(TAU * i / steps)])
	var p = plate(ring, 1)
	p.mode = CSGPolygon3D.MODE_PATH
	p.path_node = path.get_path()
	p.smooth_faces = true
	return p
func cut(part, hole, at):
	if part not in solids: solid(part).add_child(piece(part.mesh))
	var c = piece(hole)
	c.operation = CSGShape3D.OPERATION_SUBTRACTION
	c.transform = part.transform.affine_inverse() * Transform3D(Basis(), at)
	solids[part].add_child(c)
func piece(mesh):
	if mesh is not Mesh: return mesh
	var c = CSGMesh3D.new()
	c.mesh = mesh
	return c
func solid(part):
	solids[part] = CSGCombiner3D.new()
	root.add_child(solids[part])
	return solids[part]
```

## What each tool takes

Metres and degrees. **X is right, Y is up, and the front looks towards +Z**, the same as in three.js. The ground is Y 0. A place is the middle of the part.

| Tool | Meaning |
|---|---|
| `add(name, mesh, at, material, turn, on)` | One part. `turn` and `on` may be left out |
| `group(name, at)` | A turning point. Parts `on` it are placed from there, and turn with it |
| `box(x, y, z)`, `ball(radius)`, `cylinder(radius, height, top)` | `top` is the upper radius; 0 makes a cone |
| `plate(outline, depth)` | A flat outline [x, y], made thick. It goes back from its place, towards −Z |
| `spin(outline)` | An outline [distance from the middle, height], turned round: pots, wheels, domes. Start and end at distance 0 |
| `tube(points, radius)` | A pipe through points |
| `cut(part, mesh, at)` | A hole. Make the mesh thicker than the wall. `at` is measured as for the part |
| `paint(colour, metal, rough, glow, solid)` | All from 0 to 1. Glass has `solid` 0.4 |

A wheel is a cylinder with `turn` `Vector3(0, 0, 90)`. To repeat, use `for i in 8:` and give each its own name, as in the example.

## If it fails

- **"Expected indented block"** or **"Unindent"**: use tabs only, never spaces.
- **"Too few arguments"**: compare the call with the table.
- **"Nonexistent function"**: only the tools above and Godot 4 names exist.
