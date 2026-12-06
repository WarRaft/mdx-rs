# mdx-rs

Reader and writer for Warcraft III models, `.mdx`. A library and a small
CLI; the [wc3-rs](../wc3-rs) World Editor draws cliffs, doodads and units
with it.

Every model of the game's archives (1.26a: 3320 files) reads and writes
back byte for byte.

## Format

`MDLX`, then chunks to the end of the file, each a four-letter tag, a
`u32` size and that many bytes. Little-endian; strings have a fixed
length (80 bytes for a name, 260 for a path), zeros after the text.

| chunk  | what                                                       | read as |
|--------|------------------------------------------------------------|---------|
| `VERS` | the version: 800 (classic), 900, 1000, 1100 and later (Reforged) | `Chunk::Version` |
| `MODL` | name, animation file, extent, blend time                   | `Info` |
| `SEQS` | animations, 132 bytes each: name, frames, speed, flags, rarity, sync point, extent | `Sequence` |
| `GLBS` | global sequences' lengths                                  | `u32`s |
| `MTLS` | materials, each after its size (counting itself): priority plane, flags, the shader's name (900 and 1000 only), `LAYS` and its layers | `Material`, `Layer` |
| `TEXS` | textures, 268 bytes each: replaceable id, path, flags      | `Texture` |
| `GEOS` | geosets, each after its size: `VRTX` `NRMS` `PTYP` `PCNT` `PVTX` `GNDX` `MTGC` `MATS` (each tag, count, items), material, selection group and flags, LOD and its name (after 800), extent, sequence extents, `TANG` and `SKIN` (1100 on), `UVAS` and its `UVBS` sets | `Geoset` |
| `PIVT` | the nodes' pivots                                          | `[f32; 3]`s |
| `GEOA` | geoset animations, each after its size: alpha, flags, colour, geoset; its tracks (`KGAO` alpha, `KGAC` colour) as bytes, each read on demand (`alpha_track`, `color_track`; `Model::shown`: is a geoset shown at the start of Stand) | `GeosetAnimation` |
| `BONE` | bones: a node each (after its size: name, object id, parent, flags, its tracks `KGTR` translation, `KGRT` rotation, `KGSC` scaling: count, interpolation, global sequence, keys with tangents for Hermite and Bezier), then its geoset and geoset animation | `Bone`, `Node`, `Track` |
| `HELP` | helpers: nodes alone | `Node` |
| `LITE` | lights (up to version 1100; a later one's are kept as bytes), each after its size: its node (it turns a directional light), its kind (0 omni, 1 directional, 2 ambient), attenuation, colour (red, green, blue; a colour track's keys blue, green, red, as the game reads them — Waric's `MDLX_GetAnimatedColor`; the MDL text has all of them blue first) and intensity, its ambient colour and intensity; its tracks (`KLAS` `KLAE` `KLAC` `KLAI` `KLBC` `KLBI` `KLAV`) in order | `Light` |
| `PRE2` | particle emitters, each after its size: its node, speed, variation, latitude, gravity, life span, emission rate, length, width, filter mode, rows, columns, head or tail, tail length, time middle, three segments' colours, alphas and scaling, the head's and tail's cells (start, end, repeat; before and after the middle), texture, squirt, priority plane, replaceable id; its tracks (`KP2S` `KP2R` `KP2L` `KP2G` `KP2E` `KP2N` `KP2W` `KP2V`) in order | `Emitter2` |
| `RIBB` | ribbon emitters, each after its size: its node, height above and below, alpha, colour (RGB), life span, texture cell, segments a second, rows, columns, material, gravity; its tracks (`KRHA` `KRHB` `KRAL` `KRCO` `KRTX` `KRVS`) in order | `Ribbon` (`number`, `color`, `slot` tracks) |
| others | `ATCH`, `EVTS`, `CLID`, `CAMS`, `TXAN`, `CORN`, `FAFX`, `BPOS` ... | their bytes, as they are |

A layer's first six fields (filter mode, shading, texture, texture
animation, coordinate set, alpha) are the same in every version; what
follows them (emissive gain, fresnel, 1100's textures by slot, the
tracks) is kept as bytes.

A model's texture with an empty path and a replaceable id is the game's
own: 1 team colour, 2 team glow, 11 the cliff's texture (the cliff
models), 31-37 the trees'.

`Model::extras`: the nodes of the chunks kept as bytes, read:
attachments (`ATCH`: name, path, id), events (`EVTS`: their frames),
collision shapes (`CLID`: box, plane, sphere, cylinder; corners or
middle, radius); `Model::cameras` (`CAMS`: position, target, field of
view, clips).

