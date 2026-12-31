//! A model as the asset store knows it (website-rs README "Asset store"):
//! its parts, each hashed apart, so models alike are found by the parts
//! they share; the files it names (textures, a particle emitter's model)
//! and those names rewritten (to the store's `<hash>.ext`).
//!
//! A part's hash is of its MDX bytes, written alone (a geoset in a model
//! of nothing else ...): MDL is read into the same binary, so a model's
//! parts are the same whichever it came from. The parts are a set: their
//! order in the model means nothing. Beside the exact ones, coarse ones
//! (`*_shape`) that survive an edit: a geoset's vertex count and box, a
//! sequence's name and length. What a sequence shows is apart from what
//! it's called: `motion`, its bones' keys.

use crate::{Chunk, Fixed, Model, Node, Sequence, Track, Value, node_items};
use sha2::{Digest, Sha256};

/// A part: its kind (`geoset`, `material`, `texture`, `sequence`,
/// `skeleton`, a chunk kept as bytes by its tag ...), which (its index
/// in its chunk), its SHA-256.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub kind: String,
    pub index: usize,
    pub hash: [u8; 32],
}

impl Part {
    pub fn hex(&self) -> String {
        self.hash.iter().map(|b| format!("{b:02x}")).collect()
    }
}

fn sha(parts: &[&[u8]]) -> [u8; 32] {
    let mut h = Sha256::new();
    for p in parts {
        h.update((p.len() as u64).to_le_bytes());
        h.update(p);
    }
    h.finalize().into()
}

/// `chunk` written alone (a model of it only): its bytes.
fn alone(chunk: Chunk) -> Vec<u8> {
    Model { chunks: vec![chunk] }.to_bytes().unwrap_or_default()
}

/// A path as the game finds it: `\`, lowercase (Storm's names have no
/// case).
pub fn game_path(path: &str) -> String {
    path.replace('/', "\\").to_ascii_lowercase()
}

/// The keys `t` has in `s`, their frames from its start, as bytes; none
/// if nothing moves there (one key, or all the same) or it goes by a
/// global sequence.
fn keys_in<T: Value>(t: &Track<T>, s: &Sequence) -> Option<Vec<u8>> {
    if t.global_sequence >= 0 {
        return None;
    }
    let keys: Vec<_> = t.keys.iter().filter(|k| (i64::from(s.start)..=i64::from(s.end)).contains(&i64::from(k.frame))).collect();
    if keys.windows(2).all(|k| k[0].value == k[1].value) {
        return None;
    }
    let mut w = parser_rs::bin::Writer::new();
    w.u32(t.interpolation);
    for k in keys {
        w.u32((i64::from(k.frame) - i64::from(s.start)) as u32);
        k.value.write(&mut w);
        if let Some((a, b)) = &k.tangents {
            a.write(&mut w);
            b.write(&mut w);
        }
    }
    Some(w.into_bytes())
}

/// What `s` shows, whatever it's called and wherever it lies: its length
/// and the keys of every node moving in it, the nodes in no order (their
/// names and ids mean nothing here); none if none moves.
fn motion(nodes: &[&Node], s: &Sequence) -> Option<[u8; 32]> {
    let mut moving: Vec<[u8; 32]> = nodes
        .iter()
        .filter_map(|n| {
            let tracks: Vec<Vec<u8>> = [
                n.translation().and_then(|t| keys_in(t, s)),
                n.rotation().and_then(|t| keys_in(t, s)),
                n.scaling().and_then(|t| keys_in(t, s)),
            ]
            .map(Option::unwrap_or_default)
            .into();
            tracks.iter().any(|t| !t.is_empty()).then(|| sha(&tracks.iter().map(Vec::as_slice).collect::<Vec<_>>()))
        })
        .collect();
    if moving.is_empty() {
        return None;
    }
    moving.sort_unstable();
    let length = s.end.wrapping_sub(s.start).to_le_bytes();
    Some(sha(&std::iter::once(&length[..]).chain(moving.iter().map(|h| &h[..])).collect::<Vec<_>>()))
}

