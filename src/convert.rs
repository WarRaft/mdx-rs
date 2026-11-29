//! A model saved for another version of the game (WhiteoutFlakes' and
//! Retera's Model Studio's "Save As"): [`to_classic`], a Reforged model
//! (900 on) as the classic game reads it (800); [`to_reforged`], a classic
//! one as Reforged's format has it (1100).

use crate::edit::{Op, apply};
use crate::{Chunk, Model};

/// A layer's track's value size, by its tag; `None` for a tag a layer
/// hasn't.
fn value_size(tag: &[u8]) -> Option<usize> {
    match tag {
        b"KMTF" | b"KMTA" | b"KMTE" | b"KFCA" | b"KFTC" => Some(4),
        b"KFC3" => Some(12),
        _ => None,
    }
}

/// The track at `at` of `rest` (its tag first): its bytes' end.
fn track_end(rest: &[u8], at: usize) -> Option<usize> {
    let size = value_size(rest.get(at..at + 4)?)?;
    let u = |i: usize| rest.get(i..i + 4).map(|b| u32::from_le_bytes(b.try_into().expect("4")));
    let (count, interpolation) = (u(at + 4)? as usize, u(at + 8)?);
    let key = 4 + size * if interpolation > 1 { 3 } else { 1 };
    let end = at + 16 + count.checked_mul(key)?;
    (end <= rest.len()).then_some(end)
}

/// A layer of `version` as an 800 one: its texture the diffuse one
/// (from 1100 on, its first slot's), its later fields left out, of its
/// tracks only the texture's (`KMTF`) and the alpha's (`KMTA`) kept.
fn classic_layer(l: &crate::Layer, version: u32) -> Result<crate::Layer, String> {
    let rest = &l.rest;
    let mut at = 0;
    if version > 800 {
        at += 4;
    }
    if version > 900 {
        at += 20;
    }
    let mut kept: Vec<u8> = Vec::new();
    let mut texture = l.texture_id;
    if version >= 1100 {
        let u = |i: usize| rest.get(i..i + 4).map(|b| u32::from_le_bytes(b.try_into().expect("4"))).ok_or("a layer's textures don't read");
        let n = u(at + 4)? as usize;
        at += 8;
        let mut first = true;
        for _ in 0..n {
            let (id, slot) = (u(at)?, u(at + 4)?);
            at += 8;
            let track = if rest.get(at..at + 4) == Some(b"KMTF") {
                let end = track_end(rest, at).ok_or("a layer's texture track doesn't read")?;
                let t = rest[at..end].to_vec();
                at = end;
                Some(t)
            } else {
                None
            };
            // The diffuse (slot 0), else the first.
            if slot == 0 || first {
                texture = id;
                if let Some(t) = track.filter(|_| slot == 0) {
                    kept.extend(t);
                }
            }
            first = false;
        }
    }
    while at < rest.len() {
        let end = track_end(rest, at).ok_or(format!("a layer's track at {at} doesn't read"))?;
        let tag = &rest[at..at + 4];
        if (tag == b"KMTA" || tag == b"KMTF") && !kept.windows(4).any(|w| w == tag) {
            kept.extend(&rest[at..end]);
        }
        at = end;
    }
    // Only the shading words classic has (up to NoDepthSet).
    Ok(crate::Layer { texture_id: texture, shading: l.shading & 0xFF, rest: kept, ..l.clone() })
}

/// A camera's entries (`CAMS`) without Reforged's variant (its size's top
/// byte) and what it adds.
fn classic_cameras(data: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < data.len() {
        let head = u32::from_le_bytes(data.get(at..at + 4).ok_or("a camera's size")?.try_into().expect("4"));
        let (size, variant) = ((head & 0xFF_FFFF) as usize, head >> 24);
        let body = data.get(at + 4..at + size).ok_or("a camera's bytes")?;
        let body: Vec<u8> = if matches!(variant, 1 | 2) {
            // Name 80, position 12, fov far near 12, then 12 reserved.
            [&body[..104], &body[116..]].concat()
        } else {
            body.to_vec()
        };
        out.extend(((body.len() + 4) as u32).to_le_bytes());
        out.extend(body);
        at += size;
    }
    Ok(out)
}

