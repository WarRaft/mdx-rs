//! Warcraft III models, `.mdx`: a binary file of chunks, each a four-letter
//! tag and a size. See the README for the format.
//!
//! [`parse`] reads every chunk in its order: the ones this crate knows
//! into their fields ([`Chunk`]), every other one as its bytes, so
//! [`Model::to_bytes`] writes the file back as it was, and a change to a
//! field writes just that.

use parser_rs::bin::{BinError, BinResult, Reader, Writer};

pub mod convert;
pub mod edit;
pub mod mdl;
pub mod parts;
pub mod view;

/// The versions known: 800 (Reign of Chaos, The Frozen Throne), 900 and
/// 1000 (Reforged's first: a material's shader name, a layer's emissive
/// gain, then fresnel), 1100 and later (Reforged: a layer's textures by
/// slot, a geoset's tangents and skin).
pub const MAGIC: [u8; 4] = *b"MDLX";

/// A string of a fixed length, as the file has it: its bytes, zeros after
/// the text (and whatever the tool that wrote it left after them).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fixed(pub Vec<u8>);

/// A byte of what a fixed field holds after its name's end, as a
/// character of a name's text (Supplementary Private Use Area-A: never
/// in a real name), for [`Fixed::new`] to write as that byte.
pub fn tail_char(b: u8) -> char {
    char::from_u32(TAIL + b as u32).expect("a private use character")
}
const TAIL: u32 = 0xF0000;

impl Fixed {
    /// `text` in `len` bytes, zeros after; cut if longer. Its
    /// [`tail_char`]s written as their bytes.
    pub fn new(text: &str, len: usize) -> Fixed {
        let mut bytes = Vec::with_capacity(len);
        for c in text.chars() {
            match c as u32 {
                v if (TAIL..TAIL + 256).contains(&v) => bytes.push((v - TAIL) as u8),
                _ => bytes.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes()),
            }
        }
        bytes.resize(len, 0);
        Fixed(bytes)
    }

    /// The text: up to the first zero, invalid UTF-8 replaced.
    pub fn text(&self) -> String {
        let end = self.0.iter().position(|&b| b == 0).unwrap_or(self.0.len());
        String::from_utf8_lossy(&self.0[..end]).into_owned()
    }
}

/// A bounding sphere's radius and a box.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Extent {
    pub radius: f32,
    pub min: [f32; 3],
    pub max: [f32; 3],
}

/// `MODL`: the model's name, its animation file, extent, blend time.
#[derive(Debug, Clone, PartialEq)]
pub struct Info {
    pub name: Fixed,
    pub animation_file: Fixed,
    pub extent: Extent,
    pub blend_time: u32,
}

/// `SEQS`: an animation, its frames `start..end`.
#[derive(Debug, Clone, PartialEq)]
pub struct Sequence {
    pub name: Fixed,
    pub start: u32,
    pub end: u32,
    pub move_speed: f32,
    /// 1: doesn't loop.
    pub flags: u32,
    pub rarity: f32,
    pub sync_point: u32,
    pub extent: Extent,
}

/// `TEXS`: a texture: a file, or (with an empty path) a replaceable one,
/// the game's by its id (1 team colour, 2 team glow, 11 cliff, 31-37
/// trees ...).
#[derive(Debug, Clone, PartialEq)]
pub struct Texture {
    pub replaceable_id: u32,
    pub path: Fixed,
    /// 1 wrap width, 2 wrap height.
    pub flags: u32,
}

/// A material's layer: its fields every version has, then the rest as
/// it is (later versions' fields, its tracks).
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    /// 0 none, 1 transparent, 2 blend, 3 additive, 4 add alpha, 5
    /// modulate, 6 modulate 2x.
    pub filter_mode: u32,
    /// 1 unshaded, 2 sphere environment map, 16 two-sided, 32 unfogged,
    /// 64 no depth test, 128 no depth set.
    pub shading: u32,
    /// The texture (an index into `TEXS`); from 1100 on, the first of the
    /// layer's textures says it as well.
    pub texture_id: u32,
    pub texture_animation_id: u32,
    pub coord_id: u32,
    pub alpha: f32,
    pub rest: Vec<u8>,
}

/// `MTLS`: a material, its layers drawn in order.
#[derive(Debug, Clone, PartialEq)]
pub struct Material {
    pub priority_plane: i32,
    pub flags: u32,
    /// 900 and 1000: the shader's name (80 bytes).
    pub shader: Option<Fixed>,
    pub layers: Vec<Layer>,
}

/// `GEOS`: a mesh.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Geoset {
    pub vertices: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    /// The kinds of the face groups (4: triangles).
    pub face_types: Vec<u32>,
    /// Each face group's index count.
    pub face_groups: Vec<u32>,
    /// Triangles: three vertex indices each.
    pub faces: Vec<u16>,
    /// Each vertex's matrix group.
    pub vertex_groups: Vec<u8>,
    /// Each matrix group's size, then the bones of them all.
    pub matrix_groups: Vec<u32>,
    pub matrix_indices: Vec<u32>,
    pub material_id: u32,
    pub selection_group: u32,
    /// 4: unselectable.
    pub selection_flags: u32,
    /// After 800: its level of detail and its name (80 bytes).
    pub lod: Option<(u32, Fixed)>,
    pub extent: Extent,
    pub sequence_extents: Vec<Extent>,
    /// `TANG`, from 1100.
    pub tangents: Option<Vec<[f32; 4]>>,
    /// `SKIN`, from 1100: each vertex's bones and weights, 8 entries a
    /// vertex (four bones, four weights): a byte each up to 1300, two
    /// bytes (`u16`) each from 1400. Kept as the file's bytes.
    pub skin: Option<Vec<u8>>,
    /// `UVAS`: the texture coordinate sets, each a pair per vertex.
    pub uv_sets: Vec<Vec<[f32; 2]>>,
}

/// `GEOA`: a geoset's colour and visibility, static or by its tracks
/// (`KGAO` alpha, `KGAC` colour), kept as their bytes.
#[derive(Debug, Clone, PartialEq)]
pub struct GeosetAnimation {
    pub alpha: f32,
    /// 1: drop shadow, 2: the colour applies.
    pub flags: u32,
    /// Red, green, blue (a static colour's order; the keys' blue first).
    pub color: [f32; 3],
    pub geoset_id: u32,
    pub tracks: Vec<u8>,
}

/// A track's key: its frame, value and tangents (with Hermite or Bezier
/// interpolation).
#[derive(Debug, Clone, PartialEq)]
pub struct Key<T> {
    pub frame: i32,
    pub value: T,
    pub tangents: Option<(T, T)>,
}

/// An animated value (`KGAO` ...).
#[derive(Debug, Clone, PartialEq)]
pub struct Track<T> {
    /// 0 none, 1 linear, 2 Hermite, 3 Bezier.
    pub interpolation: u32,
    /// A global sequence's index, or -1.
    pub global_sequence: i32,
    pub keys: Vec<Key<T>>,
}

/// A layer's texture from 1100 on: its slot (0 diffuse, 1 normal, 2
/// ORM, 3 emissive, 4 team colour, 5 reflections) and its `TEXS` index
/// (when `KMTF` animates it, the track's first key's).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotTexture {
    pub slot: u32,
    pub texture_id: u32,
}

impl Layer {
    /// From 1100 on: after alpha, emissive gain, fresnel colour, opacity
    /// and team colour (six `f32`), the shader (`u32`), then the textures,
    /// each its `TEXS` index, slot and maybe a `KMTF` track; `None`
    /// before 1100 or when the rest doesn't read so.
    pub fn textures(&self, version: u32) -> Option<Vec<SlotTexture>> {
        if version < 1100 {
            return None;
        }
        let mut r = Reader::new(&self.rest);
        r.bytes(24).ok()?;
        let _shader = r.u32().ok()?;
        let n = r.u32().ok()? as usize;
        let mut out = Vec::with_capacity(n.min(16));
        for _ in 0..n {
            let mut texture_id = r.u32().ok()?;
            let slot = r.u32().ok()?;
            // A `KMTF` track after it, looked at without reading on.
            let at = self.rest.len() - r.remaining();
            if self.rest[at..].starts_with(b"KMTF") {
                r.bytes(4).ok()?;
                let track = Track::<u32>::read(&mut r).ok()?;
                if let Some(k) = track.keys.first() {
                    texture_id = k.value;
                }
            }
            out.push(SlotTexture { slot, texture_id });
        }
        Some(out)
    }

    /// Its alpha's track (`KMTA`), when it has one that reads.
    pub fn alpha_track(&self, version: u32) -> Option<Track<f32>> {
        let mut r = Reader::new(&self.rest);
        // Emissive gain (900); fresnel colour, opacity, team colour (1000).
        r.bytes(match version {
            0..900 => 0,
            900..1000 => 4,
            _ => 24,
        })
        .ok()?;
        if version >= 1100 {
            r.u32().ok()?;
            for _ in 0..r.u32().ok()? {
                r.bytes(8).ok()?;
                if self.rest[self.rest.len() - r.remaining()..].starts_with(b"KMTF") {
                    r.bytes(4).ok()?;
                    Track::<u32>::read(&mut r).ok()?;
                }
            }
        }
        loop {
            match &r.array::<4>().ok()? {
                b"KMTA" => return Track::read(&mut r).ok(),
                b"KMTF" => drop(Track::<u32>::read(&mut r).ok()?),
                b"KMTE" | b"KFCA" | b"KFTC" => drop(Track::<f32>::read(&mut r).ok()?),
                b"KFC3" => drop(Track::<[f32; 3]>::read(&mut r).ok()?),
                _ => return None,
            }
        }
    }

    /// Its texture's track (`KMTF`: a flipbook, each key a `TEXS` index
    /// held to the next), when it has one that reads; from 1100 on its
    /// diffuse slot's (0).
    pub fn texture_track(&self, version: u32) -> Option<Track<u32>> {
        let mut r = Reader::new(&self.rest);
        if version >= 1100 {
            r.bytes(28).ok()?;
            for _ in 0..r.u32().ok()? {
                r.u32().ok()?;
                let slot = r.u32().ok()?;
                if self.rest[self.rest.len() - r.remaining()..].starts_with(b"KMTF") {
                    r.bytes(4).ok()?;
                    let track = Track::<u32>::read(&mut r).ok()?;
                    if slot == 0 {
                        return Some(track);
                    }
                }
            }
            return None;
        }
        r.bytes(if version < 900 { 0 } else if version < 1000 { 4 } else { 24 }).ok()?;
        loop {
            match &r.array::<4>().ok()? {
                b"KMTF" => return Track::read(&mut r).ok(),
                b"KMTA" | b"KMTE" | b"KFCA" | b"KFTC" => drop(Track::<f32>::read(&mut r).ok()?),
                b"KFC3" => drop(Track::<[f32; 3]>::read(&mut r).ok()?),
                _ => return None,
            }
        }
    }