## Saving as classic

`convert::to_classic`: a Reforged model (900 on) as the classic game
reads it (800), as WhiteoutFlakes' and Retera's Save As: each layer its
diffuse texture (an HD layer's other slots dropped, its emissive and
fresnel too, its texture and alpha tracks kept), the further levels of
detail deleted, the tangents dropped, the skin made matrix groups (the
weights the same each; more than 256 sets of bones: each vertex's two
heaviest, else its heaviest), cameras without Reforged's variant, the
chunks classic hasn't (`CORN`, `FAFX`, `BPOS`, a later version's
`LITE`) left out; what was left out said. Every HD model of the game's
storage (5607) saves and reads back (`convert.test.rs`, `CASC_GAME`).
Its texture paths stay Reforged's: the classic game hasn't those files.

`convert::to_reforged`: a classic model in Reforged's format (1100), as
Blizzard keeps its classic models in Reforged's storage (their SD ones,
version 1800): each layer its texture in slot 0 with the legacy shader
(`Shader_SD_Legacy`, drawn as in classic), emissive gain 1, no fresnel,
its texture's and alpha's tracks kept; each geoset of level of detail 0;
no tangents or skin. Every classic model of 1.26's files (3264) converts,
reads back, and back to classic has its materials as they were
(`convert.test.rs`, `WAR3_EXTRACT`).

## Editing

`edit::apply(model, op)`: one operation, as Retera's Model Studio's
actions do it, on the whole model; what it did said back, what can't be
done an error and the model as it was. What refers to what's changed is
kept right: a geoset deleted takes its geoset animations, the bones'
geosets and animations after it renumbered; an animation deleted takes
the geosets' extents of it. `SetModel`, `SetTexture`, `SetMaterial`,
`SetLayer` (filter mode, texture, alpha, unshaded, two-sided),
`SetSequence` (name, interval, move speed, rarity, looping),
`DeleteSequence`, `RenameNode`, `DeleteGeoset`, `Scale` (vertices,
pivots, extents, translation keys and their tangents), `Translate`,
`RecalculateExtents` (a geoset's box of its vertices; the model's and
its animations' of them all, the radius half the diagonal). The keys of
a node's translation, rotation and scaling: `SetKey` (a key at a frame
set or added in frame order; the track made, linear, when the node
hasn't one; a rotation given as Euler degrees about X, Y, then Z, or a
quaternion; a Hermite or Bezier key without tangents gets its value's),
`DeleteKey`, `SetTrack` (interpolation: a Hermite or Bezier track's
keys get tangents, a linear one's lose them; the global sequence),
`DeleteTrack`. The skeleton: `AddBone` (its object id the next after
every node and pivot, those of the chunks kept as bytes too; its pivot
at that id; `BONE` and `PIVT` made in their places when the model has
none), `SetParent` (none: at the top; a node never under itself),
`SetPivot`. `Rig`: a geoset's vertices (all, by index, in a box, or
those a node moves) given to bones or helpers: their matrix group the
one of exactly those (found, or added), the groups no vertex has any
longer taken out and the rest renumbered (256 at most); a Reforged
geoset's skin set too, 4 bones at most, the weights given (or the
same) shared out of 255.