/// Every part of `m`, its exact and its coarse hashes.
pub fn parts(m: &Model) -> Vec<Part> {
    let mut out = Vec::new();
    let mut push = |kind: &str, index: usize, hash: [u8; 32]| out.push(Part { kind: kind.into(), index, hash });
    let mut skeleton: Vec<Chunk> = Vec::new();
    let nodes: Vec<&Node> = m
        .chunks
        .iter()
        .flat_map(|c| match c {
            Chunk::Bones(v) => v.iter().map(|b| &b.node).collect(),
            Chunk::Helpers(v) => v.iter().collect::<Vec<_>>(),
            _ => Vec::new(),
        })
        .collect();
    for c in &m.chunks {
        match c {
            Chunk::Version(_) | Chunk::Info(_) => {}
            Chunk::Sequences(v) => {
                for (i, s) in v.iter().enumerate() {
                    push("sequence", i, sha(&[&alone(Chunk::Sequences(vec![s.clone()]))]));
                    let name = s.name.text().to_ascii_lowercase();
                    let length = s.end.wrapping_sub(s.start);
                    push("sequence_shape", i, sha(&[name.as_bytes(), &length.to_le_bytes()]));
                    if let Some(hash) = motion(&nodes, s) {
                        push("motion", i, hash);
                    }
                }
            }
            Chunk::GlobalSequences(v) => push("global_sequences", 0, sha(&[&alone(Chunk::GlobalSequences(v.clone()))])),
            Chunk::Materials(v) => v.iter().enumerate().for_each(|(i, x)| push("material", i, sha(&[&alone(Chunk::Materials(vec![x.clone()]))]))),
            Chunk::Textures(v) => {
                for (i, t) in v.iter().enumerate() {
                    let path = game_path(&t.path.text());
                    // A place with no file said (`undress`): no likeness.
                    if path.is_empty() && t.replaceable_id == 0 {
                        continue;
                    }
                    push("texture", i, sha(&[&t.replaceable_id.to_le_bytes(), &t.flags.to_le_bytes(), path.as_bytes()]));
                }
            }
            Chunk::Geosets(v) => {
                for (i, g) in v.iter().enumerate() {
                    push("geoset", i, sha(&[&alone(Chunk::Geosets(vec![g.clone()]))]));
                    // Its vertex count and its box to a unit.
                    let (mut lo, mut hi) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
                    for p in &g.vertices {
                        for k in 0..3 {
                            lo[k] = lo[k].min(p[k]);
                            hi[k] = hi[k].max(p[k]);
                        }
                    }
                    let mut shape = (g.vertices.len() as u32).to_le_bytes().to_vec();
                    if !g.vertices.is_empty() {
                        for v in lo.iter().chain(&hi) {
                            shape.extend((v.round() as i32).to_le_bytes());
                        }
                    }
                    push("geoset_shape", i, sha(&[&shape]));
                }
            }
            Chunk::GeosetAnimations(v) => v.iter().enumerate().for_each(|(i, x)| push("geoset_animation", i, sha(&[&alone(Chunk::GeosetAnimations(vec![x.clone()]))]))),
            Chunk::Emitters2(v) => v.iter().enumerate().for_each(|(i, x)| push("emitter2", i, sha(&[&alone(Chunk::Emitters2(vec![x.clone()]))]))),
            Chunk::Lights(v) => v.iter().enumerate().for_each(|(i, x)| push("light", i, sha(&[&alone(Chunk::Lights(vec![x.clone()]))]))),
            Chunk::Ribbons(v) => v.iter().enumerate().for_each(|(i, x)| push("ribbon", i, sha(&[&alone(Chunk::Ribbons(vec![x.clone()]))]))),
            // The bones, helpers and pivots: one tree.
            Chunk::Bones(_) | Chunk::Helpers(_) | Chunk::Pivots(_) => skeleton.push(c.clone()),
            Chunk::Other { tag, data } => {
                let kind = String::from_utf8_lossy(tag).to_ascii_lowercase();
                match node_items(tag, data) {
                    Some(items) => items.iter().enumerate().for_each(|(i, (a, b, _))| push(&kind, i, sha(&[tag, &data[*a..*b]]))),
                    None => push(&kind, 0, sha(&[tag, data])),
                }
            }
        }
    }
    if !skeleton.is_empty() {
        push("skeleton", 0, sha(&[&Model { chunks: skeleton }.to_bytes().unwrap_or_default()]));
    }
    out
}

/// A file a model names: a texture (by its index in `TEXS`) or a particle
/// emitter's model (`PREM`, by its index).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Named {
    Texture(usize),
    EmitterModel(usize),
}

