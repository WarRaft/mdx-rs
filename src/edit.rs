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
//! - `RecalculateExtents`: each geoset's extent its vertices' box, the
//!   model's and its animations' the box of them all
//!   (`RecalculateExtentsAction`).

use crate::{Chunk, Extent, Fixed, Model, Node, NodeTrack};

/// A layer's filter modes, by name (MDL's words) and number.
pub const FILTER_MODES: [&str; 7] = ["None", "Transparent", "Blend", "Additive", "AddAlpha", "Modulate", "Modulate2x"];

/// One edit.
#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    SetModel { name: Option<String>, blend_time: Option<u32> },
    SetTexture { index: usize, path: Option<String>, replaceable_id: Option<u32>, wrap_width: Option<bool>, wrap_height: Option<bool> },
    SetMaterial { index: usize, priority_plane: Option<i32> },
    SetLayer { material: usize, layer: usize, filter_mode: Option<u32>, texture: Option<u32>, alpha: Option<f32>, unshaded: Option<bool>, two_sided: Option<bool> },
    SetSequence { index: usize, name: Option<String>, start: Option<u32>, end: Option<u32>, move_speed: Option<f32>, rarity: Option<f32>, looping: Option<bool> },
    DeleteSequence { index: usize },
    RenameNode { name: String, to: String },
    DeleteGeoset { index: usize },
    Scale { factor: f32 },
    Translate { by: [f32; 3] },
    RecalculateExtents,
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

/// The chunk `variant`'s items, mutable; `None` when the model hasn't it.
macro_rules! items_mut {
    ($model:expr, $variant:ident) => {
        $model.chunks.iter_mut().find_map(|c| if let Chunk::$variant(v) = c { Some(v) } else { None })
    };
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
        Op::SetMaterial { index, priority_plane } => {
            let materials = items_mut!(m, Materials).ok_or("the model has no materials")?;
            let n = materials.len();
            let mat = materials.get_mut(*index).ok_or(format!("no material {index}: there are {n}"))?;
            if let Some(p) = priority_plane {
                mat.priority_plane = *p;
            }
            Ok(format!("material {index}: priority plane {}", mat.priority_plane))
        }
        Op::SetLayer { material, layer, filter_mode, texture, alpha, unshaded, two_sided } => {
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
            Ok(format!("material {material} layer {layer}: {}, texture {}, alpha {}, shading {}", FILTER_MODES.get(l.filter_mode as usize).unwrap_or(&"?"), l.texture_id, l.alpha, l.shading))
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

#[cfg(test)]
#[path = "edit.test.rs"]
mod tests;