    /// Its texture's track, when it goes round a global sequence, `ms` on
    /// round that (`globals`: their lengths).
    pub(crate) fn texture_track_on(&mut self, version: u32, globals: &[u32], ms: u64) {
        let Some(mut track) = self.texture_track(version) else { return };
        let Some(len) = usize::try_from(track.global_sequence).ok().and_then(|g| globals.get(g)).map(|l| i64::from(*l)).filter(|l| *l > 0) else { return };
        let bytes = |t: &Track<u32>| {
            let mut w = Writer::new();
            t.write(b"KMTF", &mut w);
            w.into_bytes()
        };
        let was = bytes(&track);
        let Some(at) = self.rest.windows(was.len()).position(|w| w == was) else { return };
        track.keys.retain(|k| (0..=len).contains(&i64::from(k.frame)));
        for k in &mut track.keys {
            k.frame = (i64::from(k.frame) - (ms % len as u64) as i64).rem_euclid(len) as i32;
        }
        track.keys.sort_by_key(|k| k.frame);
        self.rest.splice(at..at + was.len(), bytes(&track));
    }

    /// The texture a layer is drawn with in SD: its `texture_id`, from
    /// 1100 on its diffuse slot's (0), else its first.
    pub fn diffuse(&self, version: u32) -> u32 {
        match self.textures(version) {
            Some(t) => t.iter().find(|t| t.slot == 0).or(t.first()).map_or(self.texture_id, |t| t.texture_id),
            None => self.texture_id,
        }
    }
}

impl Geoset {
    /// `SKIN` as each vertex's four bones (node ids) and four weights
    /// (out of 255); `None` without one. The file has each bone as an
    /// index into the geoset's matrices (`MATS`, [`matrix_indices`]):
    /// checked on Reforged's 4954 HD models, none past them, and through
    /// them a vertex's bones its matrix group's wherever the two agree.
    /// [`skin_raw`](Self::skin_raw) as the file has it.
    ///
    /// [`matrix_indices`]: Self::matrix_indices
    pub fn skin_of(&self, version: u32) -> Option<Vec<[u16; 8]>> {
        let raw = self.skin_raw(version)?;
        Some(
            raw.into_iter()
                .map(|e| std::array::from_fn(|k| if k < 4 { self.matrix_indices.get(e[k] as usize).map_or(e[k], |id| *id as u16) } else { e[k] }))
                .collect(),
        )
    }

    /// `SKIN` as the file has it: each vertex's four bones (indices into
    /// the geoset's matrices) and weights; a byte an entry up to 1300, two
    /// from 1400.
    pub fn skin_raw(&self, version: u32) -> Option<Vec<[u16; 8]>> {
        let b = self.skin.as_ref()?;
        let wide = version >= 1400;
        let entry = |i: usize| if wide { u16::from_le_bytes([b[i * 2], b[i * 2 + 1]]) } else { b[i] as u16 };
        let n = b.len() / if wide { 2 } else { 1 } / 8;
        Some((0..n).map(|v| std::array::from_fn(|k| entry(v * 8 + k))).collect())
    }

    /// `SKIN` set from each vertex's four bones (node ids) and weights:
    /// each bone written as its index into the geoset's matrices, a bone
    /// they haven't added to them (a matrix group of its own, which no
    /// vertex has). A bone of no weight: index 0.
    pub fn set_skin_nodes(&mut self, version: u32, entries: &[[u16; 8]]) {
        let wide = version >= 1400;
        let mut out = Vec::with_capacity(entries.len() * if wide { 16 } else { 8 });
        for e in entries {
            for k in 0..8 {
                let v = if k < 4 {
                    if e[4 + k] == 0 && e[k] == 0 {
                        0
                    } else {
                        let id = e[k] as u32;
                        match self.matrix_indices.iter().position(|x| *x == id) {
                            Some(i) => i as u16,
                            None => {
                                self.matrix_indices.push(id);
                                self.matrix_groups.push(1);
                                (self.matrix_indices.len() - 1) as u16
                            }
                        }
                    }
                } else {
                    e[k]
                };
                if wide {
                    out.extend(v.to_le_bytes());
                } else {
                    out.push(v.min(0xFF) as u8);
                }
            }
        }
        self.skin = Some(out);
    }
}

impl GeosetAnimation {
    /// The alpha track (`KGAO`), when it has one.
    pub fn alpha_track(&self) -> Option<Track<f32>> {
        self.read_tracks().0
    }

    /// The colour track (`KGAC`: its keys blue, green, red), when it has one.
    pub fn color_track(&self) -> Option<Track<[f32; 3]>> {
        self.read_tracks().1
    }

    /// Its tracks set: `KGAO` then `KGAC`, each when given.
    pub fn set_tracks(&mut self, alpha: Option<&Track<f32>>, color: Option<&Track<[f32; 3]>>) {
        let mut w = Writer::new();
        if let Some(t) = alpha {
            t.write(b"KGAO", &mut w);
        }
        if let Some(t) = color {
            t.write(b"KGAC", &mut w);
        }
        self.tracks = w.into_bytes();
    }

    fn read_tracks(&self) -> (Option<Track<f32>>, Option<Track<[f32; 3]>>) {
        let (mut alpha, mut color) = (None, None);
        let mut r = Reader::new(&self.tracks);
        while !r.is_empty() {
            let Ok(tag) = r.array::<4>() else { break };
            match &tag {
                b"KGAO" => match Track::read(&mut r) {
                    Ok(t) => alpha = Some(t),
                    Err(_) => break,
                },
                b"KGAC" => match Track::read(&mut r) {
                    Ok(t) => color = Some(t),
                    Err(_) => break,
                },
                _ => break,
            }
        }
        (alpha, color)
    }

    /// Its alpha at `frame` of a sequence `start..=end` (a global
    /// sequence's track at its first key): the key at or before it in the
    /// sequence, else the static alpha. No interpolation: enough to tell
    /// shown from hidden.
    pub fn alpha_at(&self, frame: u32, start: u32, end: u32) -> f32 {
        let Some(track) = self.alpha_track() else { return self.alpha };
        if track.global_sequence >= 0 {
            return track.keys.first().map_or(self.alpha, |k| k.value);
        }
        let (frame, start, end) = (frame as i64, start as i64, end as i64);
        track
            .keys
            .iter()
            .rfind(|k| (start..=end).contains(&(k.frame as i64)) && k.frame as i64 <= frame)
            .or_else(|| track.keys.iter().find(|k| (start..=end).contains(&(k.frame as i64))))
            .map_or(self.alpha, |k| k.value)
    }
}

/// A value a track keys: a number, a vector, a quaternion.
pub trait Value: Copy + std::fmt::Debug + PartialEq {
    const SIZE: usize;
    fn read(r: &mut Reader) -> BinResult<Self>;
    fn write(&self, w: &mut Writer);
}

impl Value for f32 {
    const SIZE: usize = 4;
    fn read(r: &mut Reader) -> BinResult<f32> {
        r.f32()
    }
    fn write(&self, w: &mut Writer) {
        w.f32(*self);
    }
}

impl Value for u32 {
    const SIZE: usize = 4;
    fn read(r: &mut Reader) -> BinResult<u32> {
        r.u32()
    }
    fn write(&self, w: &mut Writer) {
        w.u32(*self);
    }
}

impl<const N: usize> Value for [f32; N] {
    const SIZE: usize = 4 * N;
    fn read(r: &mut Reader) -> BinResult<[f32; N]> {
        let mut out = [0.0; N];
        for v in &mut out {
            *v = r.f32()?;
        }
        Ok(out)
    }
    fn write(&self, w: &mut Writer) {
        self.iter().for_each(|v| w.f32(*v));
    }
}

impl<T: Value> Track<T> {
    /// After its tag: the count, interpolation, global sequence, keys.
    fn read(r: &mut Reader) -> BinResult<Track<T>> {
        let count = r.u32()? as usize;
        let interpolation = r.u32()?;
        let global_sequence = r.i32()?;
        let tangents = interpolation > 1;
        let size = 4 + T::SIZE * if tangents { 3 } else { 1 };
        if r.remaining() < count.saturating_mul(size) {
            return Err(r.error(format!("{count} keys of {size} bytes don't fit")));
        }
        let keys = (0..count)
            .map(|_| Ok(Key { frame: r.i32()?, value: T::read(r)?, tangents: if tangents { Some((T::read(r)?, T::read(r)?)) } else { None } }))
            .collect::<BinResult<_>>()?;
        Ok(Track { interpolation, global_sequence, keys })
    }

    fn write(&self, tag: &[u8; 4], w: &mut Writer) {
        w.bytes(tag);
        w.u32(self.keys.len() as u32);
        w.u32(self.interpolation);
        w.i32(self.global_sequence);
        for k in &self.keys {
            w.i32(k.frame);
            k.value.write(w);
            if let Some((a, b)) = &k.tangents {
                a.write(w);
                b.write(w);
            }
        }
    }
}

/// A node's track, in the order the file has them.
#[derive(Debug, Clone, PartialEq)]
pub enum NodeTrack {
    /// `KGTR`.
    Translation(Track<[f32; 3]>),
    /// `KGRT`: a quaternion, x, y, z, w.
    Rotation(Track<[f32; 4]>),
    /// `KGSC`.
    Scaling(Track<[f32; 3]>),
}

/// A node of the model's skeleton (a bone, a helper ...): moved, turned
/// and scaled about its pivot (`PIVT`, by its id), under its parent.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub name: Fixed,
    pub object_id: u32,
    /// -1 (`u32::MAX`) for none.
    pub parent_id: u32,
    /// 0x8 billboarded, 0x1 don't inherit translation ... 0x100 a bone.
    pub flags: u32,
    pub tracks: Vec<NodeTrack>,
}

impl Node {
    pub fn translation(&self) -> Option<&Track<[f32; 3]>> {
        self.tracks.iter().find_map(|t| if let NodeTrack::Translation(t) = t { Some(t) } else { None })
    }
    pub fn rotation(&self) -> Option<&Track<[f32; 4]>> {
        self.tracks.iter().find_map(|t| if let NodeTrack::Rotation(t) = t { Some(t) } else { None })
    }
    pub fn scaling(&self) -> Option<&Track<[f32; 3]>> {
        self.tracks.iter().find_map(|t| if let NodeTrack::Scaling(t) = t { Some(t) } else { None })
    }
    pub fn parent(&self) -> Option<u32> {
        (self.parent_id != u32::MAX).then_some(self.parent_id)
    }
}

/// What a node of the chunks kept as bytes is (`ATCH`, `EVTS`, `CLID`).
#[derive(Debug, Clone, PartialEq)]
pub enum ExtraKind {
    /// `ATCH`: where things are attached (its name says where: `Hand
    /// Right Ref`), a model on it maybe, its id.
    Attachment { path: String, id: u32 },
    /// `EVTS`: an event (`SNDxABCD` a sound, `SPNx` a spawned model,
    /// `UBRx` a splat ...) at its frames.
    Event { frames: Vec<u32>, global_sequence: i32 },
    /// `CLID`: a collision shape: 0 box (two corners), 1 plane, 2 sphere
    /// (its middle, a radius), 3 cylinder (two ends, a radius); in the
    /// game's version (800) as it reads them ([`collision_layout`]): a
    /// vertex of x and y alone with its z 0.
    Collision { shape: u32, vertices: Vec<[f32; 3]>, radius: f32 },
}