/// `m` as the classic game reads it (version 800), and what was left
/// out. A classic model as it is.
///
/// - Materials: no shader; each layer its diffuse texture (an HD layer's
///   normal, ORM, emissive and reflections slots dropped), its emissive
///   gain and fresnel dropped, the texture's and alpha's tracks kept.
/// - Geosets: those of the further levels of detail (LOD above 0)
///   deleted (with what refers to them); the tangents dropped; Reforged's
///   skin made matrix groups again (each vertex's bones of a weight
///   above 0, the same weight each: classic has none).
/// - Cameras without Reforged's variant; the chunks classic hasn't (`CORN`
///   popcorn effects, `FAFX` face animation, `BPOS` bind poses) and a
///   later version's lights (kept as bytes) left out.
pub fn to_classic(m: &Model) -> Result<(Model, Vec<String>), String> {
    let version = m.version();
    if version <= 800 {
        return Ok((m.clone(), vec!["already classic (800)".into()]));
    }
    let mut out = m.clone();
    let mut notes = Vec::new();
    // The further levels of detail, from the last.
    let far: Vec<usize> = m.geosets().iter().enumerate().filter(|(_, g)| g.lod.as_ref().is_some_and(|(l, _)| *l != 0)).map(|(i, _)| i).collect();
    for i in far.iter().rev() {
        apply(&mut out, &Op::DeleteGeoset { index: *i })?;
    }
    if !far.is_empty() {
        notes.push(format!("{} geoset(s) of further levels of detail deleted", far.len()));
    }
    let mut hd = 0;
    let mut rigged = 0;
    for c in &mut out.chunks {
        match c {
            Chunk::Version(v) => *v = 800,
            Chunk::Materials(mats) => {
                for mat in mats {
                    mat.shader = None;
                    for l in &mut mat.layers {
                        if l.textures(version).is_some_and(|t| t.len() > 1) {
                            hd += 1;
                        }
                        *l = classic_layer(l, version)?;
                    }
                }
            }
            Chunk::Geosets(gs) => {
                for g in gs {
                    g.lod = None;
                    g.tangents = None;
                    if let Some(skin) = g.skin_of(version) {
                        // Each vertex's bones, a matrix group of them: all
                        // of a weight, else (more than 256 sets) its two
                        // heaviest, else its heaviest.
                        let sets = |most: usize| -> (Vec<Vec<u32>>, Vec<usize>) {
                            let mut groups: Vec<Vec<u32>> = Vec::new();
                            let mut of = Vec::with_capacity(skin.len());
                            for e in &skin {
                                let mut by: Vec<usize> = (0..4).filter(|k| e[4 + k] > 0).collect();
                                by.sort_by_key(|k| std::cmp::Reverse(e[4 + k]));
                                by.truncate(most);
                                by.sort_unstable();
                                let mut ids: Vec<u32> = by.iter().map(|k| e[*k] as u32).collect();
                                ids.dedup();
                                if ids.is_empty() {
                                    ids.push(e[0] as u32);
                                }
                                let i = groups.iter().position(|x| *x == ids).unwrap_or_else(|| {
                                    groups.push(ids);
                                    groups.len() - 1
                                });
                                of.push(i);
                            }
                            (groups, of)
                        };
                        let (mut groups, mut of) = sets(4);
                        for most in [2, 1] {
                            if groups.len() <= 256 {
                                break;
                            }
                            (groups, of) = sets(most);
                            notes.push(format!("a geoset's vertices given their {most} heaviest bone(s): all of them made more than 256 sets"));
                        }
                        if groups.len() > 256 {
                            return Err(format!("a geoset's vertices have {} bones apart: classic has 256 matrix groups at most", groups.len()));
                        }
                        g.vertex_groups = of.into_iter().map(|i| i as u8).collect();
                        g.matrix_groups = groups.iter().map(|x| x.len() as u32).collect();
                        g.matrix_indices = groups.into_iter().flatten().collect();
                        rigged += 1;
                    }
                    g.skin = None;
                }
            }
            _ => {}
        }
    }
    if hd > 0 {
        notes.push(format!("{hd} HD layer(s): their diffuse texture kept, the normal, ORM, emissive and reflections ones dropped"));
    }
    if rigged > 0 {
        notes.push(format!("{rigged} geoset(s)' skin made matrix groups: the bones' weights are the same each in classic"));
    }
    let mut dropped = Vec::new();
    let mut kept = Vec::new();
    for c in std::mem::take(&mut out.chunks) {
        match c {
            Chunk::Other { tag, data } if &tag == b"CAMS" => kept.push(Chunk::Other { tag, data: classic_cameras(&data)? }),
            Chunk::Other { tag, .. } if matches!(&tag, b"CORN" | b"FAFX" | b"BPOS" | b"LITE") => dropped.push(String::from_utf8_lossy(&tag).into_owned()),
            other => kept.push(other),
        }
    }
    out.chunks = kept;
    if !dropped.is_empty() {
        notes.push(format!("left out (classic hasn't them): {}", dropped.join(", ")));
    }
    // It must write and read back as classic.
    let bytes = out.to_bytes().map_err(|e| format!("as classic: {e}"))?;
    let back = crate::parse(&bytes).map_err(|e| format!("as classic, read back: {e}"))?;
    Ok((back, notes))
}

