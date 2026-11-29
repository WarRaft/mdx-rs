//! Editing a model, as Retera's Model Studio's actions do: one operation
//! at a time on the whole model, what refers to what's changed kept
//! right (a geoset deleted: the geoset animations and bones that named it
//! and those after it; an animation deleted: the geosets' extents of it).
//! What each does is said back (`apply`'s `Ok`), what can't be done is an
//! error and changes nothing.
//!
//! - `SetModel`: the model's name, its blend time (`SetNameAction`,
//!   `SetBlendTimeAction`);
//! - `SetTexture`: a texture's path, replaceable id, wrap flags
//!   (`SetBitmapPathAction`, `SetBitmapReplaceableIdAction`,
//!   `SetBitmapWrap...`);
//! - `SetMaterial`, `SetLayer`: a material's priority plane; a layer's
//!   filter mode, texture, alpha, shading flags (`SetLayerFilterModeAction`,
//!   `SetLayerBitmapAction` ...);
//! - `AddTexture`, `AddMaterial`, `AddLayer`, `DeleteLayer`,
//!   `SetGeosetMaterial` (Retera's material editor): a texture (a file,
//!   or the game's replaceable one), a material (a copy of one, or a new
//!   one of a texture), a layer on top of a material's, one taken off
//!   (never its last), a geoset's material; HD materials' layers (1100
//!   on: textures by slot) aren't added;
//! - `SetSequence`, `DeleteSequence`: an animation's name, interval, move
//!   speed, rarity, looping (`SetAnimationNameAction`,
//!   `SetAnimationInterval...`, `SetAnimationRarityAction`,
//!   `SetAnimationNonLoopingAction`, `SetAnimationMoveSpeedAction`);
//! - `RenameNode`: a bone's, helper's, emitter's, light's, ribbon's name
//!   (`RenameBoneAction`);
//! - `DeleteGeoset`: a geoset and what refers to it (`DeleteAction`);
//! - `Scale`, `Translate`: the whole model (`StaticMeshScaleAction`,
//!   `StaticMeshMoveAction`): its vertices, pivots, extents, and on
//!   `Scale` the nodes' translation keys too;
//! - `SetKey`, `DeleteKey`, `SetTrack`, `DeleteTrack`: a node's
//!   translation, rotation or scaling keys (`AddKeyframeAction`,
//!   `SetKeyframeAction`, `DeleteAction` of a key, `AddTimelineAction`):
//!   a key at a frame set (the track made when it hasn't one, the keys
//!   kept in frame order) or deleted; a track's interpolation (a Hermite
//!   or Bezier one's keys given tangents, their values, when they had
//!   none; dropped for linear) and global sequence;
//! - `AddBone`, `SetParent`, `SetPivot`: a bone added (its object id
//!   the next, its pivot after the others', `DrawBoneAction`), a node put
//!   under another or at the top (`SetParentAction`, no loops), a node's
//!   pivot moved;
//! - `Rig`: a geoset's vertices (all, by index, in a box, or those of a
//!   bone) given to bones (`RigAction`): their matrix group the one of
//!   those bones (found or added; those no vertex has any longer taken
//!   out), and in Reforged's skin (`SKIN`) the bones and weights;
//! - `ImportGeoset`, `ImportSequence`: from another model of the same
//!   version (Retera's `ImportPanel`). A geoset with its material (a new
//!   one: its layers' textures found among the model's, by path and
//!   replaceable id, or added), its vertices' bones those of the same
//!   names (those missing added, under the same names' parents, without
//!   keys; or every vertex given to one bone); its extents one per
//!   animation of the model. An animation: its keys of the nodes this
//!   model has by name (their translation, rotation, scaling, but a global
//!   sequence's), moved to frames after the model's last (or `start`),
//!   with keys at its start and end where it had none (the value there),
//!   so another animation's keys don't run into it;
//! - `SplitGeoset`: the triangles of picked vertices (all three) taken
//!   out into a geoset of their own (`SplitGeosetAction`): their vertices
//!   copied, the others' left; its geoset animation copied too;
//! - `AddTeamColor`: team colour under a geoset's triangles (all, or
//!   those of picked vertices, split off first: `TeamColorAddAction`): a
//!   material of its own, its first layer team colour (replaceable id 1,
//!   unshaded, two-sided when the old first layer was), the old first
//!   layer blended over it when it was opaque;
//! - `FlipNormals`, `RecalculateNormals`: a geoset's (or every one's)
//!   normals turned round, its triangles too if asked (`FlipNormalsAction`,
//!   `FlipFacesAction`); or made again from its triangles, each vertex's
//!   the sum of its triangles' (by area), shared across a seam (vertices
//!   at the same place) by triangles that turn less than `angle` degrees
//!   from it (`RecalculateNormalsAction2`);
//! - `TransformVertices`, `DeleteVertices`: picked vertices of a geoset
//!   moved, turned and scaled about a point (their box's middle when not
//!   given; normals turned with them: `StaticMeshMoveAction`,
//!   `...RotateAction`, `...ScaleAction`), or deleted with the triangles
//!   they're of (`DeleteAction`), the vertices no triangle has any longer
//!   taken out; the geoset's extent made again;
//! - `SetGeosetAlpha`, `DeleteGeosetAlphaKey`: a geoset's visibility
//!   (its geoset animation's alpha, `GEOA`, made when it has none): its
//!   alpha all through, or a key of it at a frame (the track made, not
//!   interpolated, `DontInterp`: shown or hidden from that frame on, as
//!   the game's models have it; the first in its animation, a key at the
//!   animation's start too, the alpha as it was, a key alone holding all
//!   through an animation in the game); a key deleted (the track with it when
//!   it was its last);
//!
//! An imported geoset's visibility comes with it: its geoset animation's
//! alpha and colour, their keys within each of the other model's
//! animations moved to this model's of the same name (none: left out);
//! - `SetEmitter`, `AddEmitter`: a particle emitter's (`PRE2`, Retera's
//!   particle editor): its speed, variation, latitude, gravity, life span,
//!   emission rate, width, length, filter mode, texture's cells (rows,
//!   columns), head or tail, tail length, the middle of a particle's life,
//!   its three segments' colours (red, green, blue: as the file has
//!   them), alphas and scaling, the cells head and tail show, its
//!   texture, squirt, priority plane, replaceable texture, flags
//!   (unshaded, unfogged, sorted far first, a line emitter, in the
//!   model's space, a quad on XY); a value a track animates keeps it (its
//!   keys stand: said). A new one under a node, at a point: as another, or
//!   Retera's new emitter's (a white blended puff); its id the next.
//!   (Deleted: not, a node's id the chunks kept as bytes may name.)
//! - `SetRibbon`, `AddRibbon`: a ribbon emitter's (`RIBB`, Retera's): its
//!   heights above and below, alpha, colour (red, green, blue), life span,
//!   texture cell, segments a second, cells (rows, columns), material,
//!   gravity; a value a track animates keeps its keys (said). A new one
//!   under a node at a point: as another, or a white ribbon of the first
//!   material.
//! - `AddTextureAnimation`, `DeleteTextureAnimation`,
//!   `SetTextureAnimationKey`, `DeleteTextureAnimationKey`,
//!   `SetTextureAnimationTrack` (`TXAN`, Retera's texture animations): a
//!   layer's texture coordinates moved, turned, scaled by keys; a new one
//!   empty or as another, its keys and their interpolation, a global
//!   sequence; deleted, the layers that had it none, those after renumbered.
//!   A layer's: `SetLayer`'s `texture_animation`.
//! - `SetLight`, `AddLight`: a light's (`LITE`, Retera's): its kind
//!   (omnidirectional, directional, ambient), attenuation, colour and
//!   intensity, ambient colour and intensity (red, green, blue: a static
//!   colour as the file has it; its keys, blue first, aren't touched),
//!   Reforged's shadows (from 1300), shadow
//!   intensity (1200), falloff (1600); a value a track animates keeps its
//!   keys (said). A new one under a node at a point: as another, or a
//!   white omnidirectional one.
//! - `SetAttachment`, `AddAttachment`: an attachment point's (`ATCH`,
//!   kept as bytes, Retera's): its name (where things attach: `Hand
//!   Right Ref`), the model on it, its parent, its pivot; a new one under
//!   a node at a point, its attachment id and object id the next. Its
//!   visibility track kept as it is.
//! - `SetCamera`, `AddCamera`, `DeleteCamera`: a camera's (`CAMS`, kept
//!   as bytes, Retera's; the portrait's): its name, position, target,
//!   field of view (radians), near and far; its tracks kept. A new one as
//!   another, or at a place looking at a point; deleted (no node names a
//!   camera).
//! - `AddSequence`: an animation added (Retera's): empty, or a copy of
//!   another (every key of its frames copied to the new ones:
//!   `Model::copy_frames`), after the last unless placed; each geoset its
//!   extent for it.
//! - `DeleteNode`: a node taken out by name (a bone, helper, light,
//!   particle emitter, ribbon, attachment point, event, collision shape:
//!   Retera's), every node after it one less everywhere (its parents,
//!   pivots, the geosets' matrices and skin, the chunks kept as bytes:
//!   `Model::renumber_nodes`); what was under it under its parent. A bone
//!   vertices are bound to: only with `rebind`, they then its parent's (a
//!   bone).
//! - `RecalculateExtents`: each geoset's extent its vertices' box, the
//!   model's and its animations' the box of them all
//!   (`RecalculateExtentsAction`).

use crate::{Chunk, Extent, Fixed, Model, Node, NodeTrack};

/// The chunk `variant`'s items, mutable; `None` when the model hasn't it.
macro_rules! items_mut {
    ($model:expr, $variant:ident) => {
        $model.chunks.iter_mut().find_map(|c| if let Chunk::$variant(v) = c { Some(v) } else { None })
    };
}

/// A layer's filter modes, by name (MDL's words) and number.
pub const FILTER_MODES: [&str; 7] = ["None", "Transparent", "Blend", "Additive", "AddAlpha", "Modulate", "Modulate2x"];

/// One edit.
#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    SetModel { name: Option<String>, blend_time: Option<u32> },
    SetTexture { index: usize, path: Option<String>, replaceable_id: Option<u32>, wrap_width: Option<bool>, wrap_height: Option<bool> },
    SetMaterial { index: usize, priority_plane: Option<i32> },
    /// `texture_animation`: an index, or -1 for none.
    SetLayer { material: usize, layer: usize, filter_mode: Option<u32>, texture: Option<u32>, alpha: Option<f32>, unshaded: Option<bool>, two_sided: Option<bool>, texture_animation: Option<i32> },
    AddTextureAnimation { like: Option<usize> },
    DeleteTextureAnimation { index: usize },
    /// A key of a texture animation's track: translation, scaling (u, v,
    /// w) or rotation (a quaternion).
    SetTextureAnimationKey { index: usize, track: TrackKind, frame: i32, value: Vec<f32>, in_tan: Option<Vec<f32>>, out_tan: Option<Vec<f32>> },
    DeleteTextureAnimationKey { index: usize, track: TrackKind, frame: i32 },
    SetTextureAnimationTrack { index: usize, track: TrackKind, interpolation: Option<u32>, global_sequence: Option<i32> },
    AddTexture { path: String, replaceable_id: u32 },
    /// A copy of material `like`, or (without) one layer of `texture`,
    /// opaque.
    AddMaterial { like: Option<usize>, texture: u32 },
    AddLayer { material: usize, texture: u32, filter_mode: u32 },
    DeleteLayer { material: usize, layer: usize },
    SetGeosetMaterial { geoset: usize, material: usize },
    SetEmitter { name: String, set: Box<EmitterFields> },
    SetRibbon { name: String, set: RibbonFields },
    SetLight { name: String, set: LightFields },
    SetCamera { name: String, rename: Option<String>, position: Option<[f32; 3]>, target: Option<[f32; 3]>, field_of_view: Option<f32>, near: Option<f32>, far: Option<f32> },
    AddCamera { name: String, like: Option<String>, position: [f32; 3], target: [f32; 3], field_of_view: f32, near: f32, far: f32 },
    DeleteCamera { name: String },
    /// `parent`: a node's name, or empty for none.
    SetAttachment { name: String, rename: Option<String>, path: Option<String>, parent: Option<String>, pivot: Option<[f32; 3]> },
    AddAttachment { name: String, parent: Option<String>, pivot: [f32; 3], path: String },
    AddLight { name: String, parent: Option<String>, pivot: [f32; 3], like: Option<String> },
    AddRibbon { name: String, parent: Option<String>, pivot: [f32; 3], like: Option<String> },
    AddEmitter { name: String, parent: Option<String>, pivot: [f32; 3], like: Option<String> },
    /// `frame`: a key there; none: the alpha all through.
    SetGeosetAlpha { geoset: usize, frame: Option<i32>, alpha: f32 },
    DeleteGeosetAlphaKey { geoset: usize, frame: i32 },
    SetSequence { index: usize, name: Option<String>, start: Option<u32>, end: Option<u32>, move_speed: Option<f32>, rarity: Option<f32>, looping: Option<bool> },
    DeleteSequence { index: usize },
    DeleteNode { name: String, rebind: bool },
    /// `copy_of`: an animation's index; `length` without one (1000).
    AddSequence { name: String, start: Option<u32>, length: Option<u32>, copy_of: Option<usize>, looping: Option<bool>, move_speed: Option<f32>, rarity: Option<f32> },
    RenameNode { name: String, to: String },
    DeleteGeoset { index: usize },
    Scale { factor: f32 },
    Translate { by: [f32; 3] },
    RecalculateExtents,
    /// A key of `node`'s `track` at `frame`: `value` 3 numbers (a
    /// rotation's Euler angles in degrees, about X, then Y, then Z) or 4
    /// (a rotation's quaternion x, y, z, w); its tangents the same.
    SetKey { node: String, track: TrackKind, frame: i32, value: Vec<f32>, in_tan: Option<Vec<f32>>, out_tan: Option<Vec<f32>> },
    DeleteKey { node: String, track: TrackKind, frame: i32 },
    /// `interpolation`: 0 none, 1 linear, 2 Hermite, 3 Bezier;
    /// `global_sequence`: an index, or -1 for none.
    SetTrack { node: String, track: TrackKind, interpolation: Option<u32>, global_sequence: Option<i32> },
    DeleteTrack { node: String, track: TrackKind },
    AddBone { name: String, parent: Option<String>, pivot: [f32; 3] },
    SetParent { node: String, parent: Option<String> },
    SetPivot { node: String, pivot: [f32; 3] },
    /// `bones` by name (bones or helpers), each with its weight (Reforged's
    /// skin: 4 at most; the weights shared out of 255, the same each when
    /// not given; a classic model's matrix groups have no weights).
    Rig { geoset: usize, vertices: Vertices, bones: Vec<(String, Option<f32>)> },
    ImportGeoset { from: Box<Model>, geoset: usize, bones: BoneMatch },
    SplitGeoset { geoset: usize, vertices: Vertices },
    /// `rotate`: degrees about X, then Y, then Z; done in the order scale,
    /// turn (both about `about`), move.
    TransformVertices { geoset: usize, vertices: Vertices, about: Option<[f32; 3]>, scale: [f32; 3], rotate: [f32; 3], translate: [f32; 3] },
    DeleteVertices { geoset: usize, vertices: Vertices },
    /// `vertices`: `None` for the whole geoset.
    AddTeamColor { geoset: usize, vertices: Option<Vertices> },
    /// `geoset`: `None` for every one; `faces`: the triangles' winding too.
    FlipNormals { geoset: Option<usize>, faces: bool },
    RecalculateNormals { geoset: Option<usize>, angle: f32 },
    /// `name`: the new animation's (default the imported one's).
    ImportSequence { from: Box<Model>, sequence: usize, name: Option<String>, start: Option<u32> },
}