A Reforged geoset's skin (`SKIN`, a byte each up to 1300, two from
1400): each vertex's four bones and weights, each bone a place in the
geoset's matrices (`MATS`), not a node id. Checked on the storage's
4954 HD models (`lib.test.rs`, `CASC_GAME`): no bone past the matrices,
and wherever reading it as a node id agrees with the vertex's matrix
group, reading it through `MATS` does too (and more often).
`Geoset::skin_of` gives the bones as node ids (through `MATS`),
`skin_raw` as the file has them; `set_skin_nodes` writes node ids as
places (one the matrices haven't added: a group of its own). `Rig`,
`ImportGeoset` read the skin by node before the matrices change and
write it again after; `DeleteNode` leaves a skinned geoset's matrices
where they are (its heir in its place). On the HD unit models: a vertex
rigged, a bone deleted, every other vertex's bones as they were.

Imports from another model of the same version (Retera's
`ImportPanel`): `ImportGeoset` takes a geoset with a material of its
own (its layers' textures found among the model's by path and
replaceable id, or added; Reforged's slot textures too; a texture
animation left off, an animated texture refused) and its vertices' bones
by name (`BoneMatch::ByName`: the missing ones an error, or added with
their parents, at their pivots, without keys) or all to one bone
(`BoneMatch::To`); its matrix groups and skin by this model's ids, its
extents one per animation. `ImportSequence` takes an animation: after
the model's last (rounded up to a hundred, a hundred on) or at `start`
(never over another), the translation, rotation and scaling keys of the
nodes of the same names within it moved there, with keys at its start
and end where it had none (the value there, linearly between the keys
about it; a rotation's normalized), the keys this model had there
replaced; a global sequence's tracks left as they are; the nodes this
model hasn't named. Neither takes geoset animations (visibility).

The geometry: `SplitGeoset` (the triangles all of whose vertices are
picked into a geoset of their own: their vertices, normals, texture
coordinates, groups, tangents and skin copied, both geosets' unused
vertices left out and their extents made again, its geoset animation
copied); `AddTeamColor` (Retera's way: a material of its own whose first
layer is team colour, replaceable id 1, unshaded, two-sided as the old
first layer, which is blended over it when it was opaque; under some
triangles, split off first; not for HD materials, whose team colour is
a slot); `FlipNormals` (and the triangles' winding when asked);
`RecalculateNormals` (each vertex's normal its triangles' summed by
area; at a seam, vertices at the same place to a thousandth, the other
side's triangles counted when they turn less than the angle from it;
checked on the game's Footman: within 0.85 to 0.99 of Blizzard's on
average). Triangles only (a geoset of strips or fans is refused).
`TransformVertices` (picked vertices scaled, turned by Euler degrees
about X, then Y, then Z, and moved, about a point or their box's
middle; their normals turned with them, by the inverse scale) and
`DeleteVertices` (their triangles, and the vertices none has any
longer).

Materials and textures: `AddTexture` (a file or the game's replaceable
one), `AddMaterial` (a copy of one, or of version 800 a new one of a
texture), `AddLayer` (on top; its later fields as the top one's; not an
HD material's), `DeleteLayer` (never the last), `SetGeosetMaterial`.

A geoset's visibility: `SetGeosetAlpha` (all through, or a key at a
frame: the geoset animation and its `KGAO` made when it has none, not
interpolated; the first key in its animation gets one at the
animation's start, the alpha as it was, as a key alone holds all
through an animation in the game), `DeleteGeosetAlphaKey`;
`GeosetAnimation::set_tracks`. `ImportGeoset` brings the geoset's
visibility: its animation, its keys of each of the other model's
animations moved to this one's of the same name.

Particle emitters (`PRE2`): `SetEmitter` (every static field, its
segments' colours as red, green, blue; a field a track animates keeps
its keys, said), `AddEmitter` (under a node at a point, as another or a
new white puff; its id the next).
Ribbon emitters (`RIBB`): `SetRibbon` (heights, alpha, colour, life,
texture cell, segments a second, cells, material, gravity; keyed ones
said), `AddRibbon` (as another, or a white one of the first material).
Texture animations (`TXAN`, kept as bytes; `Model::texture_animations`
reads them, `set_texture_animations` writes them, byte for byte as the
game's): added (empty or as another), deleted (the layers with it none,
later ones renumbered), their keys and tracks set; a layer's by
`SetLayer`'s `texture_animation`.

Lights (`LITE`): `SetLight` (kind, attenuation, colours and intensities,
Reforged's shadows and falloff by the version; keyed ones said),
`AddLight` (as another, or a white omnidirectional one).

Attachment points (`ATCH`, kept as bytes; `Model::attachments` reads
them, `set_attachments` writes them, byte for byte as the game's):
`SetAttachment` (renamed, the model on it, its parent, its pivot),
`AddAttachment` (under a node at a point; its ids the next).

Cameras (`CAMS`, kept as bytes; `Model::camera_bytes` and
`set_camera_bytes`, byte for byte as the game's): `SetCamera` (its name,
position, target, field of view, near, far; its tracks kept),
`AddCamera` (as another or anew), `DeleteCamera`.

Nodes deleted: `DeleteNode` (any node by name, the chunks kept as bytes'
too; `Model::renumber_nodes` makes every node after it one less in the
parents, pivots, `BPOS`, the geosets' matrices and skin; what was under
it under its parent; a bone vertices are bound to only with `rebind`,
they then its parent's). Checked on the game's models: each one's middle
node deleted, the ids one each still, read back as written.

Animations: `AddSequence` (empty, or a copy of another: `Model::copy_frames`
copies every key of its frames, of every track the model has, the
chunks kept as bytes' too, and the events' frames; each geoset an extent
for it).

`edit::json` (the feature `json`): an operation from its JSON, the names
and fields wc3-mcp's `mdx_edit` says, for it and the model viewer alike.

`mdl::semantic_tokens`: MDL's highlighting, line by line: a line's first
word a section or key block when the line opens one (`Geoset {`,
`Translation 2 {`), else a field (`FilterMode Blend,`), or a flag when
alone (`Unshaded,`, `Hermite,`); `static` a keyword; a value's word an
enum member; numbers (frames too), strings, `//` comments. wc3-mcp's
`mdx_edit` gives them to a model on disk, `mdx_write` takes MDL text.

## MDL

The text form (`mdl::parse`, `mdl::to_mdx`; `parse_file` takes either,
by `MDLX`): read into the binary file, then read as one, so a model's
fields are the same whichever it came from. Sections and fields as
HiveWE and Retera's Model Studio read them, versions 800 to 1800: every
chunk above, and `TextureAnims`, `Attachment`, `ParticleEmitter`,
`ParticleEmitterPopcorn`, `Camera`, `EventObject`, `CollisionShape`,
`FaceFX`, `BindPose`, `Glider` into their chunks' bytes. A field or
section it doesn't know is an error at its line (`line 3: Geoset: no
field ...`).

- A static colour (`static Color`: a geoset animation's, a light's, a
  ribbon's, a particle emitter's segments and popcorn's) is written the
  other way round from the binary file's (Retera's Model Studio); an
  animated colour's keys the same way.
- A geoset animation with a colour gets flag 2 (the colour applies).
- Before 1100, a layer has one texture; an HD material's layer (900,
  1000) is one a texture. From 1100 a layer's `static TextureID`s are its
  slots in order (`TextureID 3 <= 1`: slot 1).
- A node without `ObjectId` takes one more than the last node's.

Every `.mdl` of the maps at hand reads (Castle Revival's 30: test
`mdl::tests::corpus`, `MDL_CORPUS`), and its binary form writes back
the same.

**Written** (`mdl::to_mdl`): every chunk above, every field (a static
value always, its track too when there is one; the tracks in the file's
order, which differs from model to model: the text keeps it, and the
reader writes them in the text's), so the text reads back into the
file's bytes: every model of 1.26a's archives (3320) and of a
Reforged install (3.0.1: 15090, versions 800 to 1800) through text and
back the same (`mdl::tests::every_game_model_through_text`, `MDX_GAME`,
`CASC_GAME`). Reforged's: a camera's size's top byte its `Variant`
(with 1 or 2, twelve bytes after its clips the game reads past:
`Reserved`); a layer's old texture field from 1100 is 0 in the game's
files (`LegacyTextureID` when it isn't); popcorn emitters' life span and
speed animated (`KPPL`, `KPPS`); a node's flags no word says (a helper
flagged a bone, as some maps' models are: the game reads them) are
`NodeFlags <bits>`, a node's kind bit missing (its section sets it)
`NodeFlagsUnset <bits>`; a geoset animation's flags the words don't say
(bits past 1 and 2, a colour without its flag) `GeosetAnimFlags <bits>`;
faces in groups, each its own block of its kind (`Triangles`,
`TriangleStrip`, `TriangleFan`, `Quads` ...); an empty chunk
`EmptyChunk "PREM",`. A fixed field (a name, a path, a 900/1000
material's shader) holds what was there before when a shorter text was
written over a longer one, or a mark: what's after its first zero, to its
last byte that isn't, is kept as `"Ghost Strike" + "\0{252}PDR"`
(printable characters as they are, `\0` a zero, `\0{N}` N of them,
`\xNN` any other byte). All 146 models of a protected map (Last Guards)
through text and back the same, every string field given such a rest
too. What the text can't say is an error, not a loss: a name with `"`.

Next: the other nodes (`ATCH`, `EVTS` ...) read into fields and their
tracks.

## Library

```rust
let model = mdx_rs::parse(&std::fs::read("CliffsAAAB0.mdx")?)?;
for g in model.geosets() {
    println!("{} vertices, {} triangles", g.vertices.len(), g.faces.len() / 3);
}
let bytes = model.to_bytes()?; // as it was
```

## CLI

```sh
mdx-rs Footman.mdx   # read, write back, compare; what's in it (a .mdl too)
mdx-rs --mdl Footman.mdx   # its text form, MDL
```

## Tests

```sh
cargo test
MDX_GAME=<game folder> cargo test --release corpus -- --ignored
```

The corpus test reads every `.mdx` in the folder's `War3.mpq`,
`War3x.mpq` and `War3Patch.mpq`.
