# mdx-rs

Models: `.mdx` read and written byte for byte, MDL text both ways,
classic ↔ Reforged conversion, and editing operations (as Retera's Model
Studio does them). The [wc3-rs](../wc3-rs) World Editor draws cliffs,
doodads and units with it; wc3-mcp's `mdx_*` tools and the model viewer
use `edit`.

## At a glance

- **Code:** `src/lib.rs` (`parse`, `Model`, chunks, `extras`, `cameras`,
  `shown`, `Geoset::skin_of`/`skin_raw`/`set_skin_nodes`,
  `renumber_nodes`, `copy_frames`), `mdl.rs` (`parse`, `to_mdx`,
  `parse_file`, `semantic_tokens`), `mdl.write.rs` (`to_mdl`),
  `convert.rs` (`to_classic`, `to_reforged`), `edit.rs` (`apply`),
  `edit.json.rs` (feature `json`: ops from JSON, wc3-mcp's `mdx_edit`
  names), `parts.rs` (the asset store's: `parts`, `files`, `rewrite`,
  `undress`, `dress`,
  `alike`), `view.rs` (a model as a page draws it: `draw`, `only`,
  `still`, `encode_objects`, the wc3-rs editor's `OBJECTS` body;
  `view.anim.rs` its animation baked, `view.particles.rs`; the editor
  and WarRaft's viewer share it), `main.rs`.
- **Build / test:** `cargo test`; `MDX_GAME=<game folder> cargo test
  --release corpus -- --ignored` (every `.mdx` in War3.mpq, War3x.mpq,
  War3Patch.mpq); `CASC_GAME` (Reforged storage), `WAR3_EXTRACT`,
  `MDL_CORPUS`.
- **CLI:** `mdx-rs Footman.mdx` (read, write back, compare, summary; a
  `.mdl` too); `--mdl` (its MDL).
- **References:** HiveWE and Retera's Model Studio (MDL, edits,
  `ImportPanel`), WhiteoutFlakes (`../WhiteoutFlakes-master`, Save As
  classic), Waric (`MDLX_GetAnimatedColor`).

## Rules

- **A model's parts are hashed apart** (`parts`, the asset store's
  "like this": website-rs README "Asset store"): each item's MDX bytes
  written alone (a geoset, a material, a sequence, a texture by its path
  without case or `/`, an item of a chunk kept as bytes; bones, helpers
  and pivots one `skeleton`), so MDL and MDX give the same; coarse ones
  beside (`geoset_shape`: vertex count and box to a unit,
  `sequence_shape`: name and length); `motion`: what a sequence shows
  whatever it's called (its length, the keys of the bones moving in it,
  from its start). `files`/`rewrite`: the textures'
  paths and particle emitters' (`PREM`) models'. Checked on every 1.26a
  model (`parts::tests::corpus`: 3320, 8465 names).
- **A model without the paths it names** (`undress`; `dress` writes them
  in, by the place: a texture's number, an emitter's): the store's key of
  a model is of its bytes so, and only the paths are taken out.

- **Byte for byte:** every 1.26a model (3320) reads and writes back; every
  model of 1.26a and of a Reforged install (3.0.1: 15090, versions
  800–1800) goes through MDL text and back the same
  (`mdl::tests::every_game_model_through_text`); all 146 models of a
  protected map (Last Guards) too.
- **Chunks not understood are kept as bytes;** some of them are read on
  demand and written back byte for byte (`ATCH`, `EVTS`, `CLID`, `CAMS`,
  `TXAN`).
- **MDL is read into the binary, then read as one,** so a model is the
  same whichever it came from. An unknown field or section is an error at
  its line (`line 3: Geoset: no field ...`); what the text can't say is an
  error, not a loss (a name with `"`).
- **Colours:** a light's colour track keys are blue, green, red as the
  game reads them (Waric); MDL writes every colour (static and keys)
  blue first, the other way round from the binary (Retera).
- **Skin bones are places in `MATS`, not node ids** (checked on 4954 HD
  models: never past the matrices; reading through `MATS` agrees with the
  matrix group wherever a node-id reading does, and more often).
  `Rig`/`ImportGeoset` read the skin by node before matrices change and
  write it after; `DeleteNode` leaves a skinned geoset's matrices in place
  (its heir in its place).
- **Edits keep references right:** one operation on the whole model; what
  it did said back; what can't be done is an error and the model as it
  was. Deleting renumbers what follows (geoset animations, bones' geosets,
  sequence extents, node ids in parents, pivots, `BPOS`, matrices, skin).