/// What follows a collision shape's kind: (whole vertices, one more of x
/// and y alone, a radius). The game (1.26, 0x6F793950) reads, by kind: 0
/// two vertices; 1 one and the next one's x and y; 2 one and a radius; 3
/// a vertex's x and y; any other nothing. Edemium's Glow.mdx has a 3 of
/// two numbers. Reforged's (above 800): 0 and 1 two vertices, 2 one and
/// a radius, 3 two and a radius.
pub fn collision_layout(version: u32, shape: u32) -> (usize, bool, bool) {
    match (version <= 800, shape) {
        (_, 0) => (2, false, false),
        (true, 1) => (1, true, false),
        (_, 2) => (1, false, true),
        (true, 3) => (0, true, false),
        (false, 1) => (2, false, false),
        (false, 3) => (2, false, true),
        _ => (0, false, false),
    }
}

/// `ATCH`: an attachment point, as it reads and writes back: its node, the
/// model on it (a path, mostly none), a number after the path (0 in the
/// game's files), its attachment id, and the rest as it was (its
/// visibility track, `KATV`).
#[derive(Debug, Clone, PartialEq)]
pub struct Attachment {
    pub node: Node,
    pub path: String,
    pub unknown: u32,
    pub id: u32,
    pub rest: Vec<u8>,
}

impl Attachment {
    /// The track saying when it's seen (`KATV`), when it has one.
    pub fn visibility(&self) -> Option<Track<f32>> {
        let mut r = Reader::new(&self.rest);
        (&r.array::<4>().ok()? == b"KATV").then(|| Track::read(&mut r).ok()).flatten()
    }
}

/// A node of the chunks kept as bytes, read.
#[derive(Debug, Clone, PartialEq)]
pub struct Extra {
    pub node: Node,
    pub kind: ExtraKind,
}

/// `CAMS`: a camera of the model's (a portrait's).
#[derive(Debug, Clone, PartialEq)]
pub struct Camera {
    pub name: String,
    pub position: [f32; 3],
    /// Radians.
    pub field_of_view: f32,
    pub far: f32,
    pub near: f32,
    pub target: [f32; 3],
}

/// A camera's tracks: what's added to its place (`KCTR`) and target
/// (`KTTR`), its roll (`KCRL`, radians).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CameraTracks {
    pub position: Option<Track<[f32; 3]>>,
    pub target: Option<Track<[f32; 3]>>,
    pub roll: Option<Track<f32>>,
}

/// `TXAN`: a texture animation, what a layer's texture coordinates do:
/// moved (`KTAT`), turned (`KTAR`, a quaternion), scaled (`KTAS`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TextureAnimation {
    pub translation: Option<Track<[f32; 3]>>,
    pub rotation: Option<Track<[f32; 4]>>,
    pub scaling: Option<Track<[f32; 3]>>,
}

/// `BONE`: a node geosets' vertices are bound to.
#[derive(Debug, Clone, PartialEq)]
pub struct Bone {
    pub node: Node,
    pub geoset_id: u32,
    pub geoset_animation_id: u32,
}

fn read_node(r: &mut Reader) -> BinResult<Node> {
    let at = r.pos();
    let size = r.u32()? as usize;
    if size < 96 {
        return Err(BinError::new(at, format!("a node of {size} bytes")));
    }
    let mut n = Reader::new(r.bytes(size - 4)?);
    let name = fixed(&mut n, 80)?;
    let (object_id, parent_id, flags) = (n.u32()?, n.u32()?, n.u32()?);
    let mut tracks = Vec::new();
    while !n.is_empty() {
        let tag = n.array::<4>()?;
        tracks.push(match &tag {
            b"KGTR" => NodeTrack::Translation(Track::read(&mut n)?),
            b"KGRT" => NodeTrack::Rotation(Track::read(&mut n)?),
            b"KGSC" => NodeTrack::Scaling(Track::read(&mut n)?),
            _ => return Err(BinError::new(at + 4 + n.pos(), format!("a node's track {} unknown", show(&tag)))),
        });
    }
    Ok(Node { name, object_id, parent_id, flags, tracks })
}

fn write_node(n: &Node, w: &mut Writer) {
    let mut nw = Writer::new();
    nw.bytes(&n.name.0);
    nw.u32(n.object_id);
    nw.u32(n.parent_id);
    nw.u32(n.flags);
    for t in &n.tracks {
        match t {
            NodeTrack::Translation(t) => t.write(b"KGTR", &mut nw),
            NodeTrack::Rotation(t) => t.write(b"KGRT", &mut nw),
            NodeTrack::Scaling(t) => t.write(b"KGSC", &mut nw),
        }
    }
    sized(w, nw);
}

/// The items of a chunk kept as bytes that are nodes (`ATCH`, `PREM`,
/// `CORN` each after its size; `EVTS`, `CLID` a node and what follows):
/// each item's start, end and its node's start; `None` for another chunk,
/// or when they don't read so.
pub(crate) fn node_items(tag: &[u8; 4], data: &[u8]) -> Option<Vec<(usize, usize, usize)>> {
    let u32_at = |at: usize| data.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let mut out = Vec::new();
    let mut at = 0;
    while at < data.len() {
        let start = at;
        match tag {
            b"ATCH" | b"PREM" | b"CORN" => {
                let size = u32_at(at)? as usize;
                if size < 4 + 92 {
                    return None;
                }
                out.push((start, start + size, start + 4));
                at += size;
            }
            b"EVTS" | b"CLID" => {
                let node = u32_at(at)? as usize;
                at += node;
                if tag == b"EVTS" {
                    if data.get(at..at + 4) == Some(b"KEVT") {
                        at += 12 + u32_at(at + 4)? as usize * 4;
                    }
                } else {
                    let shape = u32_at(at)?;
                    at += 4 + if shape == 2 { 12 } else { 24 } + if shape == 2 || shape == 3 { 4 } else { 0 };
                }
                out.push((start, at, start));
            }
            _ => return None,
        }
    }
    (at == data.len()).then_some(out)
}

/// The size of a value of the tracks kept as bytes, by tag.
fn track_value_size(tag: &[u8]) -> Option<usize> {
    Some(match tag {
        b"KGAO" | b"KMTA" | b"KMTF" | b"KMTE" | b"KFCA" | b"KFTC" | b"KATV" | b"KCRL" => 4,
        b"KGAC" | b"KFC3" | b"KCTR" | b"KTTR" => 12,
        _ => return None,
    })
}

/// Tracks kept as bytes (one after another to the end, each a tag
/// [`track_value_size`] knows), their keys of frames `a` to `b` copied
/// `shift` on (a global sequence's left alone, keys there replaced): the
/// bytes and how many keys; `None` when they don't read so.
fn copy_track_bytes(buf: &[u8], a: i32, b: i32, shift: i32) -> Option<(Vec<u8>, usize)> {
    let mut r = Reader::new(buf);
    let mut w = Writer::new();
    let mut n = 0;
    while !r.is_empty() {
        let tag = r.bytes(4).ok()?.to_vec();
        let vs = track_value_size(&tag)?;
        let (count, interp, global) = (r.u32().ok()? as usize, r.u32().ok()?, r.i32().ok()?);
        let size = 4 + vs * if interp > 1 { 3 } else { 1 };
        let keys: Vec<Vec<u8>> = (0..count).map(|_| r.bytes(size).map(<[u8]>::to_vec)).collect::<Result<_, _>>().ok()?;
        let frame = |k: &Vec<u8>| i32::from_le_bytes([k[0], k[1], k[2], k[3]]);
        let mut out = keys.clone();
        if global < 0 {
            let copies: Vec<Vec<u8>> = keys
                .iter()
                .filter(|k| (a..=b).contains(&frame(k)))
                .map(|k| {
                    let mut c = k.clone();
                    c[..4].copy_from_slice(&(frame(k) + shift).to_le_bytes());
                    c
                })
                .collect();
            n += copies.len();
            out.retain(|k| !(a + shift..=b + shift).contains(&frame(k)) || copies.is_empty());
            out.extend(copies);
            out.sort_by_key(frame);
        }
        w.bytes(&tag);
        w.u32(out.len() as u32);
        w.u32(interp);
        w.i32(global);
        out.iter().for_each(|k| w.bytes(k));
    }
    Some((w.into_bytes(), n))
}

/// The events' (`EVTS`) frames of `a` to `b` copied `shift` on: the
/// chunk's bytes and how many; `None` when they don't read so.
fn copy_event_frames(data: &[u8], a: i32, b: i32, shift: i32) -> Option<(Vec<u8>, usize)> {
    let mut r = Reader::new(data);
    let mut w = Writer::new();
    let mut n = 0;
    while !r.is_empty() {
        let node = read_node(&mut r).ok()?;
        write_node(&node, &mut w);
        if r.remaining() >= 4 && &data[r.pos()..r.pos() + 4] == b"KEVT" {
            r.bytes(4).ok()?;
            let count = r.u32().ok()?;
            let global = r.i32().ok()?;
            let mut frames: Vec<u32> = (0..count).map(|_| r.u32()).collect::<Result<_, _>>().ok()?;
            if global < 0 {
                let copies: Vec<u32> = frames.iter().filter(|f| (a..=b).contains(&(**f as i32))).map(|f| (*f as i32 + shift) as u32).collect();
                n += copies.len();
                if !copies.is_empty() {
                    frames.retain(|f| !(a + shift..=b + shift).contains(&(*f as i32)));
                    frames.extend(copies);
                    frames.sort_unstable();
                }
            }
            w.bytes(b"KEVT");
            w.u32(frames.len() as u32);
            w.i32(global);
            frames.iter().for_each(|f| w.u32(*f));
        }
    }
    Some((w.into_bytes(), n))
}

/// `PRE2`: a particle emitter (its node, its particles' look and life,
/// its tracks: `KP2S` speed, `KP2R` variation, `KP2L` latitude, `KP2G`
/// gravity, `KP2E` emission rate, `KP2N` length, `KP2W` width, `KP2V`
/// visibility, in the file's order).
#[derive(Debug, Clone, PartialEq)]
pub struct Emitter2 {
    pub node: Node,
    pub speed: f32,
    pub variation: f32,
    /// Degrees from straight up.
    pub latitude: f32,
    pub gravity: f32,
    /// Seconds.
    pub life_span: f32,
    /// Particles a second.
    pub emission_rate: f32,
    pub length: f32,
    pub width: f32,
    /// 0 blend, 1 additive, 2 modulate, 3 modulate 2x, 4 alpha key.
    pub filter_mode: u32,
    pub rows: u32,
    pub columns: u32,
    /// 0 head, 1 tail, 2 both.
    pub head_or_tail: u32,
    pub tail_length: f32,
    /// The middle of a particle's life, 0-1.
    pub time_middle: f32,
    pub segment_colors: [[f32; 3]; 3],
    pub segment_alphas: [u8; 3],
    pub segment_scaling: [f32; 3],
    /// Start, end, repeat: the texture's cells a particle's head and
    /// tail show, before and after the middle.
    pub head_intervals: [u32; 3],
    pub head_decay_intervals: [u32; 3],
    pub tail_intervals: [u32; 3],
    pub tail_decay_intervals: [u32; 3],
    pub texture_id: u32,
    pub squirt: u32,
    pub priority_plane: i32,
    pub replaceable_id: u32,
    pub tracks: Vec<([u8; 4], Track<f32>)>,
}