/// The matrix (rows) of Euler angles in degrees: about X, then Y, then Z.
fn rotation(degrees: [f32; 3]) -> [[f32; 3]; 3] {
    let [x, y, z] = degrees.map(f32::to_radians);
    let (sx, cx, sy, cy, sz, cz) = (x.sin(), x.cos(), y.sin(), y.cos(), z.sin(), z.cos());
    // Rz · Ry · Rx.
    [
        [cz * cy, cz * sy * sx - sz * cx, cz * sy * cx + sz * sx],
        [sz * cy, sz * sy * sx + cz * cx, sz * sy * cx - cz * sx],
        [-sy, cy * sx, cy * cx],
    ]
}

fn turn(r: &[[f32; 3]; 3], v: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| r[i][0] * v[0] + r[i][1] * v[1] + r[i][2] * v[2])
}

/// A geoset's triangles, each its three vertices; an error when it has
/// faces of other kinds (strips, fans ...).
fn triangles(g: &crate::Geoset) -> Result<Vec<[usize; 3]>, String> {
    if g.face_types.iter().any(|t| *t != 4) {
        return Err("the geoset has faces other than triangles (strips, fans): not done".into());
    }
    Ok(g.faces.chunks_exact(3).map(|f| [f[0] as usize, f[1] as usize, f[2] as usize]).collect())
}

/// `g` with its triangles set to `tris` of its vertices `keep` (by their
/// old index, in order), the others' data left out.
fn subset(g: &crate::Geoset, keep: &[usize], tris: &[[usize; 3]], version: u32) -> crate::Geoset {
    let new_of: std::collections::HashMap<usize, u16> = keep.iter().enumerate().map(|(n, o)| (*o, n as u16)).collect();
    let mut out = g.clone();
    out.vertices = keep.iter().map(|i| g.vertices[*i]).collect();
    out.normals = keep.iter().map(|i| g.normals.get(*i).copied().unwrap_or([0.0, 0.0, 1.0])).collect();
    out.vertex_groups = keep.iter().map(|i| g.vertex_groups.get(*i).copied().unwrap_or(0)).collect();
    out.uv_sets = g.uv_sets.iter().map(|set| keep.iter().map(|i| set.get(*i).copied().unwrap_or([0.0; 2])).collect()).collect();
    out.tangents = g.tangents.as_ref().map(|t| keep.iter().map(|i| t.get(*i).copied().unwrap_or([1.0, 0.0, 0.0, 1.0])).collect());
    out.skin = g.skin.as_ref().map(|b| {
        let w = if version >= 1400 { 16 } else { 8 };
        keep.iter().flat_map(|i| b.get(i * w..i * w + w).map(|x| x.to_vec()).unwrap_or(vec![0; w])).collect()
    });
    out.faces = tris.iter().flat_map(|t| t.map(|v| new_of[&v])).collect();
    out.face_types = vec![4];
    out.face_groups = vec![out.faces.len() as u32];
    if let Some(e) = bounds(out.vertices.iter().copied()) {
        out.extent = e;
    }
    out
}

/// `track`'s keys of `from`'s animations, moved to `to`'s animations of
/// the same names (any case); how many of them matched. A global
/// sequence's track: none.
fn remap_keys<T: Copy>(track: &crate::Track<T>, from: &[crate::Sequence], to: &[crate::Sequence]) -> (Option<crate::Track<T>>, usize) {
    if track.global_sequence >= 0 {
        return (None, 0);
    }
    let mut keys = Vec::new();
    let mut matched = 0;
    for s in from {
        let Some(t) = to.iter().find(|t| t.name.text().eq_ignore_ascii_case(&s.name.text())) else { continue };
        matched += 1;
        let shift = t.start as i64 - s.start as i64;
        for k in track.keys.iter().filter(|k| k.frame as i64 >= s.start as i64 && k.frame as i64 <= s.end as i64) {
            let f = k.frame as i64 + shift;
            if f <= t.end as i64 {
                keys.push(crate::Key { frame: f as i32, value: k.value, tangents: k.tangents });
            }
        }
    }
    keys.sort_by_key(|k| k.frame);
    keys.dedup_by_key(|k| k.frame);
    ((!keys.is_empty()).then(|| crate::Track { interpolation: track.interpolation, global_sequence: -1, keys }), matched)
}

/// Geoset `index`'s animation, made (alpha 1, white) when it has none.
fn geoset_animation(m: &mut Model, index: usize) -> &mut crate::GeosetAnimation {
    if !m.chunks.iter().any(|c| matches!(c, Chunk::GeosetAnimations(_))) {
        let at = place_of(m, b"GEOA");
        m.chunks.insert(at, Chunk::GeosetAnimations(Vec::new()));
    }
    let anims = items_mut!(m, GeosetAnimations).expect("made");
    let at = match anims.iter().position(|a| a.geoset_id == index as u32) {
        Some(i) => i,
        None => {
            anims.push(crate::GeosetAnimation { alpha: 1.0, flags: 0, color: [1.0; 3], geoset_id: index as u32, tracks: Vec::new() });
            anims.len() - 1
        }
    };
    &mut anims[at]
}

/// A layer's texture ids in its `rest` (1100 on: each slot's), by byte
/// offset; an error when a track animates the texture (`KMTF`).
fn slot_offsets(l: &crate::Layer, version: u32) -> Result<Vec<usize>, String> {
    if l.rest.windows(4).any(|w| w == b"KMTF") {
        return Err("a layer's texture is animated (KMTF): not imported".into());
    }
    if version < 1100 {
        return Ok(Vec::new());
    }
    let n = l.textures(version).ok_or("a layer's textures don't read")?.len();
    // After 24 bytes, the shader and the count: id and slot each.
    Ok((0..n).map(|i| 32 + i * 8).collect())
}

/// The texture `t` of `from` in `m`: the same path and replaceable id, or
/// added.
fn texture_in(m: &mut Model, t: &crate::Texture, added: &mut usize) -> u32 {
    if let Some(i) = m.textures().iter().position(|x| x.path == t.path && x.replaceable_id == t.replaceable_id) {
        return i as u32;
    }
    if !m.chunks.iter().any(|c| matches!(c, Chunk::Textures(_))) {
        let at = place_of(m, b"TEXS");
        m.chunks.insert(at, Chunk::Textures(Vec::new()));
    }
    let v = m.chunks.iter_mut().find_map(|c| if let Chunk::Textures(v) = c { Some(v) } else { None }).expect("made");
    v.push(t.clone());
    *added += 1;
    (v.len() - 1) as u32
}

/// A track's value at `frame` of the keys `frames` (in order, all of one
/// animation): a key's, else between the keys about it (linearly), else
/// the nearest's.
fn value_at<const N: usize>(keys: &[crate::Key<[f32; N]>], frame: i32) -> Option<[f32; N]> {
    let after = keys.iter().position(|k| k.frame >= frame);
    match after {
        Some(i) if keys[i].frame == frame || i == 0 => Some(keys[i].value),
        Some(i) => {
            let (a, b) = (&keys[i - 1], &keys[i]);
            let t = (frame - a.frame) as f32 / (b.frame - a.frame) as f32;
            Some(std::array::from_fn(|k| a.value[k] + (b.value[k] - a.value[k]) * t))
        }
        None => keys.last().map(|k| k.value),
    }
}

/// The keys of `src` within `a..=b`, moved by `shift`, with ones at `a`
/// and `b` when it had none there, into `dst` (its keys there replaced).
fn copy_keys<const N: usize>(src: &crate::Track<[f32; N]>, dst: &mut crate::Track<[f32; N]>, a: i32, b: i32, shift: i32, unit: bool) -> usize {
    let mut keys: Vec<crate::Key<[f32; N]>> = src.keys.iter().filter(|k| k.frame >= a && k.frame <= b).cloned().collect();
    for end in [a, b] {
        if !keys.iter().any(|k| k.frame == end) {
            if let Some(mut v) = value_at(&src.keys, end) {
                if unit {
                    let len = v.iter().map(|x| x * x).sum::<f32>().sqrt();
                    if len > 0.0 {
                        v = v.map(|x| x / len);
                    }
                }
                keys.push(crate::Key { frame: end, value: v, tangents: None });
            }
        }
    }
    keys.sort_by_key(|k| k.frame);
    let n = keys.len();
    dst.keys.retain(|k| k.frame < a + shift || k.frame > b + shift);
    for k in keys {
        let tangents = if dst.interpolation >= 2 { Some(k.tangents.unwrap_or((k.value, k.value))) } else { None };
        dst.keys.push(crate::Key { frame: k.frame + shift, value: k.value, tangents });
    }
    dst.keys.sort_by_key(|k| k.frame);
    n
}

/// How an imported geoset's vertices find their bones.
#[derive(Debug, Clone, PartialEq)]
pub enum BoneMatch {
    /// The bones of the same names; with `add_missing`, those this model
    /// hasn't added (else an error names them).
    ByName { add_missing: bool },
    /// Every vertex to this one.
    To(String),
}

/// Every node's (name, object id, parent id), in the chunks' order.
fn node_ids(m: &Model) -> Vec<(String, u32, u32)> {
    let mut out = Vec::new();
    let mut add = |n: &Node| out.push((n.name.text(), n.object_id, n.parent_id));
    m.bones().iter().for_each(|b| add(&b.node));
    m.helpers().iter().for_each(&mut add);
    m.lights().iter().for_each(|l| add(&l.node));
    m.emitters2().iter().for_each(|e| add(&e.node));
    m.ribbons().iter().for_each(|r| add(&r.node));
    out
}

/// The chunks' order in a file (`BONE` goes before the first of those
/// after it).
const ORDER: [&[u8; 4]; 23] = [b"VERS", b"MODL", b"SEQS", b"GLBS", b"MTLS", b"TEXS", b"TXAN", b"GEOS", b"GEOA", b"BONE", b"LITE", b"HELP", b"ATCH", b"PIVT", b"PREM", b"PRE2", b"CORN", b"RIBB", b"CAMS", b"EVTS", b"CLID", b"FAFX", b"BPOS"];

fn chunk_tag(c: &Chunk) -> [u8; 4] {
    *match c {
        Chunk::Version(_) => b"VERS",
        Chunk::Info(_) => b"MODL",
        Chunk::Sequences(_) => b"SEQS",
        Chunk::GlobalSequences(_) => b"GLBS",
        Chunk::Materials(_) => b"MTLS",
        Chunk::Textures(_) => b"TEXS",
        Chunk::Geosets(_) => b"GEOS",
        Chunk::Pivots(_) => b"PIVT",
        Chunk::GeosetAnimations(_) => b"GEOA",
        Chunk::Bones(_) => b"BONE",
        Chunk::Helpers(_) => b"HELP",
        Chunk::Emitters2(_) => b"PRE2",
        Chunk::Lights(_) => b"LITE",
        Chunk::Ribbons(_) => b"RIBB",
        Chunk::Other { tag, .. } => tag,
    }
}

/// Where a new chunk `tag` goes: before the first chunk that comes after
/// it, else at the end.
fn place_of(m: &Model, tag: &[u8; 4]) -> usize {
    let rank = |t: &[u8; 4]| ORDER.iter().position(|o| *o == t).unwrap_or(ORDER.len());
    m.chunks.iter().position(|c| rank(&chunk_tag(c)) > rank(tag)).unwrap_or(m.chunks.len())
}

/// The vertices `which` picks of `g`, or why not.
fn pick(g: &crate::Geoset, which: &Vertices, ids: &[(String, u32, u32)]) -> Result<Vec<usize>, String> {
    let n = g.vertices.len();
    Ok(match which {
        Vertices::All => (0..n).collect(),
        Vertices::Indices(v) => {
            if let Some(bad) = v.iter().find(|i| **i >= n) {
                return Err(format!("no vertex {bad}: the geoset has {n}"));
            }
            let mut v = v.clone();
            v.sort_unstable();
            v.dedup();
            v
        }
        Vertices::Box { min, max } => (0..n).filter(|&i| (0..3).all(|k| g.vertices[i][k] >= min[k] && g.vertices[i][k] <= max[k])).collect(),
        Vertices::Of(name) => {
            let id = ids.iter().find(|n| n.0 == *name).ok_or(format!("no node named {name:?}"))?.1;
            let groups = groups_of(g);
            (0..n).filter(|&i| groups.get(g.vertex_groups.get(i).copied().unwrap_or(0) as usize).is_some_and(|gr| gr.contains(&id))).collect()
        }
    })
}

/// A geoset's matrix groups, each its nodes' ids.
fn groups_of(g: &crate::Geoset) -> Vec<Vec<u32>> {
    let mut at = 0;
    g.matrix_groups
        .iter()
        .map(|size| {
            let end = (at + *size as usize).min(g.matrix_indices.len());
            let group = g.matrix_indices[at..end].to_vec();
            at = end;
            group
        })
        .collect()
}

/// Which of a geoset's vertices.
#[derive(Debug, Clone, PartialEq)]
pub enum Vertices {
    All,
    Indices(Vec<usize>),
    /// Those inside the box, its edges too.
    Box { min: [f32; 3], max: [f32; 3] },
    /// Those that a node (by name) moves.
    Of(String),
}

/// A particle emitter's fields to set; each `None` left as it is.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EmitterFields {
    pub speed: Option<f32>,
    pub variation: Option<f32>,
    pub latitude: Option<f32>,
    pub gravity: Option<f32>,
    pub life_span: Option<f32>,
    pub emission_rate: Option<f32>,
    pub width: Option<f32>,
    pub length: Option<f32>,
    /// 0 blend, 1 additive, 2 modulate, 3 modulate 2x, 4 alpha key.
    pub filter_mode: Option<u32>,
    pub rows: Option<u32>,
    pub columns: Option<u32>,
    /// 0 head, 1 tail, 2 both.
    pub head_or_tail: Option<u32>,
    pub tail_length: Option<f32>,
    pub time_middle: Option<f32>,
    pub colors: Option<[[f32; 3]; 3]>,
    pub alphas: Option<[u8; 3]>,
    pub scaling: Option<[f32; 3]>,
    pub head_intervals: Option<[u32; 3]>,
    pub head_decay_intervals: Option<[u32; 3]>,
    pub tail_intervals: Option<[u32; 3]>,
    pub tail_decay_intervals: Option<[u32; 3]>,
    pub texture: Option<u32>,
    pub squirt: Option<bool>,
    pub priority_plane: Option<i32>,
    pub replaceable_id: Option<u32>,
    pub unshaded: Option<bool>,
    pub unfogged: Option<bool>,
    pub sort_far_z: Option<bool>,
    pub line_emitter: Option<bool>,
    pub model_space: Option<bool>,
    pub xy_quad: Option<bool>,
}

/// A ribbon emitter's fields to set; each `None` left as it is.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RibbonFields {
    pub height_above: Option<f32>,
    pub height_below: Option<f32>,
    pub alpha: Option<f32>,
    pub color: Option<[f32; 3]>,
    pub life_span: Option<f32>,
    pub texture_slot: Option<u32>,
    pub emission_rate: Option<u32>,
    pub rows: Option<u32>,
    pub columns: Option<u32>,
    pub material: Option<u32>,
    pub gravity: Option<f32>,
}