- Replaceable textures (empty path + id): 1 team colour, 2 team glow, 11
  the cliff's texture, 31–37 trees'.

## Status

Next: the other nodes (`ATCH`, `EVTS` …) read into fields and tracks.

## Reference: binary

`MDLX`, then chunks: a tag, u32 size, bytes. Little-endian; names 80
bytes, paths 260, zero-padded.

| chunk  | what | read as |
|--------|------|---------|
| `VERS` | 800 classic; 900, 1000, 1100+ Reforged | `Chunk::Version` |
| `MODL` | name, animation file, extent, blend time | `Info` |
| `SEQS` | 132 bytes each: name, frames, speed, flags, rarity, sync point, extent | `Sequence` |
| `GLBS` | global sequence lengths | `u32`s |
| `MTLS` | each after its size (incl. itself): priority plane, flags, shader name (900, 1000 only), `LAYS` and layers | `Material`, `Layer` |
| `TEXS` | 268 bytes each: replaceable id, path, flags | `Texture` |
| `GEOS` | each after its size: `VRTX` `NRMS` `PTYP` `PCNT` `PVTX` `GNDX` `MTGC` `MATS` (tag, count, items), material, selection group and flags, LOD and name (after 800), extent, sequence extents, `TANG` and `SKIN` (1100+), `UVAS` and its `UVBS` | `Geoset` |
| `PIVT` | node pivots | `[f32; 3]`s |
| `GEOA` | each after its size: alpha, flags, colour, geoset; tracks `KGAO` alpha, `KGAC` colour as bytes, read on demand (`alpha_track`, `color_track`) | `GeosetAnimation` |
| `BONE` | a node (after its size: name, object id, parent, flags, tracks `KGTR`, `KGRT`, `KGSC`: count, interpolation, global sequence, keys with tangents for Hermite/Bezier), then geoset and geoset animation | `Bone`, `Node`, `Track` |
| `HELP` | nodes alone | `Node` |
| `LITE` | ≤1100 (later kept as bytes), each after its size: node (turns a directional light), kind (0 omni, 1 directional, 2 ambient), attenuation, colour and intensity, ambient colour and intensity; tracks `KLAS` `KLAE` `KLAC` `KLAI` `KLBC` `KLBI` `KLAV` | `Light` |
| `PRE2` | each after its size: node, speed, variation, latitude, gravity, life span, emission rate, length, width, filter mode, rows, columns, head/tail, tail length, time middle, three segments' colours, alphas, scaling, head and tail cells (start, end, repeat; before and after middle), texture, squirt, priority plane, replaceable id; tracks `KP2S` `KP2R` `KP2L` `KP2G` `KP2E` `KP2N` `KP2W` `KP2V` | `Emitter2` |
| `RIBB` | each after its size: node, height above/below, alpha, colour (RGB), life span, texture cell, segments/s, rows, columns, material, gravity; tracks `KRHA` `KRHB` `KRAL` `KRCO` `KRTX` `KRVS` | `Ribbon` |
| others | `ATCH`, `EVTS`, `CLID`, `CAMS`, `TXAN`, `CORN`, `FAFX`, `BPOS` … | bytes |