impl Emitter2 {
    /// Its track `tag` (`KP2E` ...).
    pub fn track(&self, tag: &[u8; 4]) -> Option<&Track<f32>> {
        self.tracks.iter().find(|(t, _)| t == tag).map(|(_, t)| t)
    }
}

fn read_emitter2(r: &mut Reader) -> BinResult<Emitter2> {
    let at = r.pos();
    let size = r.u32()? as usize;
    let mut e = Reader::new(r.bytes(size.checked_sub(4).ok_or_else(|| BinError::new(at, "an emitter of no size"))?)?);
    let node = read_node(&mut e)?;
    let f = |e: &mut Reader| e.f32();
    let u3 = |e: &mut Reader| -> BinResult<[u32; 3]> { Ok([e.u32()?, e.u32()?, e.u32()?]) };
    let (speed, variation, latitude, gravity, life_span, emission_rate, length, width) = (f(&mut e)?, f(&mut e)?, f(&mut e)?, f(&mut e)?, f(&mut e)?, f(&mut e)?, f(&mut e)?, f(&mut e)?);
    let (filter_mode, rows, columns, head_or_tail) = (e.u32()?, e.u32()?, e.u32()?, e.u32()?);
    let (tail_length, time_middle) = (f(&mut e)?, f(&mut e)?);
    let segment_colors = [vec3(&mut e)?, vec3(&mut e)?, vec3(&mut e)?];
    let segment_alphas = [e.u8()?, e.u8()?, e.u8()?];
    let segment_scaling = vec3(&mut e)?;
    let (head_intervals, head_decay_intervals, tail_intervals, tail_decay_intervals) = (u3(&mut e)?, u3(&mut e)?, u3(&mut e)?, u3(&mut e)?);
    let (texture_id, squirt, priority_plane, replaceable_id) = (e.u32()?, e.u32()?, e.i32()?, e.u32()?);
    let mut tracks = Vec::new();
    while !e.is_empty() {
        let tag = e.array::<4>()?;
        if !matches!(&tag, b"KP2S" | b"KP2R" | b"KP2L" | b"KP2G" | b"KP2E" | b"KP2N" | b"KP2W" | b"KP2V") {
            return Err(BinError::new(at + 4 + e.pos(), format!("an emitter's track {} unknown", show(&tag))));
        }
        tracks.push((tag, Track::read(&mut e)?));
    }
    Ok(Emitter2 {
        node,
        speed,
        variation,
        latitude,
        gravity,
        life_span,
        emission_rate,
        length,
        width,
        filter_mode,
        rows,
        columns,
        head_or_tail,
        tail_length,
        time_middle,
        segment_colors,
        segment_alphas,
        segment_scaling,
        head_intervals,
        head_decay_intervals,
        tail_intervals,
        tail_decay_intervals,
        texture_id,
        squirt,
        priority_plane,
        replaceable_id,
        tracks,
    })
}

fn write_emitter2(e: &Emitter2, w: &mut Writer) {
    let mut ew = Writer::new();
    write_node(&e.node, &mut ew);
    for v in [e.speed, e.variation, e.latitude, e.gravity, e.life_span, e.emission_rate, e.length, e.width] {
        ew.f32(v);
    }
    for v in [e.filter_mode, e.rows, e.columns, e.head_or_tail] {
        ew.u32(v);
    }
    ew.f32(e.tail_length);
    ew.f32(e.time_middle);
    e.segment_colors.iter().flatten().for_each(|v| ew.f32(*v));
    e.segment_alphas.iter().for_each(|v| ew.u8(*v));
    e.segment_scaling.iter().for_each(|v| ew.f32(*v));
    for i in [e.head_intervals, e.head_decay_intervals, e.tail_intervals, e.tail_decay_intervals] {
        i.iter().for_each(|v| ew.u32(*v));
    }
    ew.u32(e.texture_id);
    ew.u32(e.squirt);
    ew.i32(e.priority_plane);
    ew.u32(e.replaceable_id);
    for (tag, t) in &e.tracks {
        t.write(tag, &mut ew);
    }
    sized(w, ew);
}

/// `LITE`: a light: its node (its rotation turns a directional light),
/// its kind (0 omni, 1 directional, 2 ambient), attenuation, colour
/// (red, green, blue; its tracks' keys blue, green, red, as the game
/// reads them) and intensity, its ambient colour and intensity;
/// Reforged's more by the version (as HiveWE reads them): from 1300
/// whether it casts shadows (after its kind) and where they start and
/// end, from 1200 their intensity, from 1600 its falloff (quadratic,
/// linear) and damping; its tracks (`KLAS` `KLAE` attenuation, `KLAC`
/// `KLAI` colour and intensity, `KLBC` `KLBI` ambient's, `KLAV`
/// visibility; Reforged's `KLSS` `KLSE` `KLSI` shadows', `KLQF` `KLLF`
/// `KLDA` falloff's) in order.
#[derive(Debug, Clone, PartialEq)]
pub struct Light {
    pub node: Node,
    pub kind: u32,
    pub attenuation_start: f32,
    pub attenuation_end: f32,
    pub color: [f32; 3],
    pub intensity: f32,
    pub ambient_color: [f32; 3],
    pub ambient_intensity: f32,
    /// From 1300 (0 before).
    pub shadows: u32,
    /// From 1200.
    pub shadow_intensity: f32,
    /// From 1300.
    pub shadow_start: f32,
    pub shadow_end: f32,
    /// From 1600: quadratic, linear falloff, damping.
    pub falloff: [f32; 3],
    pub tracks: Vec<([u8; 4], LightTrack)>,
}

/// A light's track: a number, or a colour.
#[derive(Debug, Clone, PartialEq)]
pub enum LightTrack {
    Number(Track<f32>),
    Color(Track<[f32; 3]>),
}

impl Light {
    pub fn number(&self, tag: &[u8; 4]) -> Option<&Track<f32>> {
        self.tracks.iter().find_map(|(t, k)| if t == tag { if let LightTrack::Number(k) = k { Some(k) } else { None } } else { None })
    }
    pub fn color(&self, tag: &[u8; 4]) -> Option<&Track<[f32; 3]>> {
        self.tracks.iter().find_map(|(t, k)| if t == tag { if let LightTrack::Color(k) = k { Some(k) } else { None } } else { None })
    }
}

fn read_light(r: &mut Reader, version: u32) -> BinResult<Light> {
    let at = r.pos();
    let size = r.u32()? as usize;
    let mut l = Reader::new(r.bytes(size.checked_sub(4).ok_or_else(|| BinError::new(at, "a light of no size"))?)?);
    let node = read_node(&mut l)?;
    let kind = l.u32()?;
    let shadows = if version >= 1300 { l.u32()? } else { 0 };
    let (attenuation_start, attenuation_end) = (l.f32()?, l.f32()?);
    let (color, intensity, ambient_color, ambient_intensity) = (vec3(&mut l)?, l.f32()?, vec3(&mut l)?, l.f32()?);
    let shadow_intensity = if version >= 1200 { l.f32()? } else { 0.0 };
    let (shadow_start, shadow_end) = if version >= 1300 { (l.f32()?, l.f32()?) } else { (0.0, 0.0) };
    let falloff = if version >= 1600 { vec3(&mut l)? } else { [0.0; 3] };
    let mut tracks = Vec::new();
    while !l.is_empty() {
        let tag = l.array::<4>()?;
        let track = match &tag {
            b"KLAS" | b"KLAE" | b"KLAI" | b"KLBI" | b"KLAV" | b"KLSS" | b"KLSE" | b"KLSI" | b"KLQF" | b"KLLF" | b"KLDA" => LightTrack::Number(Track::read(&mut l)?),
            b"KLAC" | b"KLBC" => LightTrack::Color(Track::read(&mut l)?),
            _ => return Err(BinError::new(at + 4 + l.pos(), format!("a light's track {} unknown", show(&tag)))),
        };
        tracks.push((tag, track));
    }
    Ok(Light { node, kind, attenuation_start, attenuation_end, color, intensity, ambient_color, ambient_intensity, shadows, shadow_intensity, shadow_start, shadow_end, falloff, tracks })
}

fn write_light(l: &Light, w: &mut Writer, version: u32) {
    let mut lw = Writer::new();
    write_node(&l.node, &mut lw);
    lw.u32(l.kind);
    if version >= 1300 {
        lw.u32(l.shadows);
    }
    lw.f32(l.attenuation_start);
    lw.f32(l.attenuation_end);
    l.color.iter().for_each(|v| lw.f32(*v));
    lw.f32(l.intensity);
    l.ambient_color.iter().for_each(|v| lw.f32(*v));
    lw.f32(l.ambient_intensity);
    if version >= 1200 {
        lw.f32(l.shadow_intensity);
    }
    if version >= 1300 {
        lw.f32(l.shadow_start);
        lw.f32(l.shadow_end);
    }
    if version >= 1600 {
        l.falloff.iter().for_each(|v| lw.f32(*v));
    }
    for (tag, t) in &l.tracks {
        match t {
            LightTrack::Number(t) => t.write(tag, &mut lw),
            LightTrack::Color(t) => t.write(tag, &mut lw),
        }
    }
    sized(w, lw);
}

/// `RIBB`: a ribbon emitter: its node; the ribbon's height above and
/// below it, alpha, colour (red, green, blue; its keys blue first), how long a segment lasts
/// (seconds), its texture's cell (`texture_slot` of `rows` by
/// `columns`), segments a second, its material, gravity; its tracks
/// (`KRHA` `KRHB` height above and below, `KRAL` alpha, `KRCO` colour,
/// `KRTX` the cell, `KRVS` visibility) in order.
#[derive(Debug, Clone, PartialEq)]
pub struct Ribbon {
    pub node: Node,
    pub height_above: f32,
    pub height_below: f32,
    pub alpha: f32,
    pub color: [f32; 3],
    pub life_span: f32,
    pub texture_slot: u32,
    pub emission_rate: u32,
    pub rows: u32,
    pub columns: u32,
    pub material_id: u32,
    pub gravity: f32,
    pub tracks: Vec<([u8; 4], RibbonTrack)>,
}

/// A ribbon's track: a number, a colour, a cell.
#[derive(Debug, Clone, PartialEq)]
pub enum RibbonTrack {
    Number(Track<f32>),
    Color(Track<[f32; 3]>),
    Slot(Track<u32>),
}