/// The version [`to_reforged`] writes.
pub const REFORGED: u32 = 1100;

/// `m` (classic, 800) in Reforged's format (version [`REFORGED`]), as
/// Blizzard keeps the classic models in Reforged's storage (their SD
/// ones): each layer its texture in slot 0 with the legacy shader
/// (`Shader_SD_Legacy`: drawn as in classic), its emissive gain 1, no
/// fresnel, its texture's and alpha's tracks kept; each geoset of level
/// of detail 0; no tangents, no skin (its matrix groups as they are). A
/// Reforged model as it is.
pub fn to_reforged(m: &Model) -> Result<(Model, Vec<String>), String> {
    let version = m.version();
    if version > 800 {
        return Ok((m.clone(), vec![format!("already Reforged's ({version})")]));
    }
    let mut out = m.clone();
    let mut layers = 0;
    for c in &mut out.chunks {
        match c {
            Chunk::Version(v) => *v = REFORGED,
            Chunk::Materials(mats) => {
                for mat in mats {
                    mat.shader = None;
                    for l in &mut mat.layers {
                        // Its tracks: the texture's after its slot, the rest after.
                        let (mut texture_track, mut others): (Vec<u8>, Vec<u8>) = (Vec::new(), Vec::new());
                        let mut at = 0;
                        while at < l.rest.len() {
                            let end = track_end(&l.rest, at).ok_or(format!("a layer's track at {at} doesn't read"))?;
                            if &l.rest[at..at + 4] == b"KMTF" { texture_track.extend(&l.rest[at..end]) } else { others.extend(&l.rest[at..end]) }
                            at = end;
                        }
                        let mut rest = Vec::new();
                        for f in [1.0f32, 1.0, 1.0, 1.0, 0.0, 0.0] {
                            rest.extend(f.to_le_bytes());
                        }
                        rest.extend(0u32.to_le_bytes()); // Shader_SD_Legacy
                        rest.extend(1u32.to_le_bytes());
                        rest.extend(l.texture_id.to_le_bytes());
                        rest.extend(0u32.to_le_bytes()); // slot 0, diffuse
                        rest.extend(texture_track);
                        rest.extend(others);
                        l.rest = rest;
                        l.texture_id = 0;
                        layers += 1;
                    }
                }
            }
            Chunk::Geosets(gs) => {
                for g in gs {
                    g.lod = Some((0, crate::Fixed::new("", 80)));
                    g.tangents = None;
                    g.skin = None;
                }
            }
            _ => {}
        }
    }
    let notes = vec![format!("{layers} layer(s) with the legacy shader (drawn as in classic), as Blizzard's SD models in Reforged")];
    let bytes = out.to_bytes().map_err(|e| format!("as Reforged's: {e}"))?;
    let back = crate::parse(&bytes).map_err(|e| format!("as Reforged's, read back: {e}"))?;
    Ok((back, notes))
}

#[cfg(test)]
#[path = "convert.test.rs"]
mod tests;