- A layer's first six fields (filter mode, shading, texture, texture
  animation, coordinate set, alpha) are the same in every version; the
  rest (emissive gain, fresnel, 1100's slot textures, tracks) kept as
  bytes.
- `extras`: attachments (`ATCH`: name, path, id), events (`EVTS`:
  frames), collision shapes (`CLID`: box, plane, sphere, cylinder; corners
  or middle, radius); `cameras` (`CAMS`: position, target, fov, clips),
  `camera_tracks` (what moves them; `view::anim::camera`: where one is at
  each frame).
- `SKIN`: a byte per entry up to 1300, two from 1400; each vertex's four
  bones and weights.

## Reference: MDL

`mdl::parse`/`to_mdx`/`to_mdl`; sections and fields as HiveWE and Retera
read them, 800–1800: every chunk above, plus `TextureAnims`, `Attachment`,
`ParticleEmitter`, `ParticleEmitterPopcorn`, `Camera`, `EventObject`,
`CollisionShape`, `FaceFX`, `BindPose`, `Glider` into their chunks' bytes.
Every `.mdl` at hand reads (Castle Revival's 30) and writes back.

- A geoset animation with a colour gets flag 2. Before 1100 a layer has
  one texture (a 900/1000 HD layer is one); from 1100 a layer's `static
  TextureID`s are its slots in order (`TextureID 3 <= 1`: slot 1). A node
  without `ObjectId` takes the last node's + 1.
- **Written:** every field (a static value always, its track too when
  there is one); tracks in the file's order (it varies by model: the text
  keeps it).
- **Reforged details:** a camera size's top byte is its `Variant` (1 or 2:
  twelve more bytes after the clips, `Reserved`); a layer's old texture
  field from 1100 is 0 (`LegacyTextureID` when not); popcorn life span and
  speed animated (`KPPL`, `KPPS`).
- **Odd bits kept:** node flags no word says (a helper flagged a bone:
  the game reads them) `NodeFlags <bits>`; a kind bit missing
  `NodeFlagsUnset <bits>`; geoset animation flags beyond words
  `GeosetAnimFlags <bits>`; faces in groups, each its own block
  (`Triangles`, `TriangleStrip`, `TriangleFan`, `Quads` …); an empty chunk
  `EmptyChunk "PREM",`.
- **Fixed-length strings' rest:** what's after the first zero up to the
  last non-zero byte (a shorter text written over a longer, or a mark) is
  kept: `"Ghost Strike" + "\0{252}PDR"` (printable as is, `\0`, `\0{N}`,
  `\xNN`).
- **Highlighting** (`semantic_tokens`, line by line): a first word opening
  a block (`Geoset {`, `Translation 2 {`) section/key; else a field
  (`FilterMode Blend,`) or a lone flag (`Unshaded,`, `Hermite,`); `static`
  keyword; value words enum members; numbers, strings, `//` comments.

- **A chunk no section is for** (a tool's: Edemium's CrusaderSword.mdx has
  `MDVI`; the game skips one with a warning, 0x6F78EFDE): `Chunk "MDVI" {
  "0100…", }`, its bytes in hex, 32 a line; written back right after the
  chunk before it in the text.
- **A light's kind without a name** (Edemium's LaserStrike.mdx has 512,
  the light node's flag; the game keeps any, 0x6F7A15CD): `LightType 512,`.
- **Collision shapes as the game reads them** (`collision_layout`; 1.26's
  0x6F793950): in version 800, 1 a vertex and the next one's x and y, 3 a
  vertex's x and y alone (Edemium's Glow.mdx), written `{ 100, 100 }`; a
  kind without a name `ShapeType n,`. Reforged's as they were (1 two
  vertices, 3 two and a radius).
- **Baked colours and alphas** (`view.anim.rs`): a layer's alpha track
  (`KMTA`) goes as a texture animation of its own (`fading_layers`); a
  geoset's colour track with no key in the animation is black, an
  alpha's 1, as the game has them.
- **A layer's texture changing** (`KMTF`, `anim::flipbook`): a texture a
  frame, each key held to the next; the renderer binds the frame's. One on
  a global sequence, an animation shown alone (`only`): where it'd be with
  those before it played in turn. The Arthas and Illidan cinematic's
  shadows are so: the loop is the film's 41.4 s, `Scene05Shadow…` begins
  with the animation 05 to the millisecond, `Scene08Shadow…` with 08.
- **A layer's filter mode without a name** (above 6: a tool's leavings,
  Edemium's BlackHole.mdx has 12257548; the game reads any as it is,
  0x6F7A85C0): its number, `FilterMode 12257548,`, read back so. Drawn as none
  (`view`): 0x6F5103F0 turns a layer's mode into the game's own (0, 1,
  2, 3, 3, 4, 5: additive and add alpha the same), any other into 0.

## Reference: conversion

- **`to_classic`** (900+ → 800, as WhiteoutFlakes' and Retera's Save As):
  each layer its diffuse texture (HD slots, emissive, fresnel dropped;
  texture and alpha tracks kept); further LODs deleted; tangents dropped;
  skin → matrix groups (equal weights; over 256 bone sets: each vertex's
  two heaviest, else its heaviest); cameras without the variant; `CORN`,
  `FAFX`, `BPOS`, later `LITE` left out; what was left out said. Texture
  paths stay Reforged's (the classic game lacks them). All 5607 HD models
  save and read back.
- **`to_reforged`** (→ 1100, as Blizzard keeps classic models in Reforged,
  their SD 1800): each layer its texture in slot 0 with
  `Shader_SD_Legacy`, emissive gain 1, no fresnel, tracks kept; geosets
  LOD 0; no tangents or skin. All 3264 classic models convert, read back,
  and return to classic with materials as they were.

## Reference: edit operations (`edit::apply`)

- **Model, materials:** `SetModel`, `SetTexture`, `SetMaterial`,
  `SetLayer` (filter mode, texture, alpha, unshaded, two-sided, texture
  animation), `AddTexture` (file or replaceable), `AddMaterial` (copy, or a
  new 800 one of a texture), `AddLayer` (on top, later fields as the top's;
  not HD), `DeleteLayer` (never the last), `SetGeosetMaterial`.
- **Sequences:** `SetSequence` (name, interval, move speed, rarity,
  looping), `DeleteSequence` (takes geosets' extents of it),
  `AddSequence` (empty or a copy: `copy_frames` copies every key of its
  frames in every track, bytes chunks' too, and events; each geoset an
  extent).
- **Geometry:** `DeleteGeoset` (takes its geoset animations; later ones
  renumbered), `Scale` (vertices, pivots, extents, translation keys and
  tangents), `Translate`, `RecalculateExtents` (geoset box of vertices;
  model's and sequences' of all; radius half the diagonal), `SplitGeoset`
  (triangles with all vertices picked → own geoset, with normals, UVs,
  groups, tangents, skin; unused vertices dropped; extents remade;
  geoset animation copied), `AddTeamColor` (Retera's: a material whose
  first layer is team colour, id 1, unshaded, two-sided as the old first,
  blended over when it was opaque; split first if partial; not HD — there
  it's a slot), `FlipNormals` (and winding on request),
  `RecalculateNormals` (area-weighted; at seams — same place to a
  thousandth — the other side's triangles counted when within the angle;
  Footman: 0.85–0.99 of Blizzard's on average), `TransformVertices`
  (scale, Euler X→Y→Z degrees, move, about a point or the box's middle;
  normals by the inverse scale), `DeleteVertices` (their triangles, and
  vertices left unused). Triangles only (strips/fans refused).
- **Keys:** `SetKey` (set or insert in frame order; track made linear if
  missing; rotation as Euler X, Y, Z degrees or a quaternion; Hermite/
  Bezier keys without tangents get their value's), `DeleteKey`, `SetTrack`
  (interpolation: Hermite/Bezier keys get tangents, linear lose them;
  global sequence), `DeleteTrack`.
- **Skeleton:** `RenameNode`, `AddBone` (id after every node and pivot,
  bytes chunks' too; pivot at the id; `BONE`/`PIVT` made if missing),
  `SetParent` (none: top; never under itself), `SetPivot`, `DeleteNode`
  (any node; children to its parent; a bone with bound vertices only with
  `rebind`, they go to its parent; checked: each game model's middle node
  deleted, read back). `Rig`: vertices (all, by index, in a box, or a
  node's) given to bones/helpers — their matrix group exactly those (found
  or added), unused groups removed and renumbered (≤ 256); a Reforged
  geoset's skin too (≤ 4 bones, given or equal weights out of 255).
- **Imports** (same version, Retera's `ImportPanel`): `ImportGeoset` (own
  material; textures matched by path and replaceable id or added, slots
  too; texture animation left off, an animated texture refused; bones by
  name — `BoneMatch::ByName`, missing ones an error or added with parents
  at their pivots without keys — or `BoneMatch::To` one bone; matrix groups
  and skin by this model's ids; an extent per sequence; its visibility:
  its geoset animation, keys of same-named sequences moved over).
  `ImportSequence` (after the last, rounded up to a hundred plus a
  hundred, or at `start`, never overlapping; same-named nodes' T/R/S keys
  moved there, with keys at start and end where it had none — linear
  between neighbours, rotations normalized — replacing this model's keys
  there; global-sequence tracks untouched; nodes this model lacks named).
  Neither takes geoset animations.
- **Visibility:** `SetGeosetAlpha` (all through, or a key at a frame;
  animation and `KGAO` made if missing, not interpolated; the first key in
  a sequence gets one at its start with the old alpha, since a lone key
  holds through the sequence in the game), `DeleteGeosetAlphaKey`;
  `GeosetAnimation::set_tracks`.
- **Emitters, lights:** `SetEmitter` (every static field, segment colours
  as RGB; animated fields keep keys, said), `AddEmitter` (under a node at
  a point, as another or a white puff; next id); `SetRibbon`, `AddRibbon`
  (as another or white of the first material); `SetLight` (kind,
  attenuation, colours, intensities, Reforged shadows and falloff by
  version), `AddLight` (as another or white omni).
- **Bytes chunks:** texture animations (`texture_animations`,
  `set_texture_animations`: add, delete — layers with it get none, later
  renumbered — keys and tracks); attachments (`attachments`,
  `set_attachments`; `SetAttachment` rename, model, parent, pivot;
  `AddAttachment`); cameras (`camera_bytes`, `set_camera_bytes`;
  `SetCamera` name, position, target, fov, near, far, tracks kept;
  `AddCamera`, `DeleteCamera`).