impl Ribbon {
    pub fn number(&self, tag: &[u8; 4]) -> Option<&Track<f32>> {
        self.tracks.iter().find_map(|(t, k)| match k {
            RibbonTrack::Number(k) if t == tag => Some(k),
            _ => None,
        })
    }
    pub fn color(&self, tag: &[u8; 4]) -> Option<&Track<[f32; 3]>> {
        self.tracks.iter().find_map(|(t, k)| match k {
            RibbonTrack::Color(k) if t == tag => Some(k),
            _ => None,
        })
    }
    pub fn slot(&self, tag: &[u8; 4]) -> Option<&Track<u32>> {
        self.tracks.iter().find_map(|(t, k)| match k {
            RibbonTrack::Slot(k) if t == tag => Some(k),
            _ => None,
        })
    }
}

fn read_ribbon(r: &mut Reader) -> BinResult<Ribbon> {
    let at = r.pos();
    let size = r.u32()? as usize;
    let mut l = Reader::new(r.bytes(size.checked_sub(4).ok_or_else(|| BinError::new(at, "a ribbon of no size"))?)?);
    let node = read_node(&mut l)?;
    let (height_above, height_below, alpha, color, life_span) = (l.f32()?, l.f32()?, l.f32()?, vec3(&mut l)?, l.f32()?);
    let (texture_slot, emission_rate, rows, columns, material_id, gravity) = (l.u32()?, l.u32()?, l.u32()?, l.u32()?, l.u32()?, l.f32()?);
    let mut tracks = Vec::new();
    while !l.is_empty() {
        let tag = l.array::<4>()?;
        let track = match &tag {
            b"KRHA" | b"KRHB" | b"KRAL" | b"KRVS" => RibbonTrack::Number(Track::read(&mut l)?),
            b"KRCO" => RibbonTrack::Color(Track::read(&mut l)?),
            b"KRTX" => RibbonTrack::Slot(Track::read(&mut l)?),
            _ => return Err(BinError::new(at + 4 + l.pos(), format!("a ribbon's track {} unknown", show(&tag)))),
        };
        tracks.push((tag, track));
    }
    Ok(Ribbon { node, height_above, height_below, alpha, color, life_span, texture_slot, emission_rate, rows, columns, material_id, gravity, tracks })
}

fn write_ribbon(x: &Ribbon, w: &mut Writer) {
    let mut lw = Writer::new();
    write_node(&x.node, &mut lw);
    for v in [x.height_above, x.height_below, x.alpha] {
        lw.f32(v);
    }
    x.color.iter().for_each(|v| lw.f32(*v));
    lw.f32(x.life_span);
    for v in [x.texture_slot, x.emission_rate, x.rows, x.columns, x.material_id] {
        lw.u32(v);
    }
    lw.f32(x.gravity);
    for (tag, t) in &x.tracks {
        match t {
            RibbonTrack::Number(t) => t.write(tag, &mut lw),
            RibbonTrack::Color(t) => t.write(tag, &mut lw),
            RibbonTrack::Slot(t) => t.write(tag, &mut lw),
        }
    }
    sized(w, lw);
}

/// A chunk of the file, in its order.
#[derive(Debug, Clone, PartialEq)]
pub enum Chunk {
    Version(u32),
    Info(Info),
    Sequences(Vec<Sequence>),
    GlobalSequences(Vec<u32>),
    Materials(Vec<Material>),
    Textures(Vec<Texture>),
    Geosets(Vec<Geoset>),
    Pivots(Vec<[f32; 3]>),
    GeosetAnimations(Vec<GeosetAnimation>),
    Bones(Vec<Bone>),
    Helpers(Vec<Node>),
    Emitters2(Vec<Emitter2>),
    /// Every version's (Reforged's fields by its version).
    Lights(Vec<Light>),
    Ribbons(Vec<Ribbon>),
    /// Any other chunk (`BONE`, `HELP`, `PRE2` ...), its bytes.
    Other { tag: [u8; 4], data: Vec<u8> },
}

/// A whole model.
#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    pub chunks: Vec<Chunk>,
}

macro_rules! getter {
    ($name:ident, $variant:ident, $ty:ty) => {
        /// The chunk's items; none without it.
        pub fn $name(&self) -> &[$ty] {
            self.chunks.iter().find_map(|c| if let Chunk::$variant(v) = c { Some(v.as_slice()) } else { None }).unwrap_or(&[])
        }
    };
}

impl Model {
    /// `VERS`; 800 without it.
    pub fn version(&self) -> u32 {
        self.chunks.iter().find_map(|c| if let Chunk::Version(v) = c { Some(*v) } else { None }).unwrap_or(800)
    }

    pub fn info(&self) -> Option<&Info> {
        self.chunks.iter().find_map(|c| if let Chunk::Info(i) = c { Some(i) } else { None })
    }

    /// The nodes of the chunks kept as bytes (`ATCH`, `PREM`, `CORN`,
    /// `EVTS`, `CLID`), as far as they read: any may be a bone's parent.
    pub fn kept_nodes(&self) -> Vec<Node> {
        let mut out = Vec::new();
        for c in &self.chunks {
            let Chunk::Other { tag, data } = c else { continue };
            for (_, end, node) in node_items(tag, data).unwrap_or_default() {
                out.extend(data.get(node..end).and_then(|b| read_node(&mut Reader::new(b)).ok()));
            }
        }
        out
    }

    /// The attachments, events and collision shapes (chunks kept as
    /// bytes), as far as they read.
    pub fn extras(&self) -> Vec<Extra> {
        let mut out = Vec::new();
        for c in &self.chunks {
            let Chunk::Other { tag, data } = c else { continue };
            let mut r = Reader::new(data);
            let _ = (|| -> BinResult<()> {
                match tag {
                    b"ATCH" => {
                        while !r.is_empty() {
                            let size = r.u32()? as usize;
                            let mut a = Reader::new(r.bytes(size.saturating_sub(4))?);
                            let node = read_node(&mut a)?;
                            let path = fixed(&mut a, 256)?.text();
                            let (_, id) = (a.u32()?, a.u32()?);
                            out.push(Extra { node, kind: ExtraKind::Attachment { path, id } });
                        }
                    }
                    b"EVTS" => {
                        while !r.is_empty() {
                            let node = read_node(&mut r)?;
                            let (mut frames, mut global_sequence) = (Vec::new(), -1);
                            if r.remaining() >= 4 && &data[r.pos()..r.pos() + 4] == b"KEVT" {
                                r.bytes(4)?;
                                let count = r.u32()?;
                                global_sequence = r.i32()?;
                                for _ in 0..count {
                                    frames.push(r.u32()?);
                                }
                            }
                            out.push(Extra { node, kind: ExtraKind::Event { frames, global_sequence } });
                        }
                    }
                    b"CLID" => {
                        while !r.is_empty() {
                            let node = read_node(&mut r)?;
                            let shape = r.u32()?;
                            let (whole, part, has_radius) = collision_layout(self.version(), shape);
                            let mut vertices = Vec::new();
                            for _ in 0..whole {
                                vertices.push([r.f32()?, r.f32()?, r.f32()?]);
                            }
                            if part {
                                vertices.push([r.f32()?, r.f32()?, 0.0]);
                            }
                            let radius = if has_radius { r.f32()? } else { 0.0 };
                            out.push(Extra { node, kind: ExtraKind::Collision { shape, vertices, radius } });
                        }
                    }
                    _ => {}
                }
                Ok(())
            })();
        }
        out
    }

    /// The attachment points (`ATCH`, kept as bytes), as far as they read.
    pub fn attachments(&self) -> Vec<Attachment> {
        let mut out = Vec::new();
        for c in &self.chunks {
            let Chunk::Other { tag: [b'A', b'T', b'C', b'H'], data } = c else { continue };
            let mut r = Reader::new(data);
            let _ = (|| -> BinResult<()> {
                while !r.is_empty() {
                    let size = r.u32()? as usize;
                    let body = r.bytes(size.saturating_sub(4))?;
                    let mut a = Reader::new(body);
                    let node = read_node(&mut a)?;
                    let path = fixed(&mut a, 256)?.text();
                    let (unknown, id) = (a.u32()?, a.u32()?);
                    let rest = body[a.pos()..].to_vec();
                    out.push(Attachment { node, path, unknown, id, rest });
                }
                Ok(())
            })();
        }
        out
    }

    /// The attachment points set (`ATCH` written; none: the chunk taken
    /// out), in the game's files' place (after the helpers).
    pub fn set_attachments(&mut self, list: &[Attachment]) {
        let mut w = Writer::new();
        for a in list {
            let mut aw = Writer::new();
            write_node(&a.node, &mut aw);
            aw.bytes(&Fixed::new(&a.path, 256).0);
            aw.u32(a.unknown);
            aw.u32(a.id);
            aw.bytes(&a.rest);
            let body = aw.into_bytes();
            w.u32(body.len() as u32 + 4);
            w.bytes(&body);
        }
        let data = w.into_bytes();
        let at = self.chunks.iter().position(|c| matches!(c, Chunk::Other { tag, .. } if tag == b"ATCH"));
        match (at, list.is_empty()) {
            (Some(i), true) => {
                self.chunks.remove(i);
            }
            (Some(i), false) => self.chunks[i] = Chunk::Other { tag: *b"ATCH", data },
            (None, false) => {
                let i = self.chunks.iter().position(|c| matches!(c, Chunk::Pivots(_) | Chunk::Emitters2(_) | Chunk::Ribbons(_))).unwrap_or(self.chunks.len());
                self.chunks.insert(i, Chunk::Other { tag: *b"ATCH", data });
            }
            (None, true) => {}
        }
    }

    /// The texture animations (`TXAN`, kept as bytes), as far as they read.
    pub fn texture_animations(&self) -> Vec<TextureAnimation> {
        let mut out = Vec::new();
        for c in &self.chunks {
            let Chunk::Other { tag: [b'T', b'X', b'A', b'N'], data } = c else { continue };
            let mut r = Reader::new(data);
            let _ = (|| -> BinResult<()> {
                while !r.is_empty() {
                    let size = r.u32()? as usize;
                    let mut t = Reader::new(r.bytes(size.saturating_sub(4))?);
                    let mut a = TextureAnimation::default();
                    while !t.is_empty() {
                        match &t.array::<4>()? {
                            b"KTAT" => a.translation = Some(Track::read(&mut t)?),
                            b"KTAR" => a.rotation = Some(Track::read(&mut t)?),
                            b"KTAS" => a.scaling = Some(Track::read(&mut t)?),
                            _ => break,
                        }
                    }
                    out.push(a);
                }
                Ok(())
            })();
        }
        out
    }

    /// The texture animations set (`TXAN` written; none: the chunk taken
    /// out), each its tracks in order.
    pub fn set_texture_animations(&mut self, anims: &[TextureAnimation]) {
        let mut w = Writer::new();
        for a in anims {
            let mut t = Writer::new();
            if let Some(x) = &a.translation {
                x.write(b"KTAT", &mut t);
            }
            if let Some(x) = &a.rotation {
                x.write(b"KTAR", &mut t);
            }
            if let Some(x) = &a.scaling {
                x.write(b"KTAS", &mut t);
            }
            let body = t.into_bytes();
            w.u32(body.len() as u32 + 4);
            w.bytes(&body);
        }
        let data = w.into_bytes();
        let at = self.chunks.iter().position(|c| matches!(c, Chunk::Other { tag, .. } if tag == b"TXAN"));
        match (at, anims.is_empty()) {
            (Some(i), true) => {
                self.chunks.remove(i);
            }
            (Some(i), false) => self.chunks[i] = Chunk::Other { tag: *b"TXAN", data },
            (None, false) => {
                // After the textures, before the geosets (the game's files' order).
                let i = self.chunks.iter().position(|c| matches!(c, Chunk::Geosets(_) | Chunk::GeosetAnimations(_) | Chunk::Bones(_))).unwrap_or(self.chunks.len());
                self.chunks.insert(i, Chunk::Other { tag: *b"TXAN", data });
            }
            (None, true) => {}
        }
    }