/// A light's fields to set; each `None` left as it is. Colours red,
/// green, blue.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LightFields {
    /// 0 omnidirectional, 1 directional, 2 ambient.
    pub kind: Option<u32>,
    pub attenuation_start: Option<f32>,
    pub attenuation_end: Option<f32>,
    pub color: Option<[f32; 3]>,
    pub intensity: Option<f32>,
    pub ambient_color: Option<[f32; 3]>,
    pub ambient_intensity: Option<f32>,
    pub shadows: Option<bool>,
    pub shadow_intensity: Option<f32>,
    pub shadow_start: Option<f32>,
    pub shadow_end: Option<f32>,
    pub falloff: Option<[f32; 3]>,
}

/// A light's kinds, by name.
pub const LIGHT_KINDS: [&str; 3] = ["Omnidirectional", "Directional", "Ambient"];

/// A particle emitter's filter modes, by name.
pub const EMITTER_FILTER_MODES: [&str; 5] = ["Blend", "Additive", "Modulate", "Modulate2x", "AlphaKey"];

/// A node's track.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackKind {
    Translation,
    Rotation,
    Scaling,
}

impl TrackKind {
    pub fn from_name(name: &str) -> Option<TrackKind> {
        Some(match name.to_ascii_lowercase().as_str() {
            "translation" | "kgtr" => TrackKind::Translation,
            "rotation" | "kgrt" => TrackKind::Rotation,
            "scaling" | "kgsc" => TrackKind::Scaling,
            _ => return None,
        })
    }

    fn name(self) -> &'static str {
        match self {
            TrackKind::Translation => "Translation",
            TrackKind::Rotation => "Rotation",
            TrackKind::Scaling => "Scaling",
        }
    }

    fn of(self, t: &NodeTrack) -> bool {
        matches!((self, t), (TrackKind::Translation, NodeTrack::Translation(_)) | (TrackKind::Rotation, NodeTrack::Rotation(_)) | (TrackKind::Scaling, NodeTrack::Scaling(_)))
    }
}

/// The interpolations' names, by number.
pub const INTERPOLATIONS: [&str; 4] = ["DontInterp", "Linear", "Hermite", "Bezier"];

/// A quaternion (x, y, z, w) of Euler angles in degrees: turned about X,
/// then Y, then Z.
pub fn quaternion(degrees: [f32; 3]) -> [f32; 4] {
    let [x, y, z] = degrees.map(|d| d.to_radians() / 2.0);
    let (sx, cx, sy, cy, sz, cz) = (x.sin(), x.cos(), y.sin(), y.cos(), z.sin(), z.cos());
    [sx * cy * cz - cx * sy * sz, cx * sy * cz + sx * cy * sz, cx * cy * sz - sx * sy * cz, cx * cy * cz + sx * sy * sz]
}

fn vec3(v: &[f32], what: &str) -> Result<[f32; 3], String> {
    <[f32; 3]>::try_from(v).map_err(|_| format!("{what}: 3 numbers, not {}", v.len()))
}

fn vec4(v: &[f32], what: &str) -> Result<[f32; 4], String> {
    match v.len() {
        3 => Ok(quaternion([v[0], v[1], v[2]])),
        4 => Ok([v[0], v[1], v[2], v[3]]),
        n => Err(format!("{what}: 3 numbers (degrees) or 4 (a quaternion), not {n}")),
    }
}

/// `keys` with one at `frame` set, in frame order; the tangents given, or
/// for a Hermite or Bezier track the value's when none.
fn set_key<T: Copy>(track: &mut crate::Track<T>, frame: i32, value: T, tangents: Option<(T, T)>) -> &'static str {
    let tangents = if track.interpolation >= 2 { Some(tangents.unwrap_or((value, value))) } else { None };
    let key = crate::Key { frame, value, tangents };
    match track.keys.binary_search_by_key(&frame, |k| k.frame) {
        Ok(i) => {
            track.keys[i] = key;
            "set"
        }
        Err(i) => {
            track.keys.insert(i, key);
            "added"
        }
    }
}

fn interpolate<T: Copy>(track: &mut crate::Track<T>, interpolation: Option<u32>, global_sequence: Option<i32>) {
    if let Some(i) = interpolation {
        track.interpolation = i;
        for k in &mut track.keys {
            k.tangents = if i >= 2 { Some(k.tangents.unwrap_or((k.value, k.value))) } else { None };
        }
    }
    if let Some(g) = global_sequence {
        track.global_sequence = g;
    }
}

fn empty<T>() -> crate::Track<T> {
    crate::Track { interpolation: 1, global_sequence: -1, keys: Vec::new() }
}

/// The node named `name`, or why not.
fn node_named<'a>(m: &'a mut Model, name: &str) -> Result<&'a mut Node, String> {
    nodes_mut(m).into_iter().find(|n| n.name.text() == name).ok_or(format!("no bone, helper, emitter, light or ribbon named {name:?}"))
}

/// The box of `points`, its radius half its diagonal; `None` without any.
fn bounds(points: impl Iterator<Item = [f32; 3]>) -> Option<Extent> {
    let mut e: Option<Extent> = None;
    for p in points {
        let x = e.get_or_insert(Extent { radius: 0.0, min: p, max: p });
        for i in 0..3 {
            x.min[i] = x.min[i].min(p[i]);
            x.max[i] = x.max[i].max(p[i]);
        }
    }
    e.map(|mut e| {
        e.radius = (0..3).map(|i| (e.max[i] - e.min[i]).powi(2)).sum::<f32>().sqrt() / 2.0;
        e
    })
}


fn bit(flags: &mut u32, bit: u32, on: Option<bool>) {
    if let Some(on) = on {
        if on { *flags |= bit } else { *flags &= !bit }
    }
}

fn nodes_mut(model: &mut Model) -> Vec<&mut Node> {
    let mut out: Vec<&mut Node> = Vec::new();
    for c in &mut model.chunks {
        match c {
            Chunk::Bones(v) => out.extend(v.iter_mut().map(|b| &mut b.node)),
            Chunk::Helpers(v) => out.extend(v.iter_mut()),
            Chunk::Emitters2(v) => out.extend(v.iter_mut().map(|e| &mut e.node)),
            Chunk::Lights(v) => out.extend(v.iter_mut().map(|l| &mut l.node)),
            Chunk::Ribbons(v) => out.extend(v.iter_mut().map(|r| &mut r.node)),
            _ => {}
        }
    }
    out
}

fn scale_extent(e: &mut Extent, k: f32) {
    e.radius *= k.abs();
    e.min = e.min.map(|v| v * k);
    e.max = e.max.map(|v| v * k);
}

fn move_extent(e: &mut Extent, by: [f32; 3]) {
    for i in 0..3 {
        e.min[i] += by[i];
        e.max[i] += by[i];
    }
}

/// Every extent of the model: its own, its animations', its geosets' and
/// their animations'.
fn each_extent(model: &mut Model, mut f: impl FnMut(&mut Extent)) {
    for c in &mut model.chunks {
        match c {
            Chunk::Info(i) => f(&mut i.extent),
            Chunk::Sequences(v) => v.iter_mut().for_each(|s| f(&mut s.extent)),
            Chunk::Geosets(v) => {
                for g in v {
                    f(&mut g.extent);
                    g.sequence_extents.iter_mut().for_each(&mut f);
                }
            }
            _ => {}
        }
    }
}

/// The triangles of `which` vertices (all three) of geoset `index` out
/// into a geoset of their own, after the others: its index and how many.
fn split(m: &mut Model, index: usize, which: &Vertices) -> Result<(usize, usize), String> {
    let version = m.version();
    let ids = node_ids(m);
    let n = m.geosets().len();
    let g = m.geosets().get(index).ok_or(format!("no geoset {index}: there are {n}"))?.clone();
    let picked = pick(&g, which, &ids)?;
    let tris = triangles(&g)?;
    let (moved, kept): (Vec<[usize; 3]>, Vec<[usize; 3]>) = tris.iter().partition(|t| t.iter().all(|v| picked.binary_search(v).is_ok()));
    if moved.is_empty() {
        return Err("no triangle has all three of its vertices picked".into());
    }
    if kept.is_empty() {
        return Err("every triangle is picked: nothing would be left".into());
    }
    let used = |tris: &[[usize; 3]]| {
        let mut v: Vec<usize> = tris.iter().flatten().copied().collect();
        v.sort_unstable();
        v.dedup();
        v
    };
    let new = subset(&g, &used(&moved), &moved, version);
    let old = subset(&g, &used(&kept), &kept, version);
    let geosets = items_mut!(m, Geosets).expect("there");
    geosets[index] = old;
    geosets.push(new);
    let new_index = geosets.len() - 1;
    // Its visibility, as the geoset's.
    if let Some(anims) = items_mut!(m, GeosetAnimations) {
        if let Some(a) = anims.iter().find(|a| a.geoset_id == index as u32).cloned() {
            anims.push(crate::GeosetAnimation { geoset_id: new_index as u32, ..a });
        }
    }
    Ok((new_index, moved.len()))
}

/// Does `op` on `model`: what it did, or why it can't (the model as it
/// was).
pub fn apply(model: &mut Model, op: &Op) -> Result<String, String> {
    let mut work = model.clone();
    let said = apply_to(&mut work, op)?;
    *model = work;
    Ok(said)
}