/// Where a `PREM` item's path is: its node, then 16 bytes, then 260.
fn prem_paths(data: &[u8]) -> Vec<usize> {
    let Some(items) = node_items(b"PREM", data) else { return Vec::new() };
    items
        .iter()
        .filter_map(|&(_, end, node)| {
            let size = u32::from_le_bytes(data.get(node..node + 4)?.try_into().ok()?) as usize;
            let at = node + size + 16;
            (at + 260 <= end).then_some(at)
        })
        .collect()
}

/// Every file `m` names (none for a replaceable texture or an empty
/// path), as written.
pub fn files(m: &Model) -> Vec<(Named, String)> {
    let mut out: Vec<(Named, String)> = m.textures().iter().enumerate().map(|(i, t)| (Named::Texture(i), t.path.text())).filter(|(_, p)| !p.is_empty()).collect();
    for c in &m.chunks {
        if let Chunk::Other { tag, data } = c
            && tag == b"PREM"
        {
            for (i, at) in prem_paths(data).into_iter().enumerate() {
                let p = Fixed(data[at..at + 260].to_vec()).text();
                if !p.is_empty() {
                    out.push((Named::EmitterModel(i), p));
                }
            }
        }
    }
    out
}

/// Each file `m` names that `to` gives a new name for renamed (a texture,
/// an emitter's model): how many.
pub fn rewrite(m: &mut Model, mut to: impl FnMut(Named, &str) -> Option<String>) -> usize {
    let mut n = 0;
    for c in &mut m.chunks {
        match c {
            Chunk::Textures(v) => {
                for (i, t) in v.iter_mut().enumerate() {
                    let p = t.path.text();
                    if p.is_empty() {
                        continue;
                    }
                    if let Some(new) = to(Named::Texture(i), &p) {
                        t.path = Fixed::new(&new, t.path.0.len());
                        n += 1;
                    }
                }
            }
            Chunk::Other { tag, data } if tag == b"PREM" => {
                for (i, at) in prem_paths(data).into_iter().enumerate() {
                    let p = Fixed(data[at..at + 260].to_vec()).text();
                    if p.is_empty() {
                        continue;
                    }
                    if let Some(new) = to(Named::EmitterModel(i), &p) {
                        data[at..at + 260].copy_from_slice(&Fixed::new(&new, 260).0);
                        n += 1;
                    }
                }
            }
            _ => {}
        }
    }
    n
}

/// The paths `m` names taken out of it (each place a file goes left
/// empty): each place and what was there, as [`files`] gives them. What's
/// left is the model whatever it's dressed in: the same bytes with any
/// textures.
pub fn undress(m: &mut Model) -> Vec<(Named, String)> {
    let mut out = Vec::new();
    rewrite(m, |at, p| {
        out.push((at, p.to_string()));
        Some(String::new())
    });
    out
}

/// `m`'s places given the paths `to` says (none: as it is), empty ones
/// too (`undress`): how many.
pub fn dress(m: &mut Model, mut to: impl FnMut(Named) -> Option<String>) -> usize {
    let mut n = 0;
    for c in &mut m.chunks {
        match c {
            Chunk::Textures(v) => {
                for (i, t) in v.iter_mut().enumerate() {
                    if let Some(new) = to(Named::Texture(i)) {
                        t.path = Fixed::new(&new, t.path.0.len());
                        n += 1;
                    }
                }
            }
            Chunk::Other { tag, data } if tag == b"PREM" => {
                for (i, at) in prem_paths(data).into_iter().enumerate() {
                    if let Some(new) = to(Named::EmitterModel(i)) {
                        data[at..at + 260].copy_from_slice(&Fixed::new(&new, 260).0);
                        n += 1;
                    }
                }
            }
            _ => {}
        }
    }
    n
}

/// How alike two models are: the parts they share of the parts either
/// has (0 to 1, each part counted once by its hash).
pub fn alike(a: &[Part], b: &[Part]) -> f64 {
    use std::collections::HashSet;
    let (x, y): (HashSet<_>, HashSet<_>) = (a.iter().map(|p| p.hash).collect(), b.iter().map(|p| p.hash).collect());
    let all = x.union(&y).count();
    if all == 0 { 1.0 } else { x.intersection(&y).count() as f64 / all as f64 }
}

#[cfg(test)]
#[path = "parts.test.rs"]
mod tests;