    /// The model's cameras (`CAMS`), as far as they read.
    pub fn cameras(&self) -> Vec<Camera> {
        let mut out = Vec::new();
        for c in &self.chunks {
            let Chunk::Other { tag: [b'C', b'A', b'M', b'S'], data } = c else { continue };
            let mut r = Reader::new(data);
            let _ = (|| -> BinResult<()> {
                while !r.is_empty() {
                    let head = r.u32()?;
                    let (size, variant) = ((head & 0xFF_FFFF) as usize, head >> 24);
                    let mut c = Reader::new(r.bytes(size.saturating_sub(4))?);
                    let name = fixed(&mut c, 80)?.text();
                    let position = [c.f32()?, c.f32()?, c.f32()?];
                    let (field_of_view, far, near) = (c.f32()?, c.f32()?, c.f32()?);
                    if matches!(variant, 1 | 2) {
                        c.bytes(12)?;
                    }
                    let target = [c.f32()?, c.f32()?, c.f32()?];
                    out.push(Camera { name, position, field_of_view, far, near, target });
                }
                Ok(())
            })();
        }
        out
    }

    /// Each camera's tracks, in [`cameras`](Self::cameras)' order, as far
    /// as they read.
    pub fn camera_tracks(&self) -> Vec<CameraTracks> {
        self.camera_bytes()
            .iter()
            .map(|(head, data)| {
                let mut out = CameraTracks::default();
                let mut r = Reader::new(data);
                // Its name, position, field of view, far, near, target.
                let before = 80 + 12 + 12 + if matches!(head >> 24, 1 | 2) { 12 } else { 0 } + 12;
                let _ = (|| -> BinResult<()> {
                    r.bytes(before)?;
                    while !r.is_empty() {
                        match &r.array::<4>()? {
                            b"KCTR" => out.position = Some(Track::read(&mut r)?),
                            b"KTTR" => out.target = Some(Track::read(&mut r)?),
                            b"KCRL" => out.roll = Some(Track::read(&mut r)?),
                            _ => break,
                        }
                    }
                    Ok(())
                })();
                out
            })
            .collect()
    }

    /// Each camera's bytes as the file has them (`CAMS`): its first word
    /// (its size, a variant in its top byte), the rest (its name,
    /// position, field of view, far and near, maybe twelve bytes more, its
    /// target, its tracks).
    pub fn camera_bytes(&self) -> Vec<(u32, Vec<u8>)> {
        let mut out = Vec::new();
        for c in &self.chunks {
            let Chunk::Other { tag: [b'C', b'A', b'M', b'S'], data } = c else { continue };
            let mut r = Reader::new(data);
            let _ = (|| -> BinResult<()> {
                while !r.is_empty() {
                    let head = r.u32()?;
                    let size = (head & 0xFF_FFFF) as usize;
                    out.push((head, r.bytes(size.saturating_sub(4))?.to_vec()));
                }
                Ok(())
            })();
        }
        out
    }

    /// The cameras' bytes set (`CAMS` written, each its size made anew;
    /// none: the chunk taken out), in the game's files' place.
    pub fn set_camera_bytes(&mut self, list: &[(u32, Vec<u8>)]) {
        let mut w = Writer::new();
        for (head, body) in list {
            w.u32((head & 0xFF00_0000) | (body.len() as u32 + 4));
            w.bytes(body);
        }
        let data = w.into_bytes();
        let at = self.chunks.iter().position(|c| matches!(c, Chunk::Other { tag, .. } if tag == b"CAMS"));
        match (at, list.is_empty()) {
            (Some(i), true) => {
                self.chunks.remove(i);
            }
            (Some(i), false) => self.chunks[i] = Chunk::Other { tag: *b"CAMS", data },
            (None, false) => {
                let i = self.chunks.iter().position(|c| matches!(c, Chunk::Other { tag, .. } if tag == b"EVTS" || tag == b"CLID" || tag == b"FAFX" || tag == b"BPOS")).unwrap_or(self.chunks.len());
                self.chunks.insert(i, Chunk::Other { tag: *b"CAMS", data });
            }
            (None, true) => {}
        }
    }

    /// Every key of frames `a` to `b` copied to start at `to` (an
    /// animation copied): each track of the nodes, the geosets'
    /// animations, the layers, the particle emitters, lights, ribbons,
    /// texture animations, attachment points and cameras, and the events'
    /// frames; a global sequence's track left alone, keys already there
    /// replaced. How many keys were copied.
    pub fn copy_frames(&mut self, a: u32, b: u32, to: u32) -> usize {
        let (a, b, shift) = (a as i32, b as i32, to as i32 - a as i32);
        fn typed<T: Copy>(t: &mut Track<T>, a: i32, b: i32, shift: i32) -> usize {
            if t.global_sequence >= 0 {
                return 0;
            }
            let copies: Vec<Key<T>> = t.keys.iter().filter(|k| k.frame >= a && k.frame <= b).map(|k| Key { frame: k.frame + shift, ..*k }).collect();
            let n = copies.len();
            t.keys.retain(|k| k.frame < a + shift || k.frame > b + shift);
            t.keys.extend(copies);
            t.keys.sort_by_key(|k| k.frame);
            n
        }
        let mut n = 0;
        let node = |nd: &mut Node, n: &mut usize| {
            for t in &mut nd.tracks {
                *n += match t {
                    NodeTrack::Translation(t) | NodeTrack::Scaling(t) => typed(t, a, b, shift),
                    NodeTrack::Rotation(t) => typed(t, a, b, shift),
                };
            }
        };
        let anims = self.texture_animations();
        let mut attachments = self.attachments();
        let mut cameras = self.camera_bytes();
        for c in &mut self.chunks {
            match c {
                Chunk::Bones(v) => v.iter_mut().for_each(|x| node(&mut x.node, &mut n)),
                Chunk::Helpers(v) => v.iter_mut().for_each(|x| node(x, &mut n)),
                Chunk::Lights(v) => {
                    for l in v {
                        node(&mut l.node, &mut n);
                        for (_, t) in &mut l.tracks {
                            n += match t {
                                LightTrack::Number(t) => typed(t, a, b, shift),
                                LightTrack::Color(t) => typed(t, a, b, shift),
                            };
                        }
                    }
                }
                Chunk::Emitters2(v) => {
                    for e in v {
                        node(&mut e.node, &mut n);
                        e.tracks.iter_mut().for_each(|(_, t)| n += typed(t, a, b, shift));
                    }
                }
                Chunk::Ribbons(v) => {
                    for r in v {
                        node(&mut r.node, &mut n);
                        for (_, t) in &mut r.tracks {
                            n += match t {
                                RibbonTrack::Number(t) => typed(t, a, b, shift),
                                RibbonTrack::Color(t) => typed(t, a, b, shift),
                                RibbonTrack::Slot(t) => typed(t, a, b, shift),
                            };
                        }
                    }
                }
                Chunk::GeosetAnimations(v) => {
                    for g in v {
                        if let Some((bytes, k)) = copy_track_bytes(&g.tracks, a, b, shift) {
                            g.tracks = bytes;
                            n += k;
                        }
                    }
                }
                Chunk::Materials(v) => {
                    for l in v.iter_mut().flat_map(|m| m.layers.iter_mut()) {
                        // Its tracks after whatever comes before them (Reforged's more).
                        let at = (0..=l.rest.len()).step_by(4).find(|o| *o == l.rest.len() || copy_track_bytes(&l.rest[*o..], 0, 0, 0).is_some());
                        if let Some(o) = at.filter(|o| *o < l.rest.len())
                            && let Some((bytes, k)) = copy_track_bytes(&l.rest[o..], a, b, shift)
                        {
                            l.rest.truncate(o);
                            l.rest.extend(bytes);
                            n += k;
                        }
                    }
                }
                Chunk::Other { tag, data } if tag == b"EVTS" => {
                    if let Some((bytes, k)) = copy_event_frames(data, a, b, shift) {
                        *data = bytes;
                        n += k;
                    }
                }
                _ => {}
            }
        }
        let mut anims = anims;
        for t in &mut anims {
            for x in [&mut t.translation, &mut t.scaling] {
                if let Some(x) = x {
                    n += typed(x, a, b, shift);
                }
            }
            if let Some(x) = &mut t.rotation {
                n += typed(x, a, b, shift);
            }
        }
        if !anims.is_empty() {
            self.set_texture_animations(&anims);
        }
        for at in &mut attachments {
            node(&mut at.node, &mut n);
            if let Some((bytes, k)) = copy_track_bytes(&at.rest, a, b, shift) {
                at.rest = bytes;
                n += k;
            }
        }
        if !attachments.is_empty() {
            self.set_attachments(&attachments);
        }
        for (head, body) in &mut cameras {
            let o = if matches!(*head >> 24, 1 | 2) { 128 } else { 116 };
            if body.len() > o
                && let Some((bytes, k)) = copy_track_bytes(&body[o..], a, b, shift)
            {
                body.truncate(o);
                body.extend(bytes);
                n += k;
            }
        }
        if !cameras.is_empty() {
            self.set_camera_bytes(&cameras);
        }
        n
    }