fn apply_to(m: &mut Model, op: &Op) -> Result<String, String> {
    match op {
        Op::SetModel { name, blend_time } => {
            let info = m.chunks.iter_mut().find_map(|c| if let Chunk::Info(i) = c { Some(i) } else { None }).ok_or("the model has no MODL")?;
            if let Some(n) = name {
                info.name = Fixed::new(n, 80);
            }
            if let Some(b) = blend_time {
                info.blend_time = *b;
            }
            Ok(format!("model: {}, blend time {}", info.name.text(), info.blend_time))
        }
        Op::SetTexture { index, path, replaceable_id, wrap_width, wrap_height } => {
            let textures = items_mut!(m, Textures).ok_or("the model has no textures")?;
            let n = textures.len();
            let t = textures.get_mut(*index).ok_or(format!("no texture {index}: there are {n}"))?;
            if let Some(p) = path {
                if p.len() >= 260 {
                    return Err(format!("the path is {} bytes: 259 at most", p.len()));
                }
                t.path = Fixed::new(p, 260);
            }
            if let Some(r) = replaceable_id {
                t.replaceable_id = *r;
            }
            bit(&mut t.flags, 1, *wrap_width);
            bit(&mut t.flags, 2, *wrap_height);
            Ok(format!("texture {index}: {:?}, replaceable {}, flags {}", t.path.text(), t.replaceable_id, t.flags))
        }
        Op::AddTexture { path, replaceable_id } => {
            if path.len() >= 260 {
                return Err(format!("the path is {} bytes: 259 at most", path.len()));
            }
            if path.is_empty() && *replaceable_id == 0 {
                return Err("a texture is a path or a replaceable id".into());
            }
            if !m.chunks.iter().any(|c| matches!(c, Chunk::Textures(_))) {
                let at = place_of(m, b"TEXS");
                m.chunks.insert(at, Chunk::Textures(Vec::new()));
            }
            let v = items_mut!(m, Textures).expect("made");
            v.push(crate::Texture { replaceable_id: *replaceable_id, path: Fixed::new(path, 260), flags: 0 });
            Ok(format!("texture {} added: {path:?}, replaceable {replaceable_id}", v.len() - 1))
        }
        Op::AddMaterial { like, texture } => {
            let version = m.version();
            let textures = m.textures().len() as u32;
            let mat = match like {
                Some(i) => m.materials().get(*i).cloned().ok_or(format!("no material {i}: there are {}", m.materials().len()))?,
                None => {
                    if *texture >= textures {
                        return Err(format!("no texture {texture}: there are {textures}"));
                    }
                    if version != 800 {
                        return Err(format!("a new material of version {version}: copy one (like)"));
                    }
                    let layer = crate::Layer { filter_mode: 0, shading: 0, texture_id: *texture, texture_animation_id: u32::MAX, coord_id: 0, alpha: 1.0, rest: Vec::new() };
                    crate::Material { priority_plane: 0, flags: 0, shader: None, layers: vec![layer] }
                }
            };
            if !m.chunks.iter().any(|c| matches!(c, Chunk::Materials(_))) {
                let at = place_of(m, b"MTLS");
                m.chunks.insert(at, Chunk::Materials(Vec::new()));
            }
            let v = items_mut!(m, Materials).expect("made");
            v.push(mat);
            Ok(format!("material {} added", v.len() - 1))
        }
        Op::AddLayer { material, texture, filter_mode } => {
            let version = m.version();
            if version >= 1100 {
                return Err("an HD material's layer (its textures by slot): not added".into());
            }
            let textures = m.textures().len() as u32;
            if *texture >= textures {
                return Err(format!("no texture {texture}: there are {textures}"));
            }
            if *filter_mode as usize >= FILTER_MODES.len() {
                return Err(format!("filter mode {filter_mode}: 0 to 6 ({})", FILTER_MODES.join(", ")));
            }
            let n = m.materials().len();
            let mat = items_mut!(m, Materials).and_then(|v| v.get_mut(*material)).ok_or(format!("no material {material}: there are {n}"))?;
            // Its fields after the first six as the top one's (its version's).
            let rest = if version == 800 { Vec::new() } else { mat.layers.last().map(|l| l.rest.clone()).unwrap_or_default() };
            mat.layers.push(crate::Layer { filter_mode: *filter_mode, shading: 0, texture_id: *texture, texture_animation_id: u32::MAX, coord_id: 0, alpha: 1.0, rest });
            Ok(format!("material {material}: layer {} added ({}, texture {texture})", mat.layers.len() - 1, FILTER_MODES[*filter_mode as usize]))
        }
        Op::DeleteLayer { material, layer } => {
            let n = m.materials().len();
            let mat = items_mut!(m, Materials).and_then(|v| v.get_mut(*material)).ok_or(format!("no material {material}: there are {n}"))?;
            if *layer >= mat.layers.len() {
                return Err(format!("material {material} has no layer {layer}: it has {}", mat.layers.len()));
            }
            if mat.layers.len() == 1 {
                return Err(format!("material {material}'s only layer: a material has one at least"));
            }
            mat.layers.remove(*layer);
            Ok(format!("material {material}: layer {layer} deleted"))
        }
        Op::SetGeosetMaterial { geoset, material } => {
            let materials = m.materials().len();
            if *material >= materials {
                return Err(format!("no material {material}: there are {materials}"));
            }
            let n = m.geosets().len();
            let g = items_mut!(m, Geosets).and_then(|v| v.get_mut(*geoset)).ok_or(format!("no geoset {geoset}: there are {n}"))?;
            g.material_id = *material as u32;
            Ok(format!("geoset {geoset}: material {material}"))
        }
        Op::SetMaterial { index, priority_plane } => {
            let materials = items_mut!(m, Materials).ok_or("the model has no materials")?;
            let n = materials.len();
            let mat = materials.get_mut(*index).ok_or(format!("no material {index}: there are {n}"))?;
            if let Some(p) = priority_plane {
                mat.priority_plane = *p;
            }
            Ok(format!("material {index}: priority plane {}", mat.priority_plane))
        }
        Op::SetLayer { material, layer, filter_mode, texture, alpha, unshaded, two_sided, texture_animation } => {
            let anims = m.texture_animations().len() as i32;
            if let Some(a) = texture_animation.filter(|a| *a >= anims || *a < -1) {
                return Err(format!("no texture animation {a}: there are {anims} (-1 for none)"));
            }
            let textures = m.textures().len() as u32;
            if let Some(t) = texture.filter(|t| *t >= textures) {
                return Err(format!("no texture {t}: there are {textures}"));
            }
            if let Some(f) = filter_mode.filter(|f| *f as usize >= FILTER_MODES.len()) {
                return Err(format!("filter mode {f}: 0 to 6 ({})", FILTER_MODES.join(", ")));
            }
            let materials = items_mut!(m, Materials).ok_or("the model has no materials")?;
            let n = materials.len();
            let mat = materials.get_mut(*material).ok_or(format!("no material {material}: there are {n}"))?;
            let ln = mat.layers.len();
            let l = mat.layers.get_mut(*layer).ok_or(format!("material {material} has no layer {layer}: it has {ln}"))?;
            if let Some(f) = filter_mode {
                l.filter_mode = *f;
            }
            if let Some(t) = texture {
                l.texture_id = *t;
            }
            if let Some(a) = alpha {
                l.alpha = *a;
            }
            bit(&mut l.shading, 1, *unshaded);
            bit(&mut l.shading, 16, *two_sided);
            if let Some(a) = texture_animation {
                l.texture_animation_id = if *a < 0 { u32::MAX } else { *a as u32 };
            }
            let anim = if l.texture_animation_id == u32::MAX { String::new() } else { format!(", texture animation {}", l.texture_animation_id) };
            Ok(format!("material {material} layer {layer}: {}, texture {}, alpha {}, shading {}{anim}", FILTER_MODES.get(l.filter_mode as usize).unwrap_or(&"?"), l.texture_id, l.alpha, l.shading))
        }
        Op::SetSequence { index, name, start, end, move_speed, rarity, looping } => {
            let seqs = items_mut!(m, Sequences).ok_or("the model has no animations")?;
            let n = seqs.len();
            let s = seqs.get_mut(*index).ok_or(format!("no animation {index}: there are {n}"))?;
            if let Some(v) = name {
                s.name = Fixed::new(v, 80);
            }
            let (a, b) = (start.unwrap_or(s.start), end.unwrap_or(s.end));
            if a > b {
                return Err(format!("the interval {a}-{b} ends before it starts"));
            }
            (s.start, s.end) = (a, b);
            if let Some(v) = move_speed {
                s.move_speed = *v;
            }
            if let Some(v) = rarity {
                s.rarity = *v;
            }
            if let Some(l) = looping {
                bit(&mut s.flags, 1, Some(!l));
            }
            Ok(format!("animation {index}: {:?} {}-{}, move speed {}, rarity {}, {}", s.name.text(), s.start, s.end, s.move_speed, s.rarity, if s.flags & 1 != 0 { "not looping" } else { "looping" }))
        }
        Op::AddSequence { name, start, length, copy_of, looping, move_speed, rarity } => {
            if name.is_empty() || name.len() >= 80 {
                return Err(format!("the name {name:?}: 1 to 79 bytes"));
            }
            let seqs = m.sequences().to_vec();
            let source = match copy_of {
                Some(i) => Some(seqs.get(*i).cloned().ok_or(format!("no animation {i}: there are {}", seqs.len()))?),
                None => None,
            };
            let length = match &source {
                Some(s) => s.end - s.start,
                None => length.unwrap_or(1000),
            };
            let begin = match start {
                Some(s) => *s,
                // After the last, rounded up to a hundred, a hundred on.
                None => seqs.iter().map(|s| s.end).max().map_or(0, |e| (e / 100 + 2) * 100),
            };
            let end = begin.checked_add(length).ok_or("the frames run past the largest")?;
            if let Some(o) = seqs.iter().find(|s| s.start <= end && begin <= s.end) {
                return Err(format!("frames {begin}-{end} overlap {:?} ({}-{})", o.name.text(), o.start, o.end));
            }
            let model_extent = m.info().map(|i| i.extent).unwrap_or(crate::Extent { radius: 0.0, min: [0.0; 3], max: [0.0; 3] });
            let mut new = source.clone().unwrap_or(crate::Sequence { name: Fixed::new("", 80), start: 0, end: 0, move_speed: 0.0, flags: 0, rarity: 0.0, sync_point: 0, extent: model_extent });
            new.name = Fixed::new(name, 80);
            (new.start, new.end) = (begin, end);
            if let Some(l) = looping {
                bit(&mut new.flags, 1, Some(!l));
            }
            if let Some(v) = move_speed {
                new.move_speed = *v;
            }
            if let Some(v) = rarity {
                new.rarity = *v;
            }
            let keys = match &source {
                Some(s) => m.copy_frames(s.start, s.end, begin),
                None => 0,
            };
            if !m.chunks.iter().any(|c| matches!(c, Chunk::Sequences(_))) {
                let at = place_of(m, b"SEQS");
                m.chunks.insert(at, Chunk::Sequences(Vec::new()));
            }
            let index = seqs.len();
            items_mut!(m, Sequences).expect("made").push(new);
            for g in items_mut!(m, Geosets).into_iter().flatten() {
                let e = copy_of.and_then(|i| g.sequence_extents.get(i).copied()).unwrap_or(g.extent);
                g.sequence_extents.push(e);
            }
            let from = source.map(|s| format!(", a copy of {:?}: {keys} keys", s.name.text())).unwrap_or_default();
            Ok(format!("animation {index} {name:?} added at {begin}-{end}{from}"))
        }
        Op::DeleteNode { name, rebind } => {
            // Every node, its id and parent: the typed ones and those kept as bytes.
            let mut all: Vec<(String, u32, u32, &'static str)> = Vec::new();
            m.bones().iter().for_each(|b| all.push((b.node.name.text(), b.node.object_id, b.node.parent_id, "bone")));
            m.helpers().iter().for_each(|n| all.push((n.name.text(), n.object_id, n.parent_id, "helper")));
            m.lights().iter().for_each(|l| all.push((l.node.name.text(), l.node.object_id, l.node.parent_id, "light")));
            m.emitters2().iter().for_each(|e| all.push((e.node.name.text(), e.node.object_id, e.node.parent_id, "particle emitter")));
            m.ribbons().iter().for_each(|r| all.push((r.node.name.text(), r.node.object_id, r.node.parent_id, "ribbon")));
            for e in m.extras() {
                let kind = match e.kind {
                    crate::ExtraKind::Attachment { .. } => "attachment point",
                    crate::ExtraKind::Event { .. } => "event",
                    crate::ExtraKind::Collision { .. } => "collision shape",
                };
                all.push((e.node.name.text(), e.node.object_id, e.node.parent_id, kind));
            }
            let (_, id, parent, kind) = all.iter().find(|n| n.0 == *name).cloned().ok_or(format!("no node named {name:?}"))?;
            let version = m.version();
            let bound: usize = m
                .geosets()
                .iter()
                .map(|g| {
                    let in_groups = g.matrix_indices.contains(&id);
                    let in_skin = g.skin_of(version).is_some_and(|s| s.iter().any(|e| (0..4).any(|k| e[4 + k] > 0 && e[k] as u32 == id)));
                    (in_groups || in_skin) as usize
                })
                .sum();
            if bound > 0 {
                if !rebind {
                    return Err(format!("{name:?}: {bound} geoset(s)' vertices are bound to it: rig them to another bone first, or say rebind (to its parent)"));
                }
                if !m.bones().iter().any(|b| b.node.object_id == parent) {
                    return Err(format!("{name:?}: vertices are bound to it and its parent isn't a bone to take them"));
                }
            }
            let children = all.iter().filter(|n| n.2 == id).count();
            m.renumber_nodes(id, parent);
            let heir = all.iter().find(|n| n.1 == parent).map(|n| format!("{:?}", n.0)).unwrap_or_else(|| "the top".into());
            let mut said = format!("{kind} {name:?} (object id {id}) deleted; the nodes after it renumbered");
            if children > 0 {
                said += &format!("; {children} under it now under {heir}");
            }
            if bound > 0 {
                said += &format!("; its vertices bound to {heir}");
            }
            Ok(said)
        }
        Op::DeleteSequence { index } => {
            let seqs = items_mut!(m, Sequences).ok_or("the model has no animations")?;
            if *index >= seqs.len() {
                return Err(format!("no animation {index}: there are {}", seqs.len()));
            }
            let gone = seqs.remove(*index).name.text();
            for g in items_mut!(m, Geosets).into_iter().flatten() {
                if *index < g.sequence_extents.len() {
                    g.sequence_extents.remove(*index);
                }
            }
            Ok(format!("animation {index} ({gone:?}) deleted"))
        }
        Op::RenameNode { name, to } => {
            if to.is_empty() || to.len() >= 80 {
                return Err(format!("the name {to:?}: 1 to 79 bytes"));
            }
            let mut nodes = nodes_mut(m);
            if nodes.iter().any(|n| n.name.text() == *to) {
                return Err(format!("a node is named {to:?} already"));
            }
            let node = nodes.iter_mut().find(|n| n.name.text() == *name).ok_or(format!("no bone, helper, emitter, light or ribbon named {name:?}"))?;
            node.name = Fixed::new(to, 80);
            Ok(format!("{name:?} is {to:?}"))
        }
        Op::DeleteGeoset { index } => {
            let i = *index as u32;
            let geosets = items_mut!(m, Geosets).ok_or("the model has no geosets")?;
            if *index >= geosets.len() {
                return Err(format!("no geoset {index}: there are {}", geosets.len()));
            }
            geosets.remove(*index);
            // Its animations go, the others' geosets renumbered; the
            // bones' geosets and animations after them.
            let mut animation_now: Vec<Option<u32>> = Vec::new();
            if let Some(anims) = items_mut!(m, GeosetAnimations) {
                let mut kept = 0;
                anims.retain(|a| {
                    let keep = a.geoset_id != i;
                    animation_now.push(keep.then_some(kept));
                    if keep {
                        kept += 1;
                    }
                    keep
                });
                for a in anims.iter_mut().filter(|a| a.geoset_id > i && a.geoset_id != u32::MAX) {
                    a.geoset_id -= 1;
                }
            }
            let removed = animation_now.iter().filter(|a| a.is_none()).count();
            for b in items_mut!(m, Bones).into_iter().flatten() {
                if b.geoset_id == i {
                    b.geoset_id = u32::MAX;
                } else if b.geoset_id > i && b.geoset_id != u32::MAX {
                    b.geoset_id -= 1;
                }
                if b.geoset_animation_id != u32::MAX {
                    b.geoset_animation_id = animation_now.get(b.geoset_animation_id as usize).copied().flatten().unwrap_or(u32::MAX);
                }
            }
            Ok(format!("geoset {index} deleted, and {removed} geoset animation(s) of it"))
        }
        Op::Scale { factor } => {
            let k = *factor;
            if !(k.is_finite() && k > 0.0) {
                return Err(format!("the factor {k}: a number above 0"));
            }
            let mut vertices = 0;
            for g in items_mut!(m, Geosets).into_iter().flatten() {
                g.vertices.iter_mut().for_each(|v| *v = v.map(|c| c * k));
                vertices += g.vertices.len();
            }
            for p in items_mut!(m, Pivots).into_iter().flatten() {
                *p = p.map(|c| c * k);
            }
            each_extent(m, |e| scale_extent(e, k));
            let mut keys = 0;
            for n in nodes_mut(m) {
                for t in &mut n.tracks {
                    if let NodeTrack::Translation(track) = t {
                        for key in &mut track.keys {
                            key.value = key.value.map(|c| c * k);
                            if let Some((a, b)) = &mut key.tangents {
                                *a = a.map(|c| c * k);
                                *b = b.map(|c| c * k);
                            }
                            keys += 1;
                        }
                    }
                }
            }
            Ok(format!("scaled by {k}: {vertices} vertices, the pivots and extents, {keys} translation keys"))
        }
        Op::Translate { by } => {
            let mut vertices = 0;
            for g in items_mut!(m, Geosets).into_iter().flatten() {
                for v in &mut g.vertices {
                    for i in 0..3 {
                        v[i] += by[i];
                    }
                }
                vertices += g.vertices.len();
            }
            for p in items_mut!(m, Pivots).into_iter().flatten() {
                for i in 0..3 {
                    p[i] += by[i];
                }
            }
            each_extent(m, |e| move_extent(e, *by));
            Ok(format!("moved by {by:?}: {vertices} vertices, the pivots and extents"))
        }
        Op::SetKey { node, track, frame, value, in_tan, out_tan } => {
            let n = node_named(m, node)?;
            if !n.tracks.iter().any(|t| track.of(t)) {
                n.tracks.push(match track {
                    TrackKind::Translation => NodeTrack::Translation(empty()),
                    TrackKind::Rotation => NodeTrack::Rotation(empty()),
                    TrackKind::Scaling => NodeTrack::Scaling(empty()),
                });
            }
            let t = n.tracks.iter_mut().find(|t| track.of(t)).expect("made");
            let what = match t {
                NodeTrack::Translation(t) | NodeTrack::Scaling(t) => {
                    let tangents = match (in_tan, out_tan) {
                        (Some(a), Some(b)) => Some((vec3(a, "in_tan")?, vec3(b, "out_tan")?)),
                        (None, None) => None,
                        _ => return Err("a key's tangents: both or none".into()),
                    };
                    set_key(t, *frame, vec3(value, "the value")?, tangents)
                }
                NodeTrack::Rotation(t) => {
                    let tangents = match (in_tan, out_tan) {
                        (Some(a), Some(b)) => Some((vec4(a, "in_tan")?, vec4(b, "out_tan")?)),
                        (None, None) => None,
                        _ => return Err("a key's tangents: both or none".into()),
                    };
                    set_key(t, *frame, vec4(value, "the value")?, tangents)
                }
            };
            Ok(format!("{node:?} {}: the key at {frame} {what}", track.name()))
        }
        Op::DeleteKey { node, track, frame } => {
            let n = node_named(m, node)?;
            let t = n.tracks.iter_mut().find(|t| track.of(t)).ok_or(format!("{node:?} has no {} keys", track.name()))?;
            let gone = match t {
                NodeTrack::Translation(t) | NodeTrack::Scaling(t) => t.keys.iter().position(|k| k.frame == *frame).map(|i| t.keys.remove(i)).is_some(),
                NodeTrack::Rotation(t) => t.keys.iter().position(|k| k.frame == *frame).map(|i| t.keys.remove(i)).is_some(),
            };
            if !gone {
                return Err(format!("{node:?} has no {} key at {frame}", track.name()));
            }
            Ok(format!("{node:?} {}: the key at {frame} deleted", track.name()))
        }
        Op::SetTrack { node, track, interpolation, global_sequence } => {
            if let Some(i) = interpolation.filter(|i| *i > 3) {
                return Err(format!("interpolation {i}: 0 to 3 ({})", INTERPOLATIONS.join(", ")));
            }
            let globals = m.global_sequences().len() as i32;
            if let Some(g) = global_sequence.filter(|g| *g < -1 || *g >= globals) {
                return Err(format!("no global sequence {g}: there are {globals} (-1 for none)"));
            }
            let n = node_named(m, node)?;
            if !n.tracks.iter().any(|t| track.of(t)) {
                n.tracks.push(match track {
                    TrackKind::Translation => NodeTrack::Translation(empty()),
                    TrackKind::Rotation => NodeTrack::Rotation(empty()),
                    TrackKind::Scaling => NodeTrack::Scaling(empty()),
                });
            }
            let (i, g) = match n.tracks.iter_mut().find(|t| track.of(t)).expect("made") {
                NodeTrack::Translation(t) | NodeTrack::Scaling(t) => {
                    interpolate(t, *interpolation, *global_sequence);
                    (t.interpolation, t.global_sequence)
                }
                NodeTrack::Rotation(t) => {
                    interpolate(t, *interpolation, *global_sequence);
                    (t.interpolation, t.global_sequence)
                }
            };
            Ok(format!("{node:?} {}: {}, global sequence {g}", track.name(), INTERPOLATIONS.get(i as usize).unwrap_or(&"?")))
        }
        Op::DeleteTrack { node, track } => {
            let n = node_named(m, node)?;
            let before = n.tracks.len();
            n.tracks.retain(|t| !track.of(t));
            if n.tracks.len() == before {
                return Err(format!("{node:?} has no {} keys", track.name()));
            }
            Ok(format!("{node:?}: its {} keys deleted", track.name()))
        }
        Op::AddBone { name, parent, pivot } => {
            if name.is_empty() || name.len() >= 80 {
                return Err(format!("the name {name:?}: 1 to 79 bytes"));
            }
            let ids = node_ids(m);
            if ids.iter().any(|n| n.0 == *name) {
                return Err(format!("a node is named {name:?} already"));
            }
            let parent_id = match parent {
                Some(p) => ids.iter().find(|n| n.0 == *p).ok_or(format!("no node named {p:?} to be the parent"))?.1,
                None => u32::MAX,
            };
            // The next id: after the pivots (one a node, those kept as bytes
            // too) and every node read.
            let pivots = m.pivots().len() as u32;
            let id = ids.iter().map(|n| n.1 + 1).max().unwrap_or(0).max(pivots);
            if !m.chunks.iter().any(|c| matches!(c, Chunk::Pivots(_))) {
                let at = place_of(m, b"PIVT");
                m.chunks.insert(at, Chunk::Pivots(Vec::new()));
            }
            let p = items_mut!(m, Pivots).expect("made");
            p.resize(id as usize, [0.0; 3]);
            p.push(*pivot);
            if !m.chunks.iter().any(|c| matches!(c, Chunk::Bones(_))) {
                let at = place_of(m, b"BONE");
                m.chunks.insert(at, Chunk::Bones(Vec::new()));
            }
            let node = Node { name: Fixed::new(name, 80), object_id: id, parent_id, flags: 0x100, tracks: Vec::new() };
            items_mut!(m, Bones).expect("made").push(crate::Bone { node, geoset_id: u32::MAX, geoset_animation_id: u32::MAX });
            Ok(format!("bone {name:?} added: object id {id}, pivot {pivot:?}{}", parent.as_ref().map(|p| format!(", under {p:?}")).unwrap_or_default()))
        }
        Op::SetParent { node, parent } => {
            let ids = node_ids(m);
            let me = ids.iter().find(|n| n.0 == *node).ok_or(format!("no node named {node:?}"))?.1;
            let parent_id = match parent {
                None => u32::MAX,
                Some(p) => {
                    let pid = ids.iter().find(|n| n.0 == *p).ok_or(format!("no node named {p:?} to be the parent"))?.1;
                    // Not under itself, nor under what's under it.
                    let mut at = pid;
                    for _ in 0..=ids.len() {
                        if at == me {
                            return Err(format!("{p:?} is {node:?} or under it: a node can't be under itself"));
                        }
                        match ids.iter().find(|n| n.1 == at) {
                            Some(n) if n.2 != u32::MAX => at = n.2,
                            _ => break,
                        }
                    }
                    pid
                }
            };
            node_named(m, node)?.parent_id = parent_id;
            Ok(match parent {
                Some(p) => format!("{node:?} is under {p:?}"),
                None => format!("{node:?} is at the top"),
            })
        }
        Op::SetPivot { node, pivot } => {
            let id = node_named(m, node)?.object_id as usize;
            let p = items_mut!(m, Pivots).filter(|p| id < p.len()).ok_or(format!("{node:?} has no pivot (object id {id})"))?;
            p[id] = *pivot;
            Ok(format!("{node:?}'s pivot: {pivot:?}"))
        }
        Op::Rig { geoset, vertices, bones } => {
            if bones.is_empty() {
                return Err("no bones to give the vertices".into());
            }
            let ids = node_ids(m);
            let helpers = m.bones().len() + m.helpers().len();
            let mut chosen = Vec::new();
            for (name, _) in bones {
                let at = ids.iter().position(|n| n.0 == *name).ok_or(format!("no bone named {name:?}"))?;
                if at >= helpers {
                    return Err(format!("{name:?} isn't a bone or a helper: vertices go with those"));
                }
                if chosen.contains(&ids[at].1) {
                    return Err(format!("{name:?} given twice"));
                }
                chosen.push(ids[at].1);
            }
            let version = m.version();
            let geosets = items_mut!(m, Geosets).ok_or("the model has no geosets")?;
            let n = geosets.len();
            let g = geosets.get_mut(*geoset).ok_or(format!("no geoset {geoset}: there are {n}"))?;
            let picked = pick(g, vertices, &ids)?;
            if picked.is_empty() {
                return Err("no vertex picked".into());
            }
            // Reforged's skin: four bones at most, weights out of 255.
            let skin = g.skin.is_some();
            let weights: Vec<u16> = if skin {
                if bones.len() > 4 {
                    return Err(format!("{} bones: a vertex has 4 at most", bones.len()));
                }
                let given: Vec<f32> = bones.iter().map(|b| b.1.unwrap_or(1.0)).collect();
                if given.iter().any(|w| !(w.is_finite() && *w > 0.0)) {
                    return Err("a weight: a number above 0".into());
                }
                let sum: f32 = given.iter().sum();
                let mut w: Vec<u16> = given.iter().map(|x| (x / sum * 255.0).floor() as u16).collect();
                let short = 255 - w.iter().sum::<u16>();
                w[0] += short;
                w
            } else {
                Vec::new()
            };
            // The matrix group of those bones: found, or added.
            let mut groups = groups_of(g);
            let group = match groups.iter().position(|gr| *gr == chosen) {
                Some(i) => i,
                None => {
                    groups.push(chosen.clone());
                    groups.len() - 1
                }
            };
            g.vertex_groups.resize(g.vertices.len(), 0);
            let is_picked = |v: usize| picked.binary_search(&v).is_ok();
            // The groups vertices have now: the others' and this one; those
            // no vertex has any longer out, the rest renumbered.
            let used: std::collections::BTreeSet<usize> = g.vertex_groups.iter().enumerate().filter(|(v, _)| !is_picked(*v)).map(|(_, gr)| *gr as usize).chain([group]).collect();
            if used.len() > 256 {
                return Err("more than 256 matrix groups in the geoset".into());
            }
            let renumber: std::collections::HashMap<usize, usize> = used.iter().enumerate().map(|(new, old)| (*old, new)).collect();
            for (v, gr) in g.vertex_groups.iter_mut().enumerate() {
                *gr = if is_picked(v) { renumber[&group] } else { renumber[&(*gr as usize)] } as u8;
            }
            let kept: Vec<Vec<u32>> = used.iter().map(|i| groups[*i].clone()).collect();
            g.matrix_groups = kept.iter().map(|gr| gr.len() as u32).collect();
            g.matrix_indices = kept.into_iter().flatten().collect();
            if skin {
                let wide = version >= 1400;
                let b = g.skin.as_mut().expect("skin");
                let width = if wide { 2 } else { 1 };
                b.resize(g.vertices.len() * 8 * width, 0);
                for &v in &picked {
                    let mut entry = [0u16; 8];
                    for (k, id) in chosen.iter().enumerate() {
                        entry[k] = *id as u16;
                        entry[4 + k] = weights[k];
                    }
                    for (k, e) in entry.iter().enumerate() {
                        let at = (v * 8 + k) * width;
                        if wide {
                            b[at..at + 2].copy_from_slice(&e.to_le_bytes());
                        } else {
                            b[at] = *e as u8;
                        }
                    }
                }
            }
            let names: Vec<&str> = bones.iter().map(|b| b.0.as_str()).collect();
            Ok(format!("geoset {geoset}: {} vertices given to {}{}; {} matrix groups", picked.len(), names.join(", "), if skin { format!(" (skin weights {weights:?})") } else { String::new() }, g.matrix_groups.len()))
        }
        Op::ImportGeoset { from, geoset, bones } => {
            let version = m.version();
            if from.version() != version {
                return Err(format!("the other model is version {}, this one {version}: the same is needed", from.version()));
            }
            let n = from.geosets().len();
            let mut g = from.geosets().get(*geoset).ok_or(format!("the other model has no geoset {geoset}: it has {n}"))?.clone();
            // Its bones here: by name (the missing added), or one.
            let theirs = node_ids(from);
            let src_groups = groups_of(&g);
            let mut used: Vec<u32> = src_groups.iter().flatten().copied().collect();
            if let Some(skin) = g.skin_of(version) {
                used.extend(skin.iter().flat_map(|e| (0..4).filter(|k| e[4 + k] > 0).map(|k| e[k] as u32)));
            }
            used.sort_unstable();
            used.dedup();
            let name_of = |id: u32| theirs.iter().find(|n| n.1 == id).map(|n| n.0.clone());
            let mut map: std::collections::HashMap<u32, u32> = std::collections::HashMap::new();
            let mut added_bones = Vec::new();
            match bones {
                BoneMatch::To(name) => {
                    let ours = node_ids(m);
                    let at = ours.iter().position(|n| n.0 == *name).ok_or(format!("no bone named {name:?}"))?;
                    if at >= m.bones().len() + m.helpers().len() {
                        return Err(format!("{name:?} isn't a bone or a helper"));
                    }
                    for id in &used {
                        map.insert(*id, ours[at].1);
                    }
                }
                BoneMatch::ByName { add_missing } => {
                    let mut missing = Vec::new();
                    for id in &used {
                        let name = name_of(*id).ok_or(format!("the other model's geoset names node {id}, which it hasn't (or keeps as bytes)"))?;
                        match node_ids(m).iter().find(|n| n.0 == name) {
                            Some(n) => {
                                map.insert(*id, n.1);
                            }
                            None => missing.push(*id),
                        }
                    }
                    if !missing.is_empty() && !add_missing {
                        let names: Vec<String> = missing.iter().filter_map(|id| name_of(*id)).collect();
                        return Err(format!("this model has no {}: add them (add_missing) or give the geoset to one bone", names.join(", ")));
                    }
                    // Each missing one with its parents first.
                    let mut queue = missing.clone();
                    while let Some(id) = queue.first().copied() {
                        let Some((name, _, parent)) = theirs.iter().find(|n| n.1 == id).cloned() else { queue.remove(0); continue };
                        let parent_name = (parent != u32::MAX).then(|| name_of(parent)).flatten();
                        if let Some(pn) = &parent_name {
                            if !node_ids(m).iter().any(|n| n.0 == *pn) && !queue.contains(&parent) {
                                queue.insert(0, parent);
                                continue;
                            }
                            if !node_ids(m).iter().any(|n| n.0 == *pn) {
                                // Its parent's still to come: after it.
                                let p = queue.iter().position(|q| *q == parent).expect("queued");
                                queue.remove(0);
                                queue.insert(p, id);
                                continue;
                            }
                        }
                        queue.remove(0);
                        if node_ids(m).iter().any(|n| n.0 == name) {
                            continue;
                        }
                        let pivot = from.pivots().get(id as usize).copied().unwrap_or([0.0; 3]);
                        apply_to(m, &Op::AddBone { name: name.clone(), parent: parent_name, pivot })?;
                        added_bones.push(name);
                    }
                    for id in &missing {
                        let name = name_of(*id).expect("named");
                        map.insert(*id, node_ids(m).iter().find(|n| n.0 == name).expect("added").1);
                    }
                }
            }
            // Its matrix groups and skin by this model's ids; groups made
            // the same by it (one bone) merged.
            let mut groups: Vec<Vec<u32>> = Vec::new();
            let mut renumber = Vec::new();
            for gr in &src_groups {
                let mut ids: Vec<u32> = gr.iter().map(|id| map[id]).collect();
                ids.dedup();
                let i = groups.iter().position(|x| *x == ids).unwrap_or_else(|| {
                    groups.push(ids);
                    groups.len() - 1
                });
                renumber.push(i as u8);
            }
            for v in &mut g.vertex_groups {
                *v = renumber.get(*v as usize).copied().unwrap_or(0);
            }
            g.matrix_groups = groups.iter().map(|x| x.len() as u32).collect();
            g.matrix_indices = groups.into_iter().flatten().collect();
            if let Some(skin) = g.skin_of(version) {
                let wide = version >= 1400;
                let mut out = Vec::new();
                for e in skin {
                    for k in 0..8 {
                        let v = if k < 4 && e[4 + k] > 0 { map.get(&(e[k] as u32)).copied().unwrap_or(0) as u16 } else { e[k] };
                        if wide { out.extend(v.to_le_bytes()) } else { out.push(v as u8) }
                    }
                }
                g.skin = Some(out);
            }
            // Its material, a new one: its textures here.
            let mat = from.materials().get(g.material_id as usize).ok_or(format!("the other model's geoset has material {}, which it hasn't", g.material_id))?.clone();
            let mut mat = mat;
            let mut textures_added = 0;
            for l in &mut mat.layers {
                let offsets = slot_offsets(l, version)?;
                let t = from.textures().get(l.texture_id as usize).ok_or(format!("the other model has no texture {}", l.texture_id))?;
                l.texture_id = texture_in(m, t, &mut textures_added);
                for at in offsets {
                    let id = u32::from_le_bytes(l.rest[at..at + 4].try_into().expect("4"));
                    let t = from.textures().get(id as usize).ok_or(format!("the other model has no texture {id}"))?;
                    let ours = texture_in(m, t, &mut textures_added);
                    l.rest[at..at + 4].copy_from_slice(&ours.to_le_bytes());
                }
                // Its texture animation is the other model's (kept as bytes).
                l.texture_animation_id = u32::MAX;
            }
            if !m.chunks.iter().any(|c| matches!(c, Chunk::Materials(_))) {
                let at = place_of(m, b"MTLS");
                m.chunks.insert(at, Chunk::Materials(Vec::new()));
            }
            let mats = items_mut!(m, Materials).expect("made");
            mats.push(mat);
            let material = mats.len() - 1;
            g.material_id = material as u32;
            let sequences = m.sequences().len();
            g.sequence_extents = vec![g.extent; sequences];
            if !m.chunks.iter().any(|c| matches!(c, Chunk::Geosets(_))) {
                let at = place_of(m, b"GEOS");
                m.chunks.insert(at, Chunk::Geosets(Vec::new()));
            }
            let geosets = items_mut!(m, Geosets).expect("made");
            geosets.push(g);
            let index = geosets.len() - 1;
            // Its visibility: its animation, its keys by the animations' names.
            let visibility = match from.geoset_animations().iter().find(|a| a.geoset_id == *geoset as u32) {
                None => "always shown".to_string(),
                Some(src) => {
                    let (to, from_seqs) = (m.sequences().to_vec(), from.sequences().to_vec());
                    let (alpha, n) = src.alpha_track().map_or((None, 0), |t| remap_keys(&t, &from_seqs, &to));
                    let (color, c) = src.color_track().map_or((None, 0), |t| remap_keys(&t, &from_seqs, &to));
                    let a = geoset_animation(m, index);
                    (a.alpha, a.flags, a.color) = (src.alpha, src.flags, src.color);
                    a.set_tracks(alpha.as_ref(), color.as_ref());
                    if src.alpha_track().is_some() || src.color_track().is_some() { format!("its visibility's keys of {} animation(s) of the same names", n.max(c)) } else { "its visibility".to_string() }
                }
            };
            Ok(format!(
                "geoset {geoset} imported as geoset {index}: material {material}, {textures_added} texture(s) added{}; {visibility}",
                if added_bones.is_empty() { String::new() } else { format!(", bones added (no keys): {}", added_bones.join(", ")) }
            ))
        }
        Op::ImportSequence { from, sequence, name, start } => {
            let n = from.sequences().len();
            let seq = from.sequences().get(*sequence).ok_or(format!("the other model has no animation {sequence}: it has {n}"))?.clone();
            let last = m.sequences().iter().map(|s| s.end).max();
            let begin = match start {
                Some(s) => *s,
                // After the last, rounded up to a hundred, a hundred on.
                None => last.map_or(0, |e| (e / 100 + 2) * 100),
            };
            let length = seq.end - seq.start;
            let end = begin.checked_add(length).ok_or("the frames run past the largest")?;
            if let Some(o) = m.sequences().iter().find(|s| s.start <= end && begin <= s.end) {
                return Err(format!("frames {begin}-{end} overlap {:?} ({}-{})", o.name.text(), o.start, o.end));
            }
            let shift = begin as i32 - seq.start as i32;
            let (a, b) = (seq.start as i32, seq.end as i32);
            // Their nodes' tracks by name.
            let mut theirs: Vec<(String, Vec<NodeTrack>)> = Vec::new();
            let mut add = |n: &Node| theirs.push((n.name.text(), n.tracks.clone()));
            from.bones().iter().for_each(|b| add(&b.node));
            from.helpers().iter().for_each(&mut add);
            from.lights().iter().for_each(|l| add(&l.node));
            from.emitters2().iter().for_each(|e| add(&e.node));
            from.ribbons().iter().for_each(|r| add(&r.node));
            let (mut keys, mut nodes, mut missing) = (0, 0, Vec::new());
            let mut ours = nodes_mut(m);
            for (name, tracks) in &theirs {
                let Some(node) = ours.iter_mut().find(|n| n.name.text() == *name) else {
                    if tracks.iter().any(|t| match t {
                        NodeTrack::Translation(t) | NodeTrack::Scaling(t) => t.global_sequence < 0 && t.keys.iter().any(|k| k.frame >= a && k.frame <= b),
                        NodeTrack::Rotation(t) => t.global_sequence < 0 && t.keys.iter().any(|k| k.frame >= a && k.frame <= b),
                    }) {
                        missing.push(name.clone());
                    }
                    continue;
                };
                let mut moved = false;
                for t in tracks {
                    let kind = match t {
                        NodeTrack::Translation(_) => TrackKind::Translation,
                        NodeTrack::Rotation(_) => TrackKind::Rotation,
                        NodeTrack::Scaling(_) => TrackKind::Scaling,
                    };
                    let global = match t {
                        NodeTrack::Translation(t) | NodeTrack::Scaling(t) => t.global_sequence >= 0 || !t.keys.iter().any(|k| k.frame >= a && k.frame <= b),
                        NodeTrack::Rotation(t) => t.global_sequence >= 0 || !t.keys.iter().any(|k| k.frame >= a && k.frame <= b),
                    };
                    if global {
                        continue;
                    }
                    if !node.tracks.iter().any(|x| kind.of(x)) {
                        node.tracks.push(match t {
                            NodeTrack::Translation(t) => NodeTrack::Translation(crate::Track { interpolation: t.interpolation, global_sequence: -1, keys: Vec::new() }),
                            NodeTrack::Rotation(t) => NodeTrack::Rotation(crate::Track { interpolation: t.interpolation, global_sequence: -1, keys: Vec::new() }),
                            NodeTrack::Scaling(t) => NodeTrack::Scaling(crate::Track { interpolation: t.interpolation, global_sequence: -1, keys: Vec::new() }),
                        });
                    }
                    let dst = node.tracks.iter_mut().find(|x| kind.of(x)).expect("made");
                    keys += match (t, dst) {
                        (NodeTrack::Translation(s), NodeTrack::Translation(d)) | (NodeTrack::Scaling(s), NodeTrack::Scaling(d)) => copy_keys(s, d, a, b, shift, false),
                        (NodeTrack::Rotation(s), NodeTrack::Rotation(d)) => copy_keys(s, d, a, b, shift, true),
                        _ => 0,
                    };
                    moved = true;
                }
                nodes += moved as usize;
            }
            let mut new = seq.clone();
            if let Some(nm) = name {
                if nm.len() >= 80 {
                    return Err(format!("the name {nm:?}: 79 bytes at most"));
                }
                new.name = Fixed::new(nm, 80);
            }
            (new.start, new.end) = (begin, end);
            let shown = new.name.text();
            if !m.chunks.iter().any(|c| matches!(c, Chunk::Sequences(_))) {
                let at = place_of(m, b"SEQS");
                m.chunks.insert(at, Chunk::Sequences(Vec::new()));
            }
            items_mut!(m, Sequences).expect("made").push(new);
            for g in items_mut!(m, Geosets).into_iter().flatten() {
                let e = g.extent;
                g.sequence_extents.push(e);
            }
            Ok(format!(
                "animation {shown:?} imported at {begin}-{end}: {keys} keys of {nodes} nodes{}; geosets' visibility not imported",
                if missing.is_empty() { String::new() } else { format!("; nodes this model hasn't, their keys left out: {}", missing.join(", ")) }
            ))
        }
        Op::SplitGeoset { geoset, vertices } => {
            let (index, moved) = split(m, *geoset, vertices)?;
            Ok(format!("geoset {geoset}: {moved} triangle(s) split off into geoset {index}"))
        }
        Op::AddTeamColor { geoset, vertices } => {
            let version = m.version();
            if version >= 1100 {
                return Err("an HD material's team colour is its layer's team colour slot (4): not done".into());
            }
            let n = m.geosets().len();
            let g = m.geosets().get(*geoset).ok_or(format!("no geoset {geoset}: there are {n}"))?;
            // Those triangles in a geoset of their own (the whole one when all).
            let target = match vertices {
                Some(v) => {
                    let ids = node_ids(m);
                    let picked = pick(g, v, &ids)?;
                    let tris = triangles(g)?;
                    let inside = tris.iter().filter(|t| t.iter().all(|x| picked.binary_search(x).is_ok())).count();
                    if inside == tris.len() { *geoset } else { split(m, *geoset, v)?.0 }
                }
                None => *geoset,
            };
            let g = &m.geosets()[target];
            let mut mat = m.materials().get(g.material_id as usize).ok_or(format!("the geoset's material {} isn't there", g.material_id))?.clone();
            let first = mat.layers.first().cloned().ok_or("the geoset's material has no layers")?;
            if m.textures().get(first.texture_id as usize).is_some_and(|t| t.replaceable_id == 1) {
                return Err("the geoset's material has team colour already".into());
            }
            let mut added = 0;
            let tc = texture_in(m, &crate::Texture { replaceable_id: 1, path: Fixed::new("", 260), flags: 0 }, &mut added);
            let mut layer = first.clone();
            (layer.filter_mode, layer.texture_id, layer.texture_animation_id, layer.coord_id, layer.alpha) = (0, tc, u32::MAX, 0, 1.0);
            layer.shading = 1 | (first.shading & 16);
            if version == 800 {
                layer.rest.clear();
            }
            if mat.layers[0].filter_mode == 0 {
                mat.layers[0].filter_mode = 2;
            }
            mat.layers.insert(0, layer);
            let mats = items_mut!(m, Materials).expect("there");
            mats.push(mat);
            let material = mats.len() - 1;
            items_mut!(m, Geosets).expect("there")[target].material_id = material as u32;
            Ok(format!("geoset {target}: team colour under it (material {material}{})", if target != *geoset { format!("; split off geoset {geoset}") } else { String::new() }))
        }
        Op::FlipNormals { geoset, faces } => {
            let n = m.geosets().len();
            if let Some(g) = geoset.filter(|g| *g >= n) {
                return Err(format!("no geoset {g}: there are {n}"));
            }
            let mut count = 0;
            for (i, g) in items_mut!(m, Geosets).into_iter().flatten().enumerate() {
                if geoset.is_some_and(|x| x != i) {
                    continue;
                }
                if *faces {
                    triangles(g)?;
                    for f in g.faces.chunks_exact_mut(3) {
                        f.swap(1, 2);
                    }
                }
                for v in &mut g.normals {
                    *v = v.map(|c| -c);
                }
                count += g.normals.len();
            }
            Ok(format!("{count} normals turned round{}", if *faces { ", the triangles too" } else { "" }))
        }
        Op::RecalculateNormals { geoset, angle } => {
            let n = m.geosets().len();
            if let Some(g) = geoset.filter(|g| *g >= n) {
                return Err(format!("no geoset {g}: there are {n}"));
            }
            if !(0.0..=180.0).contains(angle) {
                return Err(format!("the angle {angle}: 0 to 180 degrees"));
            }
            let cos = angle.to_radians().cos();
            let mut count = 0;
            for (i, g) in items_mut!(m, Geosets).into_iter().flatten().enumerate() {
                if geoset.is_some_and(|x| x != i) {
                    continue;
                }
                let tris = triangles(g)?;
                let face: Vec<[f32; 3]> = tris.iter().map(|t| {
                    let [a, b, c] = t.map(|v| g.vertices[v]);
                    let (u, w) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
                    [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]]
                }).collect();
                let unit = |v: [f32; 3]| {
                    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
                    if l > 0.0 { v.map(|c| c / l) } else { v }
                };
                // Each vertex's triangles; the vertices at each place.
                let mut of: Vec<Vec<usize>> = vec![Vec::new(); g.vertices.len()];
                for (f, t) in tris.iter().enumerate() {
                    for v in t {
                        of[*v].push(f);
                    }
                }
                let key = |p: [f32; 3]| p.map(|c| (c * 1000.0).round() as i64);
                let mut at: std::collections::HashMap<[i64; 3], Vec<usize>> = std::collections::HashMap::new();
                for (v, p) in g.vertices.iter().enumerate() {
                    at.entry(key(*p)).or_default().push(v);
                }
                let mut normals = Vec::with_capacity(g.vertices.len());
                for v in 0..g.vertices.len() {
                    let own = unit(of[v].iter().fold([0.0; 3], |s, f| [s[0] + face[*f][0], s[1] + face[*f][1], s[2] + face[*f][2]]));
                    let mut sum = [0.0f32; 3];
                    let mut seen = std::collections::HashSet::new();
                    for other in &at[&key(g.vertices[v])] {
                        for f in &of[*other] {
                            if !seen.insert(*f) {
                                continue;
                            }
                            let u = unit(face[*f]);
                            if *other == v || u[0] * own[0] + u[1] * own[1] + u[2] * own[2] >= cos - 1e-6 {
                                sum = [sum[0] + face[*f][0], sum[1] + face[*f][1], sum[2] + face[*f][2]];
                            }
                        }
                    }
                    let n = unit(sum);
                    normals.push(if n == [0.0; 3] { g.normals.get(v).copied().unwrap_or([0.0, 0.0, 1.0]) } else { n });
                }
                count += normals.len();
                g.normals = normals;
            }
            Ok(format!("{count} normals made again from the triangles (shared across seams under {angle} degrees){}", if m.version() >= 1100 { "; the tangents left as they were" } else { "" }))
        }
        Op::TransformVertices { geoset, vertices, about, scale, rotate, translate } => {
            if scale.iter().any(|k| !k.is_finite() || *k == 0.0) {
                return Err(format!("the scale {scale:?}: numbers, none 0"));
            }
            let ids = node_ids(m);
            let n = m.geosets().len();
            let g = items_mut!(m, Geosets).and_then(|v| v.get_mut(*geoset)).ok_or(format!("no geoset {geoset}: there are {n}"))?;
            let picked = pick(g, vertices, &ids)?;
            if picked.is_empty() {
                return Err("no vertex picked".into());
            }
            let c = about.unwrap_or_else(|| {
                let b = bounds(picked.iter().map(|i| g.vertices[*i])).expect("some");
                std::array::from_fn(|k| (b.min[k] + b.max[k]) / 2.0)
            });
            let r = rotation(*rotate);
            for &i in &picked {
                let v = g.vertices[i];
                let local: [f32; 3] = std::array::from_fn(|k| (v[k] - c[k]) * scale[k]);
                let t = turn(&r, local);
                g.vertices[i] = std::array::from_fn(|k| t[k] + c[k] + translate[k]);
                if let Some(nrm) = g.normals.get_mut(i) {
                    // A normal goes with the inverse of the scale.
                    let s: [f32; 3] = std::array::from_fn(|k| nrm[k] / scale[k]);
                    let t = turn(&r, s);
                    let l = (t[0] * t[0] + t[1] * t[1] + t[2] * t[2]).sqrt();
                    if l > 0.0 {
                        *nrm = t.map(|x| x / l);
                    }
                }
            }
            if let Some(e) = bounds(g.vertices.iter().copied()) {
                g.extent = e;
            }
            let mut did = Vec::new();
            if *scale != [1.0; 3] {
                did.push(format!("scaled by {scale:?}"));
            }
            if *rotate != [0.0; 3] {
                did.push(format!("turned by {rotate:?} degrees"));
            }
            if *translate != [0.0; 3] {
                did.push(format!("moved by {translate:?}"));
            }
            Ok(format!("geoset {geoset}: {} vertices {} (about {c:?})", picked.len(), if did.is_empty() { "left as they were".to_string() } else { did.join(", ") }))
        }
        Op::DeleteVertices { geoset, vertices } => {
            let version = m.version();
            let ids = node_ids(m);
            let n = m.geosets().len();
            let g = m.geosets().get(*geoset).ok_or(format!("no geoset {geoset}: there are {n}"))?.clone();
            let picked = pick(&g, vertices, &ids)?;
            if picked.is_empty() {
                return Err("no vertex picked".into());
            }
            let tris = triangles(&g)?;
            let kept: Vec<[usize; 3]> = tris.iter().filter(|t| !t.iter().any(|v| picked.binary_search(v).is_ok())).copied().collect();
            if kept.is_empty() {
                return Err("every triangle would go: delete the geoset (delete_geoset)".into());
            }
            let mut used: Vec<usize> = kept.iter().flatten().copied().collect();
            used.sort_unstable();
            used.dedup();
            let out = subset(&g, &used, &kept, version);
            let said = format!("geoset {geoset}: {} triangles and {} vertices deleted", tris.len() - kept.len(), g.vertices.len() - used.len());
            items_mut!(m, Geosets).expect("there")[*geoset] = out;
            Ok(said)
        }
        Op::SetGeosetAlpha { geoset, frame, alpha } => {
            let n = m.geosets().len();
            if *geoset >= n {
                return Err(format!("no geoset {geoset}: there are {n}"));
            }
            if !(0.0..=1.0).contains(alpha) {
                return Err(format!("the alpha {alpha}: 0 to 1"));
            }
            let seqs = m.sequences().to_vec();
            let a = geoset_animation(m, *geoset);
            match frame {
                None => {
                    a.alpha = *alpha;
                    Ok(format!("geoset {geoset}: alpha {alpha} all through{}", if a.alpha_track().is_some() { " (where its keys don't say)" } else { "" }))
                }
                Some(f) => {
                    let mut track = a.alpha_track().unwrap_or(crate::Track { interpolation: 0, global_sequence: -1, keys: Vec::new() });
                    if track.global_sequence >= 0 {
                        return Err(format!("geoset {geoset}'s alpha is a global sequence's: not keyed in an animation"));
                    }
                    // The animation's first key: its start's, as it was —
                    // one key alone holds all through it in the game.
                    let mut also = String::new();
                    if let Some(seq) = seqs.iter().find(|s| s.start as i32 <= *f && *f <= s.end as i32)
                        && *f > seq.start as i32
                        && !track.keys.iter().any(|k| k.frame >= seq.start as i32 && k.frame <= seq.end as i32)
                    {
                        let was = a.alpha_at(seq.start, seq.start, seq.end);
                        set_key(&mut track, seq.start as i32, was, None);
                        also = format!(", and at its animation's start {} ({was}) as it was", seq.start);
                    }
                    let what = set_key(&mut track, *f, *alpha, None);
                    let color = a.color_track();
                    a.set_tracks(Some(&track), color.as_ref());
                    Ok(format!("geoset {geoset}: the alpha key at {f} {what} ({alpha}){also}"))
                }
            }
        }
        Op::DeleteGeosetAlphaKey { geoset, frame } => {
            let a = m.geoset_animations().iter().find(|a| a.geoset_id == *geoset as u32).ok_or(format!("geoset {geoset} has no animation"))?;
            let mut track = a.alpha_track().ok_or(format!("geoset {geoset} has no alpha keys"))?;
            let before = track.keys.len();
            track.keys.retain(|k| k.frame != *frame);
            if track.keys.len() == before {
                return Err(format!("geoset {geoset} has no alpha key at {frame}"));
            }
            let a = geoset_animation(m, *geoset);
            let color = a.color_track();
            a.set_tracks((!track.keys.is_empty()).then_some(&track), color.as_ref());
            Ok(format!("geoset {geoset}: the alpha key at {frame} deleted"))
        }
        Op::SetEmitter { name, set } => {
            let f = set.as_ref();
            let textures = m.textures().len() as u32;
            if let Some(t) = f.texture.filter(|t| *t >= textures) {
                return Err(format!("no texture {t}: there are {textures}"));
            }
            if let Some(x) = f.filter_mode.filter(|x| *x as usize >= EMITTER_FILTER_MODES.len()) {
                return Err(format!("filter mode {x}: 0 to 4 ({})", EMITTER_FILTER_MODES.join(", ")));
            }
            if f.rows == Some(0) || f.columns == Some(0) {
                return Err("rows and columns: 1 at least".into());
            }
            let es = items_mut!(m, Emitters2).ok_or("the model has no particle emitters")?;
            let e = es.iter_mut().find(|e| e.node.name.text() == *name).ok_or(format!("no particle emitter named {name:?}"))?;
            let mut keyed = Vec::new();
            macro_rules! put {
                ($field:ident, $tag:expr) => {
                    if let Some(v) = f.$field {
                        e.$field = v;
                        let tag: &[u8; 4] = $tag;
                        if e.tracks.iter().any(|(t, _)| t == tag) {
                            keyed.push(stringify!($field));
                        }
                    }
                };
                ($field:ident) => {
                    if let Some(v) = f.$field {
                        e.$field = v;
                    }
                };
            }
            put!(speed, b"KP2S");
            put!(variation, b"KP2R");
            put!(latitude, b"KP2L");
            put!(gravity, b"KP2G");
            put!(emission_rate, b"KP2E");
            put!(width, b"KP2W");
            put!(length, b"KP2N");
            put!(life_span);
            put!(filter_mode);
            put!(rows);
            put!(columns);
            put!(head_or_tail);
            put!(tail_length);
            put!(time_middle);
            put!(head_intervals);
            put!(head_decay_intervals);
            put!(tail_intervals);
            put!(tail_decay_intervals);
            put!(priority_plane);
            put!(replaceable_id);
            if let Some(v) = f.colors {
                e.segment_colors = v;
            }
            if let Some(v) = f.alphas {
                e.segment_alphas = v;
            }
            if let Some(v) = f.scaling {
                e.segment_scaling = v;
            }
            if let Some(t) = f.texture {
                e.texture_id = t;
            }
            if let Some(v) = f.squirt {
                e.squirt = v as u32;
            }
            for (on, flag) in [(f.unshaded, 0x8000), (f.sort_far_z, 0x10000), (f.line_emitter, 0x20000), (f.unfogged, 0x40000), (f.model_space, 0x80000), (f.xy_quad, 0x100000)] {
                bit(&mut e.node.flags, flag, on);
            }
            let said = if keyed.is_empty() { String::new() } else { format!(" (a track keys {}: its keys stand)", keyed.join(", ")) };
            Ok(format!("particle emitter {name:?} set{said}"))
        }
        Op::AddEmitter { name, parent, pivot, like } => {
            if name.is_empty() || name.len() >= 80 {
                return Err(format!("the name {name:?}: 1 to 79 bytes"));
            }
            let ids = node_ids(m);
            if ids.iter().any(|n| n.0 == *name) || m.emitters2().iter().any(|e| e.node.name.text() == *name) {
                return Err(format!("a node is named {name:?} already"));
            }
            let parent_id = match parent {
                Some(p) => ids.iter().find(|n| n.0 == *p).ok_or(format!("no node named {p:?} to be the parent"))?.1,
                None => u32::MAX,
            };
            let mut e = match like {
                Some(l) => m.emitters2().iter().find(|e| e.node.name.text() == *l).cloned().ok_or(format!("no particle emitter named {l:?}"))?,
                None => {
                    if m.textures().is_empty() {
                        return Err("the model has no textures: add one first (add_texture)".into());
                    }
                    crate::Emitter2 {
                        node: Node { name: Fixed::new("", 80), object_id: 0, parent_id: u32::MAX, flags: 0x1000, tracks: Vec::new() },
                        speed: 50.0,
                        variation: 0.0,
                        latitude: 0.0,
                        gravity: 0.0,
                        life_span: 1.0,
                        emission_rate: 10.0,
                        length: 20.0,
                        width: 20.0,
                        filter_mode: 0,
                        rows: 1,
                        columns: 1,
                        head_or_tail: 0,
                        tail_length: 0.0,
                        time_middle: 0.5,
                        segment_colors: [[1.0; 3]; 3],
                        segment_alphas: [255, 255, 0],
                        segment_scaling: [10.0, 10.0, 10.0],
                        head_intervals: [0, 0, 1],
                        head_decay_intervals: [0, 0, 1],
                        tail_intervals: [0, 0, 1],
                        tail_decay_intervals: [0, 0, 1],
                        texture_id: 0,
                        squirt: 0,
                        priority_plane: 0,
                        replaceable_id: 0,
                        tracks: Vec::new(),
                    }
                }
            };
            // Its id the next, its pivot there.
            let pivots = m.pivots().len() as u32;
            let most = ids.iter().map(|n| n.1 + 1).chain(m.emitters2().iter().map(|e| e.node.object_id + 1)).max().unwrap_or(0);
            let id = most.max(pivots);
            if !m.chunks.iter().any(|c| matches!(c, Chunk::Pivots(_))) {
                let at = place_of(m, b"PIVT");
                m.chunks.insert(at, Chunk::Pivots(Vec::new()));
            }
            let p = items_mut!(m, Pivots).expect("made");
            p.resize(id as usize, [0.0; 3]);
            p.push(*pivot);
            e.node.name = Fixed::new(name, 80);
            e.node.object_id = id;
            e.node.parent_id = parent_id;
            if !m.chunks.iter().any(|c| matches!(c, Chunk::Emitters2(_))) {
                let at = place_of(m, b"PRE2");
                m.chunks.insert(at, Chunk::Emitters2(Vec::new()));
            }
            items_mut!(m, Emitters2).expect("made").push(e);
            Ok(format!("particle emitter {name:?} added: object id {id}{}", like.as_ref().map(|l| format!(", as {l:?}")).unwrap_or_default()))
        }
        Op::SetRibbon { name, set: f } => {
            let materials = m.materials().len() as u32;
            if let Some(x) = f.material.filter(|x| *x >= materials) {
                return Err(format!("no material {x}: there are {materials}"));
            }
            if f.rows == Some(0) || f.columns == Some(0) {
                return Err("rows and columns: 1 at least".into());
            }
            let rs = items_mut!(m, Ribbons).ok_or("the model has no ribbon emitters")?;
            let r = rs.iter_mut().find(|r| r.node.name.text() == *name).ok_or(format!("no ribbon emitter named {name:?}"))?;
            let mut keyed = Vec::new();
            macro_rules! put {
                ($field:ident, $tag:expr) => {
                    if let Some(v) = f.$field {
                        r.$field = v;
                        let tag: &[u8; 4] = $tag;
                        if r.tracks.iter().any(|(t, _)| t == tag) {
                            keyed.push(stringify!($field));
                        }
                    }
                };
                ($field:ident) => {
                    if let Some(v) = f.$field {
                        r.$field = v;
                    }
                };
            }
            put!(height_above, b"KRHA");
            put!(height_below, b"KRHB");
            put!(alpha, b"KRAL");
            put!(color, b"KRCO");
            put!(texture_slot, b"KRTX");
            put!(life_span);
            put!(emission_rate);
            put!(rows);
            put!(columns);
            put!(gravity);
            if let Some(x) = f.material {
                r.material_id = x;
            }
            let said = if keyed.is_empty() { String::new() } else { format!(" (a track keys {}: its keys stand)", keyed.join(", ")) };
            Ok(format!("ribbon emitter {name:?} set{said}"))
        }
        Op::AddRibbon { name, parent, pivot, like } => {
            if name.is_empty() || name.len() >= 80 {
                return Err(format!("the name {name:?}: 1 to 79 bytes"));
            }
            let ids = node_ids(m);
            if ids.iter().any(|n| n.0 == *name) {
                return Err(format!("a node is named {name:?} already"));
            }
            let parent_id = match parent {
                Some(p) => ids.iter().find(|n| n.0 == *p).ok_or(format!("no node named {p:?} to be the parent"))?.1,
                None => u32::MAX,
            };
            let mut r = match like {
                Some(l) => m.ribbons().iter().find(|r| r.node.name.text() == *l).cloned().ok_or(format!("no ribbon emitter named {l:?}"))?,
                None => {
                    if m.materials().is_empty() {
                        return Err("the model has no materials: add one first (add_material)".into());
                    }
                    crate::Ribbon {
                        node: Node { name: Fixed::new("", 80), object_id: 0, parent_id: u32::MAX, flags: 0x4000, tracks: Vec::new() },
                        height_above: 20.0,
                        height_below: 20.0,
                        alpha: 1.0,
                        color: [1.0; 3],
                        life_span: 0.5,
                        texture_slot: 0,
                        emission_rate: 30,
                        rows: 1,
                        columns: 1,
                        material_id: 0,
                        gravity: 0.0,
                        tracks: Vec::new(),
                    }
                }
            };
            let pivots = m.pivots().len() as u32;
            let id = ids.iter().map(|n| n.1 + 1).max().unwrap_or(0).max(pivots);
            if !m.chunks.iter().any(|c| matches!(c, Chunk::Pivots(_))) {
                let at = place_of(m, b"PIVT");
                m.chunks.insert(at, Chunk::Pivots(Vec::new()));
            }
            let p = items_mut!(m, Pivots).expect("made");
            p.resize(id as usize, [0.0; 3]);
            p.push(*pivot);
            r.node.name = Fixed::new(name, 80);
            r.node.object_id = id;
            r.node.parent_id = parent_id;
            if !m.chunks.iter().any(|c| matches!(c, Chunk::Ribbons(_))) {
                let at = place_of(m, b"RIBB");
                m.chunks.insert(at, Chunk::Ribbons(Vec::new()));
            }
            items_mut!(m, Ribbons).expect("made").push(r);
            Ok(format!("ribbon emitter {name:?} added: object id {id}{}", like.as_ref().map(|l| format!(", as {l:?}")).unwrap_or_default()))
        }
        Op::AddTextureAnimation { like } => {
            let mut anims = m.texture_animations();
            let new = match like {
                Some(i) => anims.get(*i).cloned().ok_or(format!("no texture animation {i}: there are {}", anims.len()))?,
                None => crate::TextureAnimation::default(),
            };
            anims.push(new);
            m.set_texture_animations(&anims);
            Ok(format!("texture animation {} added{}", anims.len() - 1, like.map(|i| format!(", as {i}")).unwrap_or_default()))
        }
        Op::DeleteTextureAnimation { index } => {
            let mut anims = m.texture_animations();
            if *index >= anims.len() {
                return Err(format!("no texture animation {index}: there are {}", anims.len()));
            }
            anims.remove(*index);
            m.set_texture_animations(&anims);
            // The layers': its own none, those after one less.
            let i = *index as u32;
            let mut unset = 0;
            if let Some(mats) = items_mut!(m, Materials) {
                for l in mats.iter_mut().flat_map(|m| m.layers.iter_mut()) {
                    if l.texture_animation_id == i {
                        l.texture_animation_id = u32::MAX;
                        unset += 1;
                    } else if l.texture_animation_id != u32::MAX && l.texture_animation_id > i {
                        l.texture_animation_id -= 1;
                    }
                }
            }
            Ok(format!("texture animation {index} deleted{}", if unset > 0 { format!(" ({unset} layer(s) without one now)") } else { String::new() }))
        }
        Op::SetTextureAnimationKey { index, track, frame, value, in_tan, out_tan } => {
            let mut anims = m.texture_animations();
            let n = anims.len();
            let a = anims.get_mut(*index).ok_or(format!("no texture animation {index}: there are {n}"))?;
            let said = match track {
                TrackKind::Rotation => {
                    let q = |v: &[f32]| -> Result<[f32; 4], String> { <[f32; 4]>::try_from(v).map_err(|_| "rotation: a quaternion, 4 numbers".to_string()) };
                    let tan = match (in_tan, out_tan) {
                        (Some(i), Some(o)) => Some((q(i)?, q(o)?)),
                        _ => None,
                    };
                    set_key(a.rotation.get_or_insert_with(empty), *frame, q(value)?, tan)
                }
                _ => {
                    let v = |v: &[f32]| -> Result<[f32; 3], String> { <[f32; 3]>::try_from(v).map_err(|_| format!("{track:?}: 3 numbers")) };
                    let tan = match (in_tan, out_tan) {
                        (Some(i), Some(o)) => Some((v(i)?, v(o)?)),
                        _ => None,
                    };
                    let t = if *track == TrackKind::Translation { &mut a.translation } else { &mut a.scaling };
                    set_key(t.get_or_insert_with(empty), *frame, v(value)?, tan)
                }
            };
            m.set_texture_animations(&anims);
            Ok(format!("texture animation {index}: {track:?} key at {frame} {said}"))
        }
        Op::DeleteTextureAnimationKey { index, track, frame } => {
            let mut anims = m.texture_animations();
            let n = anims.len();
            let a = anims.get_mut(*index).ok_or(format!("no texture animation {index}: there are {n}"))?;
            fn drop_key<T>(t: &mut Option<crate::Track<T>>, frame: i32) -> bool {
                let Some(tr) = t else { return false };
                let Some(i) = tr.keys.iter().position(|k| k.frame == frame) else { return false };
                tr.keys.remove(i);
                if tr.keys.is_empty() {
                    *t = None;
                }
                true
            }
            let done = match track {
                TrackKind::Translation => drop_key(&mut a.translation, *frame),
                TrackKind::Rotation => drop_key(&mut a.rotation, *frame),
                TrackKind::Scaling => drop_key(&mut a.scaling, *frame),
            };
            if !done {
                return Err(format!("texture animation {index} has no {track:?} key at {frame}"));
            }
            m.set_texture_animations(&anims);
            Ok(format!("texture animation {index}: {track:?} key at {frame} deleted"))
        }
        Op::SetTextureAnimationTrack { index, track, interpolation, global_sequence } => {
            if let Some(g) = global_sequence.filter(|g| *g >= m.global_sequences().len() as i32) {
                return Err(format!("no global sequence {g}: there are {}", m.global_sequences().len()));
            }
            let mut anims = m.texture_animations();
            let n = anims.len();
            let a = anims.get_mut(*index).ok_or(format!("no texture animation {index}: there are {n}"))?;
            match track {
                TrackKind::Translation => interpolate(a.translation.get_or_insert_with(empty), *interpolation, *global_sequence),
                TrackKind::Rotation => interpolate(a.rotation.get_or_insert_with(empty), *interpolation, *global_sequence),
                TrackKind::Scaling => interpolate(a.scaling.get_or_insert_with(empty), *interpolation, *global_sequence),
            }
            m.set_texture_animations(&anims);
            Ok(format!("texture animation {index}: {track:?} track set"))
        }
        Op::SetLight { name, set: f } => {
            let version = m.version();
            if let Some(k) = f.kind.filter(|k| *k as usize >= LIGHT_KINDS.len()) {
                return Err(format!("light kind {k}: 0 to 2 ({})", LIGHT_KINDS.join(", ")));
            }
            let reforged: [(bool, u32, &str); 4] = [
                (f.shadows.is_some() || f.shadow_start.is_some() || f.shadow_end.is_some(), 1300, "shadows"),
                (f.shadow_intensity.is_some(), 1200, "shadow intensity"),
                (f.falloff.is_some(), 1600, "falloff"),
                (false, 0, ""),
            ];
            if let Some((_, v, what)) = reforged.iter().find(|(asked, v, _)| *asked && version < *v) {
                return Err(format!("a light's {what}: from version {v} (the model's {version})"));
            }
            let ls = items_mut!(m, Lights).ok_or("the model has no lights")?;
            let l = ls.iter_mut().find(|l| l.node.name.text() == *name).ok_or(format!("no light named {name:?}"))?;
            let mut keyed = Vec::new();
            let mut tag = |t: &[u8; 4], what: &'static str| {
                if l.tracks.iter().any(|(x, _)| x == t) {
                    keyed.push(what);
                }
            };
            let pairs: [(bool, &[u8; 4], &'static str); 9] = [
                (f.attenuation_start.is_some(), b"KLAS", "attenuation_start"),
                (f.attenuation_end.is_some(), b"KLAE", "attenuation_end"),
                (f.color.is_some(), b"KLAC", "color"),
                (f.intensity.is_some(), b"KLAI", "intensity"),
                (f.ambient_color.is_some(), b"KLBC", "ambient_color"),
                (f.ambient_intensity.is_some(), b"KLBI", "ambient_intensity"),
                (f.shadow_start.is_some(), b"KLSS", "shadow_start"),
                (f.shadow_end.is_some(), b"KLSE", "shadow_end"),
                (f.shadow_intensity.is_some(), b"KLSI", "shadow_intensity"),
            ];
            for (asked, t, what) in pairs {
                if asked {
                    tag(t, what);
                }
            }
            if let Some(v) = f.kind {
                l.kind = v;
            }
            if let Some(v) = f.attenuation_start {
                l.attenuation_start = v;
            }
            if let Some(v) = f.attenuation_end {
                l.attenuation_end = v;
            }
            if let Some(v) = f.color {
                l.color = v;
            }
            if let Some(v) = f.intensity {
                l.intensity = v;
            }
            if let Some(v) = f.ambient_color {
                l.ambient_color = v;
            }
            if let Some(v) = f.ambient_intensity {
                l.ambient_intensity = v;
            }
            if let Some(v) = f.shadows {
                l.shadows = v as u32;
            }
            if let Some(v) = f.shadow_intensity {
                l.shadow_intensity = v;
            }
            if let Some(v) = f.shadow_start {
                l.shadow_start = v;
            }
            if let Some(v) = f.shadow_end {
                l.shadow_end = v;
            }
            if let Some(v) = f.falloff {
                l.falloff = v;
            }
            let said = if keyed.is_empty() { String::new() } else { format!(" (a track keys {}: its keys stand)", keyed.join(", ")) };
            Ok(format!("light {name:?} set: {}{said}", LIGHT_KINDS[l.kind.min(2) as usize]))
        }
        Op::AddLight { name, parent, pivot, like } => {
            if name.is_empty() || name.len() >= 80 {
                return Err(format!("the name {name:?}: 1 to 79 bytes"));
            }
            let ids = node_ids(m);
            if ids.iter().any(|n| n.0 == *name) {
                return Err(format!("a node is named {name:?} already"));
            }
            let parent_id = match parent {
                Some(p) => ids.iter().find(|n| n.0 == *p).ok_or(format!("no node named {p:?} to be the parent"))?.1,
                None => u32::MAX,
            };
            let mut l = match like {
                Some(x) => m.lights().iter().find(|l| l.node.name.text() == *x).cloned().ok_or(format!("no light named {x:?}"))?,
                None => crate::Light {
                    node: Node { name: Fixed::new("", 80), object_id: 0, parent_id: u32::MAX, flags: 0x200, tracks: Vec::new() },
                    kind: 0,
                    attenuation_start: 80.0,
                    attenuation_end: 200.0,
                    color: [1.0; 3],
                    intensity: 1.0,
                    ambient_color: [1.0; 3],
                    ambient_intensity: 0.0,
                    shadows: 0,
                    shadow_intensity: 0.0,
                    shadow_start: 0.0,
                    shadow_end: 0.0,
                    falloff: [0.0; 3],
                    tracks: Vec::new(),
                },
            };
            let pivots = m.pivots().len() as u32;
            let id = ids.iter().map(|n| n.1 + 1).max().unwrap_or(0).max(pivots);
            if !m.chunks.iter().any(|c| matches!(c, Chunk::Pivots(_))) {
                let at = place_of(m, b"PIVT");
                m.chunks.insert(at, Chunk::Pivots(Vec::new()));
            }
            let p = items_mut!(m, Pivots).expect("made");
            p.resize(id as usize, [0.0; 3]);
            p.push(*pivot);
            l.node.name = Fixed::new(name, 80);
            l.node.object_id = id;
            l.node.parent_id = parent_id;
            if !m.chunks.iter().any(|c| matches!(c, Chunk::Lights(_))) {
                let at = place_of(m, b"LITE");
                m.chunks.insert(at, Chunk::Lights(Vec::new()));
            }
            items_mut!(m, Lights).expect("made").push(l);
            Ok(format!("light {name:?} added: object id {id}{}", like.as_ref().map(|l| format!(", as {l:?}")).unwrap_or_default()))
        }
        Op::SetAttachment { name, rename, path, parent, pivot } => {
            let mut list = m.attachments();
            let at = list.iter().position(|a| a.node.name.text() == *name).ok_or(format!("no attachment point named {name:?}"))?;
            let ids = node_ids(m);
            if let Some(r) = rename {
                if r.is_empty() || r.len() >= 80 {
                    return Err(format!("the name {r:?}: 1 to 79 bytes"));
                }
                if r != name && (ids.iter().any(|n| n.0 == *r) || list.iter().any(|a| a.node.name.text() == *r)) {
                    return Err(format!("a node is named {r:?} already"));
                }
            }
            if let Some(p) = path.as_ref().filter(|p| p.len() >= 256) {
                return Err(format!("the path {p:?}: under 256 bytes"));
            }
            let parent_id = match parent.as_deref() {
                None => None,
                Some("") => Some(u32::MAX),
                Some(p) => Some(ids.iter().find(|n| n.0 == p).ok_or(format!("no node named {p:?} to be the parent"))?.1),
            };
            let a = &mut list[at];
            let id = a.node.object_id as usize;
            if let Some(r) = rename {
                a.node.name = Fixed::new(r, 80);
            }
            if let Some(p) = path {
                a.path = p.clone();
            }
            if let Some(p) = parent_id {
                a.node.parent_id = p;
            }
            m.set_attachments(&list);
            if let Some(p) = pivot {
                let pv = items_mut!(m, Pivots).filter(|v| id < v.len()).ok_or(format!("{name:?} has no pivot (object id {id})"))?;
                pv[id] = *p;
            }
            Ok(format!("attachment point {:?} set", rename.as_ref().unwrap_or(name)))
        }
        Op::AddAttachment { name, parent, pivot, path } => {
            if name.is_empty() || name.len() >= 80 {
                return Err(format!("the name {name:?}: 1 to 79 bytes"));
            }
            if path.len() >= 256 {
                return Err(format!("the path {path:?}: under 256 bytes"));
            }
            let ids = node_ids(m);
            let mut list = m.attachments();
            if ids.iter().any(|n| n.0 == *name) || list.iter().any(|a| a.node.name.text() == *name) {
                return Err(format!("a node is named {name:?} already"));
            }
            let parent_id = match parent {
                Some(p) => ids.iter().find(|n| n.0 == *p).ok_or(format!("no node named {p:?} to be the parent"))?.1,
                None => u32::MAX,
            };
            let pivots = m.pivots().len() as u32;
            let object = ids.iter().map(|n| n.1 + 1).chain(list.iter().map(|a| a.node.object_id + 1)).max().unwrap_or(0).max(pivots);
            let id = list.iter().map(|a| a.id + 1).max().unwrap_or(0);
            list.push(crate::Attachment {
                node: Node { name: Fixed::new(name, 80), object_id: object, parent_id, flags: 0x800, tracks: Vec::new() },
                path: path.clone(),
                unknown: 0,
                id,
                rest: Vec::new(),
            });
            m.set_attachments(&list);
            if !m.chunks.iter().any(|c| matches!(c, Chunk::Pivots(_))) {
                let at = place_of(m, b"PIVT");
                m.chunks.insert(at, Chunk::Pivots(Vec::new()));
            }
            let p = items_mut!(m, Pivots).expect("made");
            p.resize(object as usize, [0.0; 3]);
            p.push(*pivot);
            Ok(format!("attachment point {name:?} added: object id {object}, attachment id {id}"))
        }
        Op::SetCamera { name, rename, position, target, field_of_view, near, far } => {
            let mut list = m.camera_bytes();
            let named = |b: &[u8]| Fixed(b[..80.min(b.len())].to_vec()).text();
            let at = list.iter().position(|(_, b)| b.len() >= 116 && named(b) == *name).ok_or(format!("no camera named {name:?}"))?;
            if let Some(r) = rename {
                if r.is_empty() || r.len() >= 80 {
                    return Err(format!("the name {r:?}: 1 to 79 bytes"));
                }
                if r != name && list.iter().any(|(_, b)| named(b) == *r) {
                    return Err(format!("a camera is named {r:?} already"));
                }
            }
            let (head, b) = &mut list[at];
            let put = |b: &mut Vec<u8>, at: usize, v: &[f32]| {
                for (i, x) in v.iter().enumerate() {
                    b[at + i * 4..at + i * 4 + 4].copy_from_slice(&x.to_le_bytes());
                }
            };
            if let Some(r) = rename {
                b[..80].copy_from_slice(&Fixed::new(r, 80).0);
            }
            if let Some(p) = position {
                put(b, 80, p);
            }
            if let Some(f) = field_of_view {
                put(b, 92, &[*f]);
            }
            if let Some(f) = far {
                put(b, 96, &[*f]);
            }
            if let Some(n) = near {
                put(b, 100, &[*n]);
            }
            if let Some(t) = target {
                let off = if matches!(*head >> 24, 1 | 2) { 116 } else { 104 };
                if b.len() < off + 12 {
                    return Err(format!("camera {name:?}: too short to have a target"));
                }
                put(b, off, t);
            }
            m.set_camera_bytes(&list);
            Ok(format!("camera {:?} set", rename.as_ref().unwrap_or(name)))
        }
        Op::AddCamera { name, like, position, target, field_of_view, near, far } => {
            if name.is_empty() || name.len() >= 80 {
                return Err(format!("the name {name:?}: 1 to 79 bytes"));
            }
            let mut list = m.camera_bytes();
            let named = |b: &[u8]| Fixed(b[..80.min(b.len())].to_vec()).text();
            if list.iter().any(|(_, b)| named(b) == *name) {
                return Err(format!("a camera is named {name:?} already"));
            }
            let (head, mut body) = match like {
                Some(l) => list.iter().find(|(_, b)| named(b) == *l).cloned().ok_or(format!("no camera named {l:?}"))?,
                None => {
                    let mut b = Fixed::new(name, 80).0;
                    position.iter().chain([field_of_view, far, near]).chain(target.iter()).for_each(|v| b.extend(v.to_le_bytes()));
                    (0, b)
                }
            };
            body[..80].copy_from_slice(&Fixed::new(name, 80).0);
            list.push((head, body));
            m.set_camera_bytes(&list);
            Ok(format!("camera {name:?} added{}", like.as_ref().map(|l| format!(", as {l:?}")).unwrap_or_default()))
        }
        Op::DeleteCamera { name } => {
            let mut list = m.camera_bytes();
            let named = |b: &[u8]| Fixed(b[..80.min(b.len())].to_vec()).text();
            let at = list.iter().position(|(_, b)| named(b) == *name).ok_or(format!("no camera named {name:?}"))?;
            list.remove(at);
            m.set_camera_bytes(&list);
            Ok(format!("camera {name:?} deleted"))
        }
        Op::RecalculateExtents => {
            let all = bounds(m.geosets().iter().flat_map(|g| g.vertices.iter().copied())).ok_or("the model has no vertices")?;
            for g in items_mut!(m, Geosets).into_iter().flatten() {
                if let Some(e) = bounds(g.vertices.iter().copied()) {
                    g.extent = e;
                    g.sequence_extents.iter_mut().for_each(|s| *s = e);
                }
            }
            for c in &mut m.chunks {
                match c {
                    Chunk::Info(i) => i.extent = all,
                    Chunk::Sequences(v) => v.iter_mut().for_each(|s| s.extent = all),
                    _ => {}
                }
            }
            Ok(format!("extents: {:?} to {:?}, radius {}", all.min, all.max, all.radius))
        }
    }
}

#[cfg(feature = "json")]
#[path = "edit.json.rs"]
pub mod json;

#[cfg(test)]
#[path = "edit.test.rs"]
mod tests;