    /// Node `gone` taken out and every node after it one less: its item
    /// (of any chunk, the ones kept as bytes too) and pivot (and
    /// Reforged's bind pose, `BPOS`) taken out; what named it as a parent,
    /// or in a geoset's matrices or skin, names `heir` instead (`u32::MAX`:
    /// none); a geoset's matrix group naming one twice, once. A chunk of
    /// nodes left empty taken out.
    pub fn renumber_nodes(&mut self, gone: u32, heir: u32) {
        let heir = if heir != u32::MAX && heir > gone { heir - 1 } else { heir };
        let fix = |id: u32| {
            if id == u32::MAX {
                id
            } else if id == gone {
                heir
            } else if id > gone {
                id - 1
            } else {
                id
            }
        };
        fn node(n: &mut Node, fix: &dyn Fn(u32) -> u32) {
            n.object_id = fix(n.object_id);
            n.parent_id = fix(n.parent_id);
        }
        for c in &mut self.chunks {
            match c {
                Chunk::Bones(v) => {
                    v.retain(|b| b.node.object_id != gone);
                    v.iter_mut().for_each(|b| node(&mut b.node, &fix));
                }
                Chunk::Helpers(v) => {
                    v.retain(|n| n.object_id != gone);
                    v.iter_mut().for_each(|n| node(n, &fix));
                }
                Chunk::Lights(v) => {
                    v.retain(|l| l.node.object_id != gone);
                    v.iter_mut().for_each(|l| node(&mut l.node, &fix));
                }
                Chunk::Emitters2(v) => {
                    v.retain(|e| e.node.object_id != gone);
                    v.iter_mut().for_each(|e| node(&mut e.node, &fix));
                }
                Chunk::Ribbons(v) => {
                    v.retain(|r| r.node.object_id != gone);
                    v.iter_mut().for_each(|r| node(&mut r.node, &fix));
                }
                Chunk::Pivots(v) => {
                    if (gone as usize) < v.len() {
                        v.remove(gone as usize);
                    }
                }
                Chunk::Geosets(v) => {
                    for g in v {
                        // A group that named it: its heir once there (not with a
                        // skin: its bones are places in the matrices, kept).
                        let skinned = g.skin.is_some();
                        let mut at = 0usize;
                        let mut indices = Vec::new();
                        for size in g.matrix_groups.iter_mut() {
                            let old: Vec<u32> = g.matrix_indices.iter().skip(at).take(*size as usize).copied().collect();
                            let mut group: Vec<u32> = Vec::new();
                            let named = old.contains(&gone) && !skinned;
                            for id in old {
                                let id = fix(id);
                                if !named || !group.contains(&id) {
                                    group.push(id);
                                }
                            }
                            at += *size as usize;
                            *size = group.len() as u32;
                            indices.extend(group);
                        }
                        indices.extend(g.matrix_indices.iter().skip(at).map(|id| fix(*id)));
                        g.matrix_indices = indices;
                    }
                }
                Chunk::Other { tag, data } if tag == b"BPOS" => {
                    let count = data.get(..4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])) as usize;
                    if data.len() == 4 + count * 48 && (gone as usize) < count {
                        let at = 4 + gone as usize * 48;
                        data.drain(at..at + 48);
                        data[..4].copy_from_slice(&(count as u32 - 1).to_le_bytes());
                    }
                }
                Chunk::Other { tag, data } => {
                    let Some(items) = node_items(tag, data) else { continue };
                    let mut out = Vec::with_capacity(data.len());
                    for (start, end, n) in items {
                        let id = |at: usize| u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]);
                        if id(n + 84) == gone {
                            continue;
                        }
                        let mut item = data[start..end].to_vec();
                        let (o, p) = (n - start + 84, n - start + 88);
                        let (oid, pid) = (fix(id(n + 84)), fix(id(n + 88)));
                        item[o..o + 4].copy_from_slice(&oid.to_le_bytes());
                        item[p..p + 4].copy_from_slice(&pid.to_le_bytes());
                        out.extend(item);
                    }
                    *data = out;
                }
                _ => {}
            }
        }
        self.chunks.retain(|c| match c {
            Chunk::Bones(v) => !v.is_empty(),
            Chunk::Helpers(v) => !v.is_empty(),
            Chunk::Lights(v) => !v.is_empty(),
            Chunk::Emitters2(v) => !v.is_empty(),
            Chunk::Ribbons(v) => !v.is_empty(),
            Chunk::Other { tag, data } => !(data.is_empty() && matches!(tag, b"ATCH" | b"PREM" | b"CORN" | b"EVTS" | b"CLID")),
            _ => true,
        });
    }

    getter!(sequences, Sequences, Sequence);
    getter!(global_sequences, GlobalSequences, u32);
    getter!(materials, Materials, Material);
    getter!(textures, Textures, Texture);
    getter!(geosets, Geosets, Geoset);
    getter!(pivots, Pivots, [f32; 3]);
    getter!(geoset_animations, GeosetAnimations, GeosetAnimation);
    getter!(bones, Bones, Bone);
    getter!(helpers, Helpers, Node);
    getter!(emitters2, Emitters2, Emitter2);
    getter!(lights, Lights, Light);
    getter!(ribbons, Ribbons, Ribbon);

    /// Is geoset `index` shown at the start of the first sequence named
    /// `name` (any case; `Stand`), or of the first sequence without one?
    /// Hidden when an animation of it has alpha 0 there.
    pub fn shown(&self, index: usize, name: &str) -> bool {
        let seqs = self.sequences();
        let seq = seqs.iter().find(|s| s.name.text().eq_ignore_ascii_case(name)).or(seqs.first());
        let (start, end) = seq.map_or((0, 0), |s| (s.start, s.end));
        self.geoset_animations().iter().filter(|a| a.geoset_id as usize == index).all(|a| a.alpha_at(start, start, end) > 0.0)
    }

    /// The file's bytes.
    pub fn to_bytes(&self) -> BinResult<Vec<u8>> {
        let version = self.version();
        let mut w = Writer::new();
        w.bytes(&MAGIC);
        for chunk in &self.chunks {
            let mut body = Writer::new();
            let tag: [u8; 4] = match chunk {
                Chunk::Version(v) => {
                    body.u32(*v);
                    *b"VERS"
                }
                Chunk::Info(i) => {
                    body.bytes(&i.name.0);
                    body.bytes(&i.animation_file.0);
                    extent(&mut body, &i.extent);
                    body.u32(i.blend_time);
                    *b"MODL"
                }
                Chunk::Sequences(seqs) => {
                    for s in seqs {
                        body.bytes(&s.name.0);
                        body.u32(s.start);
                        body.u32(s.end);
                        body.f32(s.move_speed);
                        body.u32(s.flags);
                        body.f32(s.rarity);
                        body.u32(s.sync_point);
                        extent(&mut body, &s.extent);
                    }
                    *b"SEQS"
                }
                Chunk::GlobalSequences(g) => {
                    g.iter().for_each(|v| body.u32(*v));
                    *b"GLBS"
                }
                Chunk::Textures(t) => {
                    for t in t {
                        body.u32(t.replaceable_id);
                        body.bytes(&t.path.0);
                        body.u32(t.flags);
                    }
                    *b"TEXS"
                }
                Chunk::Pivots(p) => {
                    p.iter().flatten().for_each(|v| body.f32(*v));
                    *b"PIVT"
                }
                Chunk::Bones(b) => {
                    for b in b {
                        write_node(&b.node, &mut body);
                        body.u32(b.geoset_id);
                        body.u32(b.geoset_animation_id);
                    }
                    *b"BONE"
                }
                Chunk::Helpers(h) => {
                    h.iter().for_each(|n| write_node(n, &mut body));
                    *b"HELP"
                }
                Chunk::Emitters2(e) => {
                    e.iter().for_each(|e| write_emitter2(e, &mut body));
                    *b"PRE2"
                }
                Chunk::Ribbons(l) => {
                    l.iter().for_each(|l| write_ribbon(l, &mut body));
                    *b"RIBB"
                }
                Chunk::Lights(l) => {
                    l.iter().for_each(|l| write_light(l, &mut body, version));
                    *b"LITE"
                }
                Chunk::GeosetAnimations(g) => {
                    for a in g {
                        let mut aw = Writer::new();
                        aw.f32(a.alpha);
                        aw.u32(a.flags);
                        a.color.iter().for_each(|v| aw.f32(*v));
                        aw.u32(a.geoset_id);
                        aw.bytes(&a.tracks);
                        sized(&mut body, aw);
                    }
                    *b"GEOA"
                }
                Chunk::Materials(m) => {
                    for m in m {
                        let mut mw = Writer::new();
                        mw.i32(m.priority_plane);
                        mw.u32(m.flags);
                        if let Some(s) = &m.shader {
                            mw.bytes(&s.0);
                        }
                        mw.bytes(b"LAYS");
                        mw.u32(m.layers.len() as u32);
                        for l in &m.layers {
                            let mut lw = Writer::new();
                            lw.u32(l.filter_mode);
                            lw.u32(l.shading);
                            lw.u32(l.texture_id);
                            lw.u32(l.texture_animation_id);
                            lw.u32(l.coord_id);
                            lw.f32(l.alpha);
                            lw.bytes(&l.rest);
                            sized(&mut mw, lw);
                        }
                        sized(&mut body, mw);
                    }
                    *b"MTLS"
                }
                Chunk::Geosets(g) => {
                    for g in g {
                        sized(&mut body, geoset(g, version));
                    }
                    *b"GEOS"
                }
                Chunk::Other { tag, data } => {
                    body.bytes(data);
                    *tag
                }
            };
            w.bytes(&tag);
            w.u32(body.len() as u32);
            w.bytes(&body.into_bytes());
        }
        Ok(w.into_bytes())
    }
}

/// `inner`, after its size counting the size itself (an "inclusive"
/// size, as materials, layers and geosets have).
fn sized(w: &mut Writer, inner: Writer) {
    w.u32(inner.len() as u32 + 4);
    w.bytes(&inner.into_bytes());
}

fn extent(w: &mut Writer, e: &Extent) {
    w.f32(e.radius);
    e.min.iter().chain(&e.max).for_each(|v| w.f32(*v));
}

fn geoset(g: &Geoset, version: u32) -> Writer {
    let mut w = Writer::new();
    let tagged = |w: &mut Writer, tag: &[u8; 4], n: usize| {
        w.bytes(tag);
        w.u32(n as u32);
    };
    tagged(&mut w, b"VRTX", g.vertices.len());
    g.vertices.iter().flatten().for_each(|v| w.f32(*v));
    tagged(&mut w, b"NRMS", g.normals.len());
    g.normals.iter().flatten().for_each(|v| w.f32(*v));
    tagged(&mut w, b"PTYP", g.face_types.len());
    g.face_types.iter().for_each(|v| w.u32(*v));
    tagged(&mut w, b"PCNT", g.face_groups.len());
    g.face_groups.iter().for_each(|v| w.u32(*v));
    tagged(&mut w, b"PVTX", g.faces.len());
    g.faces.iter().for_each(|v| w.u16(*v));
    tagged(&mut w, b"GNDX", g.vertex_groups.len());
    w.bytes(&g.vertex_groups);
    tagged(&mut w, b"MTGC", g.matrix_groups.len());
    g.matrix_groups.iter().for_each(|v| w.u32(*v));
    tagged(&mut w, b"MATS", g.matrix_indices.len());
    g.matrix_indices.iter().for_each(|v| w.u32(*v));
    w.u32(g.material_id);
    w.u32(g.selection_group);
    w.u32(g.selection_flags);
    if version > 800
        && let Some((lod, name)) = &g.lod
    {
        w.u32(*lod);
        w.bytes(&name.0);
    }
    extent(&mut w, &g.extent);
    w.u32(g.sequence_extents.len() as u32);
    g.sequence_extents.iter().for_each(|e| extent(&mut w, e));
    if let Some(t) = &g.tangents {
        tagged(&mut w, b"TANG", t.len());
        t.iter().flatten().for_each(|v| w.f32(*v));
    }
    if let Some(s) = &g.skin {
        tagged(&mut w, b"SKIN", s.len() / if version >= 1400 { 2 } else { 1 });
        w.bytes(s);
    }
    tagged(&mut w, b"UVAS", g.uv_sets.len());
    for set in &g.uv_sets {
        tagged(&mut w, b"UVBS", set.len());
        set.iter().flatten().for_each(|v| w.f32(*v));
    }
    w
}

/// A model's file: binary (`MDLX` first), else its text form (MDL,
/// [`mdl`]).
pub fn parse_file(bytes: &[u8]) -> Result<Model, String> {
    if bytes.starts_with(&MAGIC) {
        parse(bytes).map_err(|e| e.to_string())
    } else {
        mdl::parse(bytes).map_err(|e| format!("MDL: {e}"))
    }
}

/// Reads a model.
pub fn parse(bytes: &[u8]) -> BinResult<Model> {
    let mut r = Reader::new(bytes);
    if r.array::<4>()? != MAGIC {
        return Err(BinError::new(0, "not a model: it doesn't start with MDLX"));
    }
    let mut chunks = Vec::new();
    let mut version = 800;
    while !r.is_empty() {
        let at = r.pos();
        let tag = r.array::<4>()?;
        let size = r.u32()? as usize;
        let data = r.bytes(size).map_err(|_| BinError::new(at, format!("chunk {} of {size} bytes runs past the end", show(&tag))))?;
        let mut c = Reader::new(data);
        let fail = |e: BinError| BinError::new(at + 8 + e.offset, format!("{}: {}", show(&tag), e.message));
        let chunk = match &tag {
            b"VERS" => {
                version = c.u32().map_err(fail)?;
                Chunk::Version(version)
            }
            b"MODL" => Chunk::Info(info(&mut c).map_err(fail)?),
            b"SEQS" => Chunk::Sequences(items(&mut c, 132, sequence).map_err(fail)?),
            b"GLBS" => Chunk::GlobalSequences(items(&mut c, 4, |r| r.u32()).map_err(fail)?),
            b"TEXS" => Chunk::Textures(items(&mut c, 268, texture).map_err(fail)?),
            b"PIVT" => Chunk::Pivots(items(&mut c, 12, vec3).map_err(fail)?),
            b"BONE" => Chunk::Bones(
                (|| {
                    let mut out = Vec::new();
                    while !c.is_empty() {
                        out.push(Bone { node: read_node(&mut c)?, geoset_id: c.u32()?, geoset_animation_id: c.u32()? });
                    }
                    Ok(out)
                })()
                .map_err(fail)?,
            ),
            b"HELP" => Chunk::Helpers(
                (|| {
                    let mut out = Vec::new();
                    while !c.is_empty() {
                        out.push(read_node(&mut c)?);
                    }
                    Ok(out)
                })()
                .map_err(fail)?,
            ),
            b"RIBB" => Chunk::Ribbons(
                (|| {
                    let mut out = Vec::new();
                    while !c.is_empty() {
                        out.push(read_ribbon(&mut c)?);
                    }
                    Ok(out)
                })()
                .map_err(fail)?,
            ),
            b"LITE" => Chunk::Lights(
                (|| {
                    let mut out = Vec::new();
                    while !c.is_empty() {
                        out.push(read_light(&mut c, version)?);
                    }
                    Ok(out)
                })()
                .map_err(fail)?,
            ),
            b"PRE2" => Chunk::Emitters2(
                (|| {
                    let mut out = Vec::new();
                    while !c.is_empty() {
                        out.push(read_emitter2(&mut c)?);
                    }
                    Ok(out)
                })()
                .map_err(fail)?,
            ),
            b"GEOA" => Chunk::GeosetAnimations(
                inclusive(&mut c, |r| {
                    Ok(GeosetAnimation { alpha: r.f32()?, flags: r.u32()?, color: vec3(r)?, geoset_id: r.u32()?, tracks: r.rest().to_vec() })
                })
                .map_err(fail)?,
            ),
            b"MTLS" => Chunk::Materials(inclusive(&mut c, |r| material(r, version)).map_err(fail)?),
            b"GEOS" => Chunk::Geosets(inclusive(&mut c, |r| read_geoset(r, version)).map_err(fail)?),
            _ => Chunk::Other { tag, data: data.to_vec() },
        };
        chunks.push(chunk);
    }
    Ok(Model { chunks })
}

fn show(tag: &[u8; 4]) -> String {
    String::from_utf8_lossy(tag).into_owned()
}

fn fixed(r: &mut Reader, n: usize) -> BinResult<Fixed> {
    Ok(Fixed(r.bytes(n)?.to_vec()))
}

fn vec3(r: &mut Reader) -> BinResult<[f32; 3]> {
    Ok([r.f32()?, r.f32()?, r.f32()?])
}

fn read_extent(r: &mut Reader) -> BinResult<Extent> {
    Ok(Extent { radius: r.f32()?, min: vec3(r)?, max: vec3(r)? })
}

fn info(r: &mut Reader) -> BinResult<Info> {
    Ok(Info { name: fixed(r, 80)?, animation_file: fixed(r, 260)?, extent: read_extent(r)?, blend_time: r.u32()? })
}

fn sequence(r: &mut Reader) -> BinResult<Sequence> {
    Ok(Sequence {
        name: fixed(r, 80)?,
        start: r.u32()?,
        end: r.u32()?,
        move_speed: r.f32()?,
        flags: r.u32()?,
        rarity: r.f32()?,
        sync_point: r.u32()?,
        extent: read_extent(r)?,
    })
}

fn texture(r: &mut Reader) -> BinResult<Texture> {
    Ok(Texture { replaceable_id: r.u32()?, path: fixed(r, 260)?, flags: r.u32()? })
}

/// Items of `size` bytes filling the chunk.
fn items<T>(r: &mut Reader, size: usize, item: impl Fn(&mut Reader) -> BinResult<T>) -> BinResult<Vec<T>> {
    if !r.remaining().is_multiple_of(size) {
        return Err(r.error(format!("{} bytes, not items of {size}", r.remaining())));
    }
    let mut out = Vec::new();
    while !r.is_empty() {
        out.push(item(r)?);
    }
    Ok(out)
}

/// Items each after its inclusive size, filling the chunk; each read
/// from its own bytes.
fn inclusive<T>(r: &mut Reader, item: impl Fn(&mut Reader) -> BinResult<T>) -> BinResult<Vec<T>> {
    let mut out = Vec::new();
    while !r.is_empty() {
        let at = r.pos();
        let size = r.u32()? as usize;
        if size < 4 {
            return Err(BinError::new(at, format!("an item of {size} bytes")));
        }
        let body = r.bytes(size - 4)?;
        let mut ir = Reader::new(body);
        let value = item(&mut ir).map_err(|e| BinError::new(at + 4 + e.offset, e.message))?;
        if !ir.is_empty() {
            return Err(BinError::new(at + 4 + ir.pos(), format!("{} bytes left in an item", ir.remaining())));
        }
        out.push(value);
    }
    Ok(out)
}

fn material(r: &mut Reader, version: u32) -> BinResult<Material> {
    let priority_plane = r.i32()?;
    let flags = r.u32()?;
    let shader = if version == 900 || version == 1000 { Some(fixed(r, 80)?) } else { None };
    if &r.array::<4>()? != b"LAYS" {
        return Err(r.error("LAYS expected"));
    }
    let count = r.u32()? as usize;
    let mut layers = Vec::new();
    for _ in 0..count {
        let at = r.pos();
        let size = r.u32()? as usize;
        if size < 28 {
            return Err(BinError::new(at, format!("a layer of {size} bytes")));
        }
        let mut l = Reader::new(r.bytes(size - 4)?);
        layers.push(Layer {
            filter_mode: l.u32()?,
            shading: l.u32()?,
            texture_id: l.u32()?,
            texture_animation_id: l.u32()?,
            coord_id: l.u32()?,
            alpha: l.f32()?,
            rest: l.rest().to_vec(),
        });
    }
    Ok(Material { priority_plane, flags, shader, layers })
}

fn tag(r: &mut Reader, expected: &[u8; 4]) -> BinResult<usize> {
    let at = r.pos();
    let got = r.array::<4>()?;
    if &got != expected {
        return Err(BinError::new(at, format!("{} expected, {} found", show(expected), show(&got))));
    }
    Ok(r.u32()? as usize)
}

fn many<T>(r: &mut Reader, n: usize, size: usize, item: impl Fn(&mut Reader) -> BinResult<T>) -> BinResult<Vec<T>> {
    if r.remaining() < n.saturating_mul(size) {
        return Err(r.error(format!("{n} items of {size} bytes don't fit")));
    }
    (0..n).map(|_| item(r)).collect()
}

fn read_geoset(r: &mut Reader, version: u32) -> BinResult<Geoset> {
    let n = tag(r, b"VRTX")?;
    let vertices = many(r, n, 12, vec3)?;
    let n = tag(r, b"NRMS")?;
    let normals = many(r, n, 12, vec3)?;
    let n = tag(r, b"PTYP")?;
    let face_types = many(r, n, 4, |r| r.u32())?;
    let n = tag(r, b"PCNT")?;
    let face_groups = many(r, n, 4, |r| r.u32())?;
    let n = tag(r, b"PVTX")?;
    let faces = many(r, n, 2, |r| r.u16())?;
    let n = tag(r, b"GNDX")?;
    let vertex_groups = r.bytes(n)?.to_vec();
    let n = tag(r, b"MTGC")?;
    let matrix_groups = many(r, n, 4, |r| r.u32())?;
    let n = tag(r, b"MATS")?;
    let matrix_indices = many(r, n, 4, |r| r.u32())?;
    let material_id = r.u32()?;
    let selection_group = r.u32()?;
    let selection_flags = r.u32()?;
    let lod = if version > 800 { Some((r.u32()?, fixed(r, 80)?)) } else { None };
    let extent = read_extent(r)?;
    let n = r.u32()? as usize;
    let sequence_extents = many(r, n, 28, read_extent)?;
    let mut next = r.array::<4>()?;
    let mut tangents = None;
    let mut skin = None;
    if &next == b"TANG" {
        let n = r.u32()? as usize;
        tangents = Some(many(r, n, 16, |r| Ok([r.f32()?, r.f32()?, r.f32()?, r.f32()?]))?);
        next = r.array::<4>()?;
    }
    if &next == b"SKIN" {
        // Entries: a byte each, two from 1400.
        let n = r.u32()? as usize * if version >= 1400 { 2 } else { 1 };
        skin = Some(r.bytes(n)?.to_vec());
        next = r.array::<4>()?;
    }
    if &next != b"UVAS" {
        return Err(r.error(format!("UVAS expected, {} found", show(&next))));
    }
    let sets = r.u32()? as usize;
    let mut uv_sets = Vec::new();
    for _ in 0..sets {
        let n = tag(r, b"UVBS")?;
        uv_sets.push(many(r, n, 8, |r| Ok([r.f32()?, r.f32()?]))?);
    }
    Ok(Geoset {
        vertices,
        normals,
        face_types,
        face_groups,
        faces,
        vertex_groups,
        matrix_groups,
        matrix_indices,
        material_id,
        selection_group,
        selection_flags,
        lod,
        extent,
        sequence_extents,
        tangents,
        skin,
        uv_sets,
    })
}

#[cfg(test)]
#[path = "lib.test.rs"]
mod tests;
