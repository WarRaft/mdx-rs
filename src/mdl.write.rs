//! A model as its text form, MDL ([`to_mdl`]): every chunk the reader
//! knows, every field written (a static value always, its track too when
//! there is one), so that [`super::to_mdx`] of the text gives back the
//! file's bytes. A static colour is written the other way round from the
//! file's (see the module docs).

use crate::{Model, show};
use parser_rs::bin::Reader;

/// The text form of `model`. Fails on a chunk the text has no form for,
/// or a name with a `"` in it.
pub fn to_mdl(model: &Model) -> Result<String, String> {
    let bytes = model.to_bytes().map_err(|e| e.to_string())?;
    write(model.version(), &bytes).map_err(|(message, _)| message)
}

/// Where in `bytes`, the file `model` was read from, its text form stops
/// being written: the byte the writer stopped at, when [`to_mdl`] fails
/// and the file's own bytes fail the same way (a viewer marks what was
/// read before it).
pub fn stops_at(model: &Model, bytes: &[u8]) -> Option<usize> {
    write(model.version(), bytes).err().map(|(_, at)| at)
}

/// `bytes` (a binary model) written as MDL; the error with the byte it
/// was found at.
fn write(version: u32, bytes: &[u8]) -> Result<String, (String, usize)> {
    let mut r = Reader::new(bytes);
    let fail = |e: parser_rs::bin::BinError| (e.message, e.offset);
    r.bytes(4).map_err(fail)?;
    let mut w = W { out: String::new(), version };
    let mut chunks = Vec::new();
    while !r.is_empty() {
        let tag = r.array::<4>().map_err(fail)?;
        let size = r.u32().map_err(fail)? as usize;
        let at = r.pos();
        chunks.push((tag, at, r.bytes(size).map_err(fail)?));
    }
    for (tag, at, data) in chunks {
        // A chunk with nothing in it (no section says one): said, kept.
        if data.is_empty() && tag != *b"VERS" && tag.iter().all(u8::is_ascii_alphanumeric) {
            let before = w.out.len();
            let mut c = Reader::new(data);
            if w.chunk(&tag, &mut c).is_err() || w.out.len() == before {
                w.out.truncate(before);
                w.line(0, &format!("EmptyChunk \"{}\",", show(&tag)));
            }
            continue;
        }
        // A chunk no section is for (a tool's: Edemium's CrusaderSword.mdx
        // has `MDVI`; the game skips one, 0x6F78EFDE): its bytes, in its
        // place.
        if !super::KNOWN.contains(&&tag) && tag.iter().all(u8::is_ascii_alphanumeric) {
            w.line(0, &format!("Chunk \"{}\" {{", show(&tag)));
            for line in data.chunks(32) {
                w.line(1, &format!("\"{}\",", line.iter().map(|b| format!("{b:02X}")).collect::<String>()));
            }
            w.line(0, "}");
            continue;
        }
        let mut c = Reader::new(data);
        w.chunk(&tag, &mut c).map_err(|e| match e.split_once(AT) {
            // A byte the error names, in the chunk: in the file.
            Some((message, k)) => (format!("{}: {message}", show(&tag)), at + k.parse::<usize>().unwrap_or(c.pos())),
            None => (format!("{}: {e}", show(&tag)), at + c.pos()),
        })?;
        if !c.is_empty() {
            return Err((format!("{}: {} bytes left over", show(&tag), c.remaining()), at + c.pos()));
        }
    }
    Ok(w.out)
}

type R<T> = Result<T, String>;

/// An error's tail naming the byte it was found at, in its chunk (taken
/// off by `write`, which gives the byte in the file).
const AT: &str = "\u{0}at:";

fn b<T>(r: parser_rs::bin::BinResult<T>) -> R<T> {
    r.map_err(|e| e.to_string())
}

/// A number as the shortest text that reads back as the same `f32`.
fn f(v: f32) -> String {
    format!("{v}")
}

fn vec(v: &[f32]) -> String {
    format!("{{ {} }}", v.iter().map(|x| f(*x)).collect::<Vec<_>>().join(", "))
}

#[derive(Clone, Copy)]
enum Kind {
    Float,
    Int,
    Vec3,
    Vec4,
}

/// A node's flags the text says by a word (a node's kind's bit is its
/// section's).
const NODE_FLAGS: [(u32, &str); 11] = [
    (0x8, "Billboarded"),
    (0x10, "BillboardedLockX"),
    (0x20, "BillboardedLockY"),
    (0x40, "BillboardedLockZ"),
    (0x80, "CameraAnchored"),
    (0x8000, "Unshaded"),
    (0x10000, "SortPrimsFarZ"),
    (0x20000, "LineEmitter"),
    (0x40000, "Unfogged"),
    (0x80000, "ModelSpace"),
    (0x100000, "XYQuad"),
];

struct W {
    out: String,
    version: u32,
}

/// A node as the file has it.
struct Node {
    name: String,
    id: u32,
    parent: u32,
    flags: u32,
    tracks: Vec<([u8; 4], Vec<u8>)>,
}

fn fixed(r: &mut Reader, n: usize) -> R<String> {
    let start = r.pos();
    let bytes = b(r.bytes(n))?;
    let end = bytes.iter().position(|&c| c == 0).unwrap_or(n);
    let s = String::from_utf8_lossy(&bytes[..end]).into_owned();
    if s.contains('"') {
        return Err(format!("{s:?}: a name with '\"'{AT}{start}"));
    }
    // What's left after its end (a name written over a longer one: the old
    // one's rest, or a mark): kept, as `"name" + "\0{252}PDR"` (callers
    // put the result in quotes).
    if let Some(last) = bytes.iter().rposition(|&c| c != 0).filter(|&l| l > end) {
        return Ok(format!("{s}\" + \"{}", crate::mdl::tail_text(&bytes[end..=last])));
    }
    Ok(s)
}

/// Is `tag` next (read no further)?
fn next_is(r: &mut Reader, tag: &[u8; 4]) -> bool {
    let rest = r.rest();
    let yes = rest.starts_with(tag);
    *r = Reader::new(rest);
    yes
}

/// A track's bytes after its tag: count, interpolation, global
/// sequence, keys.
fn track_bytes<'a>(r: &mut Reader<'a>, kind: Kind) -> R<&'a [u8]> {
    let rest = r.rest();
    let mut t = Reader::new(rest);
    let count = b(t.u32())? as usize;
    let interp = b(t.u32())?;
    b(t.i32())?;
    let size = match kind {
        Kind::Float | Kind::Int => 4,
        Kind::Vec3 => 12,
        Kind::Vec4 => 16,
    };
    let key = 4 + size * if interp > 1 { 3 } else { 1 };
    let len = 12 + count * key;
    if rest.len() < len {
        return Err("a track runs past its end".into());
    }
    // `rest` took the reader to the end: back to after the track.
    *r = Reader::new(&rest[len..]);
    Ok(&rest[..len])
}

impl W {
    fn line(&mut self, depth: usize, text: &str) {
        for _ in 0..depth {
            self.out.push('\t');
        }
        self.out += text;
        self.out.push('\n');
    }

    /// A track's text: `name n { Interp, GlobalSeqId g, frame: value ... }`.
    fn track(&mut self, depth: usize, name: &str, kind: Kind, bytes: &[u8]) -> R<()> {
        let mut t = Reader::new(bytes);
        let count = b(t.u32())?;
        let interp = b(t.u32())?;
        let global = b(t.i32())?;
        let word = ["DontInterp", "Linear", "Hermite", "Bezier"].get(interp as usize).ok_or(format!("{name}: interpolation {interp}"))?;
        self.line(depth, &format!("{name} {count} {{"));
        self.line(depth + 1, &format!("{word},"));
        if global != -1 {
            self.line(depth + 1, &format!("GlobalSeqId {global},"));
        }
        let value = |t: &mut Reader| -> R<String> {
            Ok(match kind {
                Kind::Float => f(b(t.f32())?),
                Kind::Int => b(t.u32())?.to_string(),
                Kind::Vec3 => vec(&[b(t.f32())?, b(t.f32())?, b(t.f32())?]),
                Kind::Vec4 => vec(&[b(t.f32())?, b(t.f32())?, b(t.f32())?, b(t.f32())?]),
            })
        };
        for _ in 0..count {
            let frame = b(t.i32())?;
            let v = value(&mut t)?;
            self.line(depth + 1, &format!("{frame}: {v},"));
            if interp > 1 {
                let (a, c) = (value(&mut t)?, value(&mut t)?);
                self.line(depth + 2, &format!("InTan {a},"));
                self.line(depth + 2, &format!("OutTan {c},"));
            }
        }
        self.line(depth, "}");
        Ok(())
    }

    /// Tracks after a thing's fields, to its end: each tag read, its
    /// kind as `kinds` says.
    fn tracks(r: &mut Reader, kinds: &[(&[u8; 4], Kind)]) -> R<Vec<([u8; 4], Vec<u8>)>> {
        let mut out = Vec::new();
        while !r.is_empty() {
            let tag = b(r.array::<4>())?;
            let kind = kinds.iter().find(|(t, _)| **t == tag).map(|(_, k)| *k).ok_or(format!("a track {} unknown here", show(&tag)))?;
            out.push((tag, track_bytes(r, kind)?.to_vec()));
        }
        Ok(out)
    }

    fn node(r: &mut Reader) -> R<Node> {
        let size = b(r.u32())? as usize;
        let mut n = Reader::new(b(r.bytes(size.checked_sub(4).ok_or("a node's size")?))?);
        let name = fixed(&mut n, 80)?;
        let (id, parent, flags) = (b(n.u32())?, b(n.u32())?, b(n.u32())?);
        let tracks = Self::tracks(&mut n, &[(b"KGTR", Kind::Vec3), (b"KGRT", Kind::Vec4), (b"KGSC", Kind::Vec3)])?;
        Ok(Node { name, id, parent, flags, tracks })
    }

    /// A node's fields: its id, parent, flags (but `kind`'s), tracks.
    fn node_fields(&mut self, n: &Node, kind: u32) -> R<()> {
        self.line(1, &format!("ObjectId {},", n.id));
        if n.parent != u32::MAX {
            self.line(1, &format!("Parent {},", n.parent as i32));
        }
        let mut left = n.flags & !kind;
        let inherit: Vec<&str> = [(1, "Translation"), (2, "Rotation"), (4, "Scaling")].iter().filter(|(bit, _)| left & bit != 0).map(|(_, w)| *w).collect();
        left &= !7;
        if !inherit.is_empty() {
            self.line(1, &format!("DontInherit {{ {} }},", inherit.join(", ")));
        }
        for (bit, word) in NODE_FLAGS {
            if left & bit != 0 {
                self.line(1, &format!("{word},"));
                left &= !bit;
            }
        }
        // Bits no word says (a helper flagged a bone, as some models'
        // are, which the game reads): as they are.
        if left != 0 {
            self.line(1, &format!("NodeFlags {left},"));
        }
        // Its kind's bit not set (its section sets it): said, kept so.
        if n.flags & kind != kind {
            self.line(1, &format!("NodeFlagsUnset {},", kind & !n.flags));
        }
        for (tag, bytes) in &n.tracks {
            let (name, kind) = match tag {
                b"KGTR" => ("Translation", Kind::Vec3),
                b"KGRT" => ("Rotation", Kind::Vec4),
                _ => ("Scaling", Kind::Vec3),
            };
            self.track(1, name, kind, bytes)?;
        }
        Ok(())
    }

    fn extent(&mut self, depth: usize, r: &mut Reader) -> R<()> {
        let radius = b(r.f32())?;
        let min = [b(r.f32())?, b(r.f32())?, b(r.f32())?];
        let max = [b(r.f32())?, b(r.f32())?, b(r.f32())?];
        self.line(depth, &format!("MinimumExtent {},", vec(&min)));
        self.line(depth, &format!("MaximumExtent {},", vec(&max)));
        self.line(depth, &format!("BoundsRadius {},", f(radius)));
        Ok(())
    }

    /// A static value (its track, if any, comes with the rest:
    /// [`ordered`](Self::ordered)).
    fn animated(&mut self, depth: usize, name: &str, value: String, _tracks: &[([u8; 4], Vec<u8>)], _tag: &[u8; 4], _kind: Kind) -> R<()> {
        self.line(depth, &format!("static {name} {value},"));
        Ok(())
    }

    /// The tracks `names` names, in the file's order.
    fn ordered(&mut self, depth: usize, tracks: &[([u8; 4], Vec<u8>)], names: &[(&[u8; 4], &str, Kind)]) -> R<()> {
        for (tag, bytes) in tracks {
            if let Some((_, name, kind)) = names.iter().find(|(t, _, _)| *t == tag) {
                self.track(depth, name, *kind, bytes)?;
            }
        }
        Ok(())
    }

    /// Items each after its size counting itself.
    fn inclusive<'a>(r: &mut Reader<'a>) -> R<Vec<Reader<'a>>> {
        let mut out = Vec::new();
        while !r.is_empty() {
            let size = b(r.u32())? as usize;
            out.push(Reader::new(b(r.bytes(size.checked_sub(4).ok_or("a size under 4")?))?));
        }
        Ok(out)
    }

    fn chunk(&mut self, tag: &[u8; 4], r: &mut Reader) -> R<()> {
        let v = self.version;
        match tag {
            b"VERS" => {
                self.line(0, "Version {");
                self.line(1, &format!("FormatVersion {},", b(r.u32())?));
                self.line(0, "}");
            }
            b"MODL" => {
                let name = fixed(r, 80)?;
                let file = fixed(r, 260)?;
                self.line(0, &format!("Model \"{name}\" {{"));
                if !file.is_empty() {
                    self.line(1, &format!("AnimationFile \"{file}\","));
                }
                self.extent(1, r)?;
                self.line(1, &format!("BlendTime {},", b(r.u32())?));
                self.line(0, "}");
            }
            b"SEQS" => {
                self.line(0, &format!("Sequences {} {{", r.remaining() / 132));
                while !r.is_empty() {
                    let name = fixed(r, 80)?;
                    let (start, end, speed, flags, rarity, sync) = (b(r.u32())?, b(r.u32())?, b(r.f32())?, b(r.u32())?, b(r.f32())?, b(r.u32())?);
                    if flags > 1 {
                        return Err(format!("{name:?}: flags {flags}"));
                    }
                    self.line(1, &format!("Anim \"{name}\" {{"));
                    self.line(2, &format!("Interval {{ {start}, {end} }},"));
                    if flags == 1 {
                        self.line(2, "NonLooping,");
                    }
                    self.line(2, &format!("MoveSpeed {},", f(speed)));
                    self.line(2, &format!("Rarity {},", f(rarity)));
                    self.line(2, &format!("SyncPoint {sync},"));
                    self.extent(2, r)?;
                    self.line(1, "}");
                }
                self.line(0, "}");
            }
            b"GLBS" => {
                self.line(0, &format!("GlobalSequences {} {{", r.remaining() / 4));
                while !r.is_empty() {
                    self.line(1, &format!("Duration {},", b(r.u32())?));
                }
                self.line(0, "}");
            }
            b"TEXS" => {
                self.line(0, &format!("Textures {} {{", r.remaining() / 268));
                while !r.is_empty() {
                    let id = b(r.u32())?;
                    let path = fixed(r, 260)?;
                    let flags = b(r.u32())?;
                    if flags > 3 {
                        return Err(format!("{path:?}: flags {flags}"));
                    }
                    self.line(1, "Bitmap {");
                    self.line(2, &format!("Image \"{path}\","));
                    if id != 0 {
                        self.line(2, &format!("ReplaceableId {id},"));
                    }
                    if flags & 1 != 0 {
                        self.line(2, "WrapWidth,");
                    }
                    if flags & 2 != 0 {
                        self.line(2, "WrapHeight,");
                    }
                    self.line(1, "}");
                }
                self.line(0, "}");
            }
            b"MTLS" => self.materials(r)?,
            b"TXAN" => {
                let items = Self::inclusive(r)?;
                self.line(0, &format!("TextureAnims {} {{", items.len()));
                for mut t in items {
                    let tracks = Self::tracks(&mut t, &[(b"KTAT", Kind::Vec3), (b"KTAR", Kind::Vec4), (b"KTAS", Kind::Vec3)])?;
                    self.line(1, "TVertexAnim {");
                    for (tag, bytes) in &tracks {
                        let (name, kind) = match tag {
                            b"KTAT" => ("Translation", Kind::Vec3),
                            b"KTAR" => ("Rotation", Kind::Vec4),
                            _ => ("Scaling", Kind::Vec3),
                        };
                        self.track(2, name, kind, bytes)?;
                    }
                    self.line(1, "}");
                }
                self.line(0, "}");
            }
            b"GEOS" => {
                for mut g in Self::inclusive(r)? {
                    self.geoset(&mut g)?;
                }
            }
            b"GEOA" => {
                for mut a in Self::inclusive(r)? {
                    let (alpha, flags) = (b(a.f32())?, b(a.u32())?);
                    let color = [b(a.f32())?, b(a.f32())?, b(a.f32())?];
                    let id = b(a.u32())?;
                    let tracks = Self::tracks(&mut a, &[(b"KGAO", Kind::Float), (b"KGAC", Kind::Vec3)])?;
                    self.line(0, "GeosetAnim {");
                    if flags & 1 != 0 {
                        self.line(1, "DropShadow,");
                    }
                    self.animated(1, "Alpha", f(alpha), &tracks, b"KGAO", Kind::Float)?;
                    let colored = flags & 2 != 0 || color != [1.0; 3] || tracks.iter().any(|(t, _)| t == b"KGAC");
                    if colored {
                        self.animated(1, "Color", vec(&[color[2], color[1], color[0]]), &tracks, b"KGAC", Kind::Vec3)?;
                    }
                    // Bits the words don't say (or a colour without its own): as they are.
                    if flags != (flags & 1) | if colored { 2 } else { 0 } {
                        self.line(1, &format!("GeosetAnimFlags {flags},"));
                    }
                    self.line(1, &format!("GeosetId {},", if id == u32::MAX { "None".to_string() } else { id.to_string() }));
                    self.ordered(1, &tracks, &[(b"KGAO", "Alpha", Kind::Float), (b"KGAC", "Color", Kind::Vec3)])?;
                    self.line(0, "}");
                }
            }
            b"BONE" => {
                while !r.is_empty() {
                    let n = Self::node(r)?;
                    let (geoset, anim) = (b(r.u32())?, b(r.u32())?);
                    self.line(0, &format!("Bone \"{}\" {{", n.name));
                    self.node_fields(&n, 0x100)?;
                    let g = match geoset {
                        u32::MAX => "None".to_string(),
                        x if x == u32::MAX - 1 => "Multiple".to_string(),
                        x => x.to_string(),
                    };
                    self.line(1, &format!("GeosetId {g},"));
                    self.line(1, &format!("GeosetAnimId {},", if anim == u32::MAX { "None".to_string() } else { anim.to_string() }));
                    self.line(0, "}");
                }
            }
            b"HELP" => {
                while !r.is_empty() {
                    let n = Self::node(r)?;
                    self.line(0, &format!("Helper \"{}\" {{", n.name));
                    self.node_fields(&n, 0)?;
                    self.line(0, "}");
                }
            }
            b"LITE" => {
                for mut l in Self::inclusive(r)? {
                    let n = Self::node(&mut l)?;
                    let kind = b(l.u32())?;
                    let shadows = if v >= 1300 { b(l.u32())? } else { 0 };
                    let (start, end) = (b(l.f32())?, b(l.f32())?);
                    let color = [b(l.f32())?, b(l.f32())?, b(l.f32())?];
                    let intensity = b(l.f32())?;
                    let ambient = [b(l.f32())?, b(l.f32())?, b(l.f32())?];
                    let amb_intensity = b(l.f32())?;
                    let shadow_intensity = if v >= 1200 { Some(b(l.f32())?) } else { None };
                    let casting = if v >= 1300 { Some((b(l.f32())?, b(l.f32())?)) } else { None };
                    let falloff = if v >= 1600 { Some((b(l.f32())?, b(l.f32())?, b(l.f32())?)) } else { None };
                    let tracks = Self::tracks(
                        &mut l,
                        &[
                            (b"KLAS", Kind::Float),
                            (b"KLAE", Kind::Float),
                            (b"KLAC", Kind::Vec3),
                            (b"KLAI", Kind::Float),
                            (b"KLBI", Kind::Float),
                            (b"KLBC", Kind::Vec3),
                            (b"KLAV", Kind::Float),
                            (b"KLSS", Kind::Float),
                            (b"KLSE", Kind::Float),
                            (b"KLQF", Kind::Float),
                            (b"KLLF", Kind::Float),
                            (b"KLDA", Kind::Float),
                        ],
                    )?;
                    self.line(0, &format!("Light \"{}\" {{", n.name));
                    self.node_fields(&n, 0x200)?;
                    // A kind without a name (a tool's: Edemium's
                    // LaserStrike.mdx has 512, the light node's flag; the
                    // game keeps any, 0x6F7A15CD): its number.
                    match ["Omnidirectional", "Directional", "Ambient"].get(kind as usize) {
                        Some(word) => self.line(1, &format!("{word},")),
                        None => self.line(1, &format!("LightType {kind},")),
                    }
                    if shadows == 1 {
                        self.line(1, "ShadowCasting,");
                    } else if shadows != 0 {
                        return Err(format!("a light's shadows {shadows}"));
                    }
                    self.animated(1, "AttenuationStart", f(start), &tracks, b"KLAS", Kind::Float)?;
                    self.animated(1, "AttenuationEnd", f(end), &tracks, b"KLAE", Kind::Float)?;
                    self.animated(1, "Color", vec(&[color[2], color[1], color[0]]), &tracks, b"KLAC", Kind::Vec3)?;
                    self.animated(1, "Intensity", f(intensity), &tracks, b"KLAI", Kind::Float)?;
                    self.animated(1, "AmbColor", vec(&[ambient[2], ambient[1], ambient[0]]), &tracks, b"KLBC", Kind::Vec3)?;
                    self.animated(1, "AmbIntensity", f(amb_intensity), &tracks, b"KLBI", Kind::Float)?;
                    if let Some(s) = shadow_intensity {
                        self.line(1, &format!("ShadowIntensity {},", f(s)));
                    }
                    if let Some((s, e)) = casting {
                        self.animated(1, "ShadowCastingStart", f(s), &tracks, b"KLSS", Kind::Float)?;
                        self.animated(1, "ShadowCastingEnd", f(e), &tracks, b"KLSE", Kind::Float)?;
                    }
                    if let Some((q, li, d)) = falloff {
                        self.animated(1, "QuadraticFalloff", f(q), &tracks, b"KLQF", Kind::Float)?;
                        self.animated(1, "LinearFalloff", f(li), &tracks, b"KLLF", Kind::Float)?;
                        self.animated(1, "Damping", f(d), &tracks, b"KLDA", Kind::Float)?;
                    }
                    self.ordered(
                        1,
                        &tracks,
                        &[
                            (b"KLAS", "AttenuationStart", Kind::Float),
                            (b"KLAE", "AttenuationEnd", Kind::Float),
                            (b"KLAC", "Color", Kind::Vec3),
                            (b"KLAI", "Intensity", Kind::Float),
                            (b"KLBI", "AmbIntensity", Kind::Float),
                            (b"KLBC", "AmbColor", Kind::Vec3),
                            (b"KLAV", "Visibility", Kind::Float),
                            (b"KLSS", "ShadowCastingStart", Kind::Float),
                            (b"KLSE", "ShadowCastingEnd", Kind::Float),
                            (b"KLQF", "QuadraticFalloff", Kind::Float),
                            (b"KLLF", "LinearFalloff", Kind::Float),
                            (b"KLDA", "Damping", Kind::Float),
                        ],
                    )?;
                    self.line(0, "}");
                }
            }
            b"ATCH" => {
                for mut a in Self::inclusive(r)? {
                    let n = Self::node(&mut a)?;
                    let path = fixed(&mut a, 256)?;
                    let (reserved, id) = (b(a.u32())?, b(a.u32())?);
                    if reserved != 0 {
                        return Err(format!("{:?}: an attachment's reserved {reserved}", n.name));
                    }
                    let tracks = Self::tracks(&mut a, &[(b"KATV", Kind::Float)])?;
                    self.line(0, &format!("Attachment \"{}\" {{", n.name));
                    self.node_fields(&n, 0x800)?;
                    self.line(1, &format!("AttachmentID {id},"));
                    if !path.is_empty() {
                        self.line(1, &format!("Path \"{path}\","));
                    }
                    self.ordered(1, &tracks, &[(b"KATV", "Visibility", Kind::Float)])?;
                    self.line(0, "}");
                }
            }
            b"PIVT" => {
                self.line(0, &format!("PivotPoints {} {{", r.remaining() / 12));
                while !r.is_empty() {
                    let p = [b(r.f32())?, b(r.f32())?, b(r.f32())?];
                    self.line(1, &format!("{},", vec(&p)));
                }
                self.line(0, "}");
            }
            b"PREM" => {
                for mut e in Self::inclusive(r)? {
                    let n = Self::node(&mut e)?;
                    let (rate, gravity, longitude, latitude) = (b(e.f32())?, b(e.f32())?, b(e.f32())?, b(e.f32())?);
                    let path = fixed(&mut e, 260)?;
                    let (life, speed) = (b(e.f32())?, b(e.f32())?);
                    let tracks = Self::tracks(&mut e, &[(b"KPEE", Kind::Float), (b"KPEG", Kind::Float), (b"KPLN", Kind::Float), (b"KPLT", Kind::Float), (b"KPEL", Kind::Float), (b"KPES", Kind::Float), (b"KPEV", Kind::Float)])?;
                    self.line(0, &format!("ParticleEmitter \"{}\" {{", n.name));
                    self.node_fields(&n, 0x1000)?;
                    self.animated(1, "EmissionRate", f(rate), &tracks, b"KPEE", Kind::Float)?;
                    self.animated(1, "Gravity", f(gravity), &tracks, b"KPEG", Kind::Float)?;
                    self.animated(1, "Longitude", f(longitude), &tracks, b"KPLN", Kind::Float)?;
                    self.animated(1, "Latitude", f(latitude), &tracks, b"KPLT", Kind::Float)?;
                    self.line(1, "Particle {");
                    self.animated(2, "LifeSpan", f(life), &tracks, b"KPEL", Kind::Float)?;
                    self.animated(2, "InitVelocity", f(speed), &tracks, b"KPES", Kind::Float)?;
                    self.line(2, &format!("Path \"{path}\","));
                    self.line(1, "}");
                    // The tracks in order, the particles' in a block of
                    // their own.
                    for (tag, bytes) in &tracks {
                        let name = match tag {
                            b"KPEE" => "EmissionRate",
                            b"KPEG" => "Gravity",
                            b"KPLN" => "Longitude",
                            b"KPLT" => "Latitude",
                            b"KPEV" => "Visibility",
                            _ => {
                                self.line(1, "Particle {");
                                self.track(2, if tag == b"KPEL" { "LifeSpan" } else { "InitVelocity" }, Kind::Float, bytes)?;
                                self.line(1, "}");
                                continue;
                            }
                        };
                        self.track(1, name, Kind::Float, bytes)?;
                    }
                    self.line(0, "}");
                }
            }
            b"PRE2" => self.emitter2(r)?,
            b"CORN" => {
                for mut c in Self::inclusive(r)? {
                    let n = Self::node(&mut c)?;
                    let (life, rate, speed) = (b(c.f32())?, b(c.f32())?, b(c.f32())?);
                    let color = [b(c.f32())?, b(c.f32())?, b(c.f32())?];
                    let (alpha, replaceable) = (b(c.f32())?, b(c.u32())?);
                    let (path, guide) = (fixed(&mut c, 260)?, fixed(&mut c, 260)?);
                    let tracks = Self::tracks(&mut c, &[(b"KPPA", Kind::Float), (b"KPPE", Kind::Float), (b"KPPV", Kind::Float), (b"KPPL", Kind::Float), (b"KPPS", Kind::Float)])?;
                    self.line(0, &format!("ParticleEmitterPopcorn \"{}\" {{", n.name));
                    // Its unfogged bit says its scaling.
                    let mut n = n;
                    if n.flags & 0x40000 != 0 {
                        self.line(1, "PopcornScaling,");
                        n.flags &= !0x40000;
                    }
                    self.node_fields(&n, 0x1000)?;
                    self.animated(1, "LifeSpan", f(life), &tracks, b"KPPL", Kind::Float)?;
                    self.animated(1, "EmissionRate", f(rate), &tracks, b"KPPE", Kind::Float)?;
                    self.animated(1, "Speed", f(speed), &tracks, b"KPPS", Kind::Float)?;
                    self.line(1, &format!("Color {},", vec(&[color[2], color[1], color[0]])));
                    self.animated(1, "Alpha", f(alpha), &tracks, b"KPPA", Kind::Float)?;
                    self.line(1, &format!("ReplaceableId {replaceable},"));
                    self.line(1, &format!("Path \"{path}\","));
                    self.line(1, &format!("AnimVisibilityGuide \"{guide}\","));
                    self.ordered(1, &tracks, &[(b"KPPA", "Alpha", Kind::Float), (b"KPPE", "EmissionRate", Kind::Float), (b"KPPV", "Visibility", Kind::Float), (b"KPPL", "LifeSpan", Kind::Float), (b"KPPS", "Speed", Kind::Float)])?;
                    self.line(0, "}");
                }
            }
            b"RIBB" => {
                for mut x in Self::inclusive(r)? {
                    let n = Self::node(&mut x)?;
                    let (above, below, alpha) = (b(x.f32())?, b(x.f32())?, b(x.f32())?);
                    let color = [b(x.f32())?, b(x.f32())?, b(x.f32())?];
                    let life = b(x.f32())?;
                    let (slot, rate, rows, columns, material) = (b(x.u32())?, b(x.u32())?, b(x.u32())?, b(x.u32())?, b(x.u32())?);
                    let gravity = b(x.f32())?;
                    let tracks = Self::tracks(&mut x, &[(b"KRHA", Kind::Float), (b"KRHB", Kind::Float), (b"KRAL", Kind::Float), (b"KRCO", Kind::Vec3), (b"KRTX", Kind::Int), (b"KRVS", Kind::Float)])?;
                    self.line(0, &format!("RibbonEmitter \"{}\" {{", n.name));
                    self.node_fields(&n, 0x4000)?;
                    self.animated(1, "HeightAbove", f(above), &tracks, b"KRHA", Kind::Float)?;
                    self.animated(1, "HeightBelow", f(below), &tracks, b"KRHB", Kind::Float)?;
                    self.animated(1, "Alpha", f(alpha), &tracks, b"KRAL", Kind::Float)?;
                    self.animated(1, "Color", vec(&[color[2], color[1], color[0]]), &tracks, b"KRCO", Kind::Vec3)?;
                    self.animated(1, "TextureSlot", slot.to_string(), &tracks, b"KRTX", Kind::Int)?;

                    self.line(1, &format!("LifeSpan {},", f(life)));
                    self.line(1, &format!("EmissionRate {rate},"));
                    self.line(1, &format!("Rows {rows},"));
                    self.line(1, &format!("Columns {columns},"));
                    self.line(1, &format!("MaterialID {material},"));
                    self.line(1, &format!("Gravity {},", f(gravity)));
                    self.ordered(
                        1,
                        &tracks,
                        &[
                            (b"KRHA", "HeightAbove", Kind::Float),
                            (b"KRHB", "HeightBelow", Kind::Float),
                            (b"KRAL", "Alpha", Kind::Float),
                            (b"KRCO", "Color", Kind::Vec3),
                            (b"KRTX", "TextureSlot", Kind::Int),
                            (b"KRVS", "Visibility", Kind::Float),
                        ],
                    )?;
                    self.line(0, "}");
                }
            }
            b"CAMS" => {
                while !r.is_empty() {
                    // Its size's top byte Reforged's variant.
                    let head = b(r.u32())?;
                    let (size, variant) = ((head & 0xFF_FFFF) as usize, head >> 24);
                    let mut c = Reader::new(b(r.bytes(size.checked_sub(4).ok_or("a camera's size")?))?);
                    let name = fixed(&mut c, 80)?;
                    let position = [b(c.f32())?, b(c.f32())?, b(c.f32())?];
                    let (fov, far, near) = (b(c.f32())?, b(c.f32())?, b(c.f32())?);
                    let reserved = if matches!(variant, 1 | 2) { Some([b(c.u32())?, b(c.u32())?, b(c.u32())?]) } else { None };
                    let target = [b(c.f32())?, b(c.f32())?, b(c.f32())?];
                    let tracks = Self::tracks(
                        &mut c,
                        &[(b"KCTR", Kind::Vec3), (b"KCRL", Kind::Float), (b"KTTR", Kind::Vec3), (b"KCVS", Kind::Float), (b"IDUF", Kind::Float), (b"ELAF", Kind::Float), (b"PTSF", Kind::Float)],
                    )?;
                    self.line(0, &format!("Camera \"{name}\" {{"));
                    if variant != 0 {
                        self.line(1, &format!("Variant {variant},"));
                    }
                    if let Some([a, b2, c3]) = reserved {
                        self.line(1, &format!("Reserved {{ {a}, {b2}, {c3} }},"));
                    }
                    self.line(1, &format!("Position {},", vec(&position)));
                    self.line(1, &format!("FieldOfView {},", f(fov)));
                    self.line(1, &format!("FarClip {},", f(far)));
                    self.line(1, &format!("NearClip {},", f(near)));
                    self.line(1, "Target {");
                    self.line(2, &format!("Position {},", vec(&target)));
                    self.line(1, "}");
                    for (tag, bytes) in &tracks {
                        let name = match tag {
                            b"KCTR" => "Translation",
                            b"KCRL" => "Rotation",
                            b"KCVS" => "Visibility",
                            b"IDUF" => "FocusDistanceKeys",
                            b"ELAF" => "FocalLengthKeys",
                            b"PTSF" => "FStopKeys",
                            _ => {
                                self.line(1, "Target {");
                                self.track(2, "Translation", Kind::Vec3, bytes)?;
                                self.line(1, "}");
                                continue;
                            }
                        };
                        self.track(1, name, if tag == b"KCTR" { Kind::Vec3 } else { Kind::Float }, bytes)?;
                    }
                    self.line(0, "}");
                }
            }
            b"EVTS" => {
                while !r.is_empty() {
                    let n = Self::node(r)?;
                    self.line(0, &format!("EventObject \"{}\" {{", n.name));
                    self.node_fields(&n, 0x400)?;
                    if next_is(r, b"KEVT") {
                        b(r.bytes(4))?;
                        let (count, global) = (b(r.u32())?, b(r.i32())?);
                        self.line(1, &format!("EventTrack {count} {{"));
                        if global != -1 {
                            self.line(2, &format!("GlobalSeqId {global},"));
                        }
                        for _ in 0..count {
                            self.line(2, &format!("{},", b(r.u32())?));
                        }
                        self.line(1, "}");
                    }
                    self.line(0, "}");
                }
            }
            b"CLID" => {
                while !r.is_empty() {
                    let n = Self::node(r)?;
                    let shape = b(r.u32())?;
                    // As the game reads them (`collision_layout`): a vertex
                    // of x and y alone written so, `{ 100, 100 }`; a kind
                    // without a name, its number.
                    let (whole, part, has_radius) = crate::collision_layout(self.version, shape);
                    let mut vertices: Vec<Vec<f32>> = Vec::new();
                    for _ in 0..whole {
                        vertices.push(vec![b(r.f32())?, b(r.f32())?, b(r.f32())?]);
                    }
                    if part {
                        vertices.push(vec![b(r.f32())?, b(r.f32())?]);
                    }
                    let radius = if has_radius { Some(b(r.f32())?) } else { None };
                    self.line(0, &format!("CollisionShape \"{}\" {{", n.name));
                    self.node_fields(&n, 0x2000)?;
                    match ["Box", "Plane", "Sphere", "Cylinder"].get(shape as usize) {
                        Some(word) => self.line(1, &format!("{word},")),
                        None => self.line(1, &format!("ShapeType {shape},")),
                    }
                    self.line(1, &format!("Vertices {} {{", vertices.len()));
                    for p in &vertices {
                        self.line(2, &format!("{},", vec(p)));
                    }
                    self.line(1, "}");
                    if let Some(rad) = radius {
                        self.line(1, &format!("BoundsRadius {},", f(rad)));
                    }
                    self.line(0, "}");
                }
            }
            b"FAFX" => {
                while !r.is_empty() {
                    let (name, path) = (fixed(r, 80)?, fixed(r, 260)?);
                    self.line(0, &format!("FaceFX \"{name}\" {{"));
                    self.line(1, &format!("Path \"{path}\","));
                    self.line(0, "}");
                }
            }
            b"BPOS" => {
                let n = b(r.u32())?;
                self.line(0, "BindPose {");
                self.line(1, &format!("Matrices {n} {{"));
                for _ in 0..n {
                    let mut m = Vec::new();
                    for _ in 0..12 {
                        m.push(b(r.f32())?);
                    }
                    self.line(2, &format!("{},", vec(&m)));
                }
                self.line(1, "}");
                self.line(0, "}");
            }
            b"DILG" => {
                while !r.is_empty() {
                    self.line(0, "Glider {");
                    self.line(1, &format!("GeosetId {},", b(r.u32())?));
                    self.line(0, "}");
                }
            }
            _ => return Err("a chunk the text has no form for".into()),
        }
        Ok(())
    }

    fn materials(&mut self, r: &mut Reader) -> R<()> {
        let v = self.version;
        let items = Self::inclusive(r)?;
        self.line(0, &format!("Materials {} {{", items.len()));
        for mut m in items {
            let (plane, flags) = (b(m.i32())?, b(m.u32())?);
            let shader = if matches!(v, 900 | 1000) { Some(fixed(&mut m, 80)?) } else { None };
            if b(m.array::<4>())? != *b"LAYS" {
                return Err("LAYS expected".into());
            }
            let count = b(m.u32())?;
            self.line(1, "Material {");
            for (bit, word) in [(1, "ConstantColor"), (2, "TwoSided"), (8, "SortPrimsNearZ"), (0x10, "SortPrimsFarZ"), (0x20, "FullResolution")] {
                if flags & bit != 0 {
                    self.line(2, &format!("{word},"));
                }
            }
            if flags & !0x3B != 0 {
                return Err(format!("a material's flags 0x{flags:x}"));
            }
            self.line(2, &format!("PriorityPlane {plane},"));
            if let Some(s) = shader.filter(|s| !s.is_empty()) {
                self.line(2, &format!("Shader \"{s}\","));
            }
            for _ in 0..count {
                let size = b(m.u32())? as usize;
                let mut l = Reader::new(b(m.bytes(size.checked_sub(4).ok_or("a layer's size")?))?);
                self.layer(&mut l)?;
            }
            if !m.is_empty() {
                return Err("bytes after a material's layers".into());
            }
            self.line(1, "}");
        }
        self.line(0, "}");
        Ok(())
    }

    fn layer(&mut self, l: &mut Reader) -> R<()> {
        let v = self.version;
        let (filter, shading, texture, animation, coord, alpha) = (b(l.u32())?, b(l.u32())?, b(l.u32())?, b(l.u32())?, b(l.u32())?, b(l.f32())?);
        let emissive = if v > 800 { Some(b(l.f32())?) } else { None };
        let fresnel = if v > 900 { Some(([b(l.f32())?, b(l.f32())?, b(l.f32())?], b(l.f32())?, b(l.f32())?)) } else { None };
        let mut textures: Vec<(u32, u32, Option<Vec<u8>>)> = Vec::new();
        let mut shader = None;
        if v >= 1100 {
            shader = Some(b(l.u32())?);
            let n = b(l.u32())?;
            for _ in 0..n {
                let (id, slot) = (b(l.u32())?, b(l.u32())?);
                let track = if next_is(l, b"KMTF") {
                    b(l.bytes(4))?;
                    let mut t = b"KMTF".to_vec();
                    t.extend(track_bytes(l, Kind::Int)?);
                    Some(t)
                } else {
                    None
                };
                textures.push((id, slot, track));
            }
        }
        let kinds: [(&[u8; 4], Kind); 6] = [(b"KMTF", Kind::Int), (b"KMTA", Kind::Float), (b"KMTE", Kind::Float), (b"KFC3", Kind::Vec3), (b"KFCA", Kind::Float), (b"KFTC", Kind::Float)];
        let tracks = Self::tracks(l, &kinds)?;
        if v < 1100 {
            textures.push((texture, 0, None));
        }
        self.line(2, "Layer {");
        // One without a name: its number (the game reads any as it is,
        // 0x6F7A85C0; a model made by a tool may have one).
        let mode = ["None", "Transparent", "Blend", "Additive", "AddAlpha", "Modulate", "Modulate2x"].get(filter as usize).map_or(filter.to_string(), |m| m.to_string());
        self.line(3, &format!("FilterMode {mode},"));
        if let Some(s) = shader {
            self.line(3, &format!("Shader \"{}\",", super::shader_name(s)));
            if super::shader_of(super::shader_name(s)) != s {
                return Err(format!("a shader {s}"));
            }
        }
        let words = ["Unshaded", "SphereEnvMap", "WrapWidth", "WrapHeight", "TwoSided", "Unfogged", "NoDepthTest", "NoDepthSet", "Unlit", "BackFacesForShadows", "AmbientOcclusion"];
        for (i, word) in words.iter().enumerate() {
            if shading & (1 << i) != 0 {
                self.line(3, &format!("{word},"));
            }
        }
        if shading >> words.len() != 0 {
            return Err(format!("a layer's shading 0x{shading:x}"));
        }
        for (id, slot, track) in &textures {
            if v >= 1100 {
                self.line(3, &format!("static TextureID {id} <= {slot},"));
            } else {
                self.line(3, &format!("static TextureID {id},"));
            }
            if let Some(t) = track {
                self.track(3, "TextureID", Kind::Int, &t[4..])?;
            }
        }
        if v >= 1100 && texture != 0 {
            self.line(3, &format!("LegacyTextureID {texture},"));
        }
        self.line(3, &format!("TVertexAnimId {},", animation as i32));
        self.line(3, &format!("CoordId {coord},"));
        self.animated(3, "Alpha", f(alpha), &tracks, b"KMTA", Kind::Float)?;
        if let Some(e) = emissive {
            self.animated(3, "EmissiveGain", f(e), &tracks, b"KMTE", Kind::Float)?;
        }
        if let Some((c, o, t)) = fresnel {
            self.animated(3, "FresnelColor", vec(&c), &tracks, b"KFC3", Kind::Vec3)?;
            self.animated(3, "FresnelOpacity", f(o), &tracks, b"KFCA", Kind::Float)?;
            self.animated(3, "FresnelTeamColor", f(t), &tracks, b"KFTC", Kind::Float)?;
        }
        self.ordered(
            3,
            &tracks,
            &[
                (b"KMTF", "TextureID", Kind::Int),
                (b"KMTA", "Alpha", Kind::Float),
                (b"KMTE", "EmissiveGain", Kind::Float),
                (b"KFC3", "FresnelColor", Kind::Vec3),
                (b"KFCA", "FresnelOpacity", Kind::Float),
                (b"KFTC", "FresnelTeamColor", Kind::Float),
            ],
        )?;
        self.line(2, "}");
        Ok(())
    }

    fn geoset(&mut self, g: &mut Reader) -> R<()> {
        let v = self.version;
        let tagged = |g: &mut Reader, tag: &[u8; 4]| -> R<usize> {
            if b(g.array::<4>())? != *tag {
                return Err(format!("{} expected", show(tag)));
            }
            Ok(b(g.u32())? as usize)
        };
        let n = tagged(g, b"VRTX")?;
        let vertices: Vec<[f32; 3]> = (0..n).map(|_| Ok([b(g.f32())?, b(g.f32())?, b(g.f32())?])).collect::<R<_>>()?;
        let n = tagged(g, b"NRMS")?;
        let normals: Vec<[f32; 3]> = (0..n).map(|_| Ok([b(g.f32())?, b(g.f32())?, b(g.f32())?])).collect::<R<_>>()?;
        let n = tagged(g, b"PTYP")?;
        let types: Vec<u32> = (0..n).map(|_| b(g.u32())).collect::<R<_>>()?;
        let n = tagged(g, b"PCNT")?;
        let groups: Vec<u32> = (0..n).map(|_| b(g.u32())).collect::<R<_>>()?;
        let n = tagged(g, b"PVTX")?;
        let faces: Vec<u16> = (0..n).map(|_| b(g.u16())).collect::<R<_>>()?;
        if types.len() != groups.len() || groups.iter().map(|&n| n as usize).sum::<usize>() != faces.len() {
            return Err(format!("faces of kinds {types:?} in groups {groups:?}: not the {} faces", faces.len()));
        }
        if let Some(k) = types.iter().find(|&&k| k as usize >= crate::mdl::FACE_KINDS.len()) {
            return Err(format!("faces of kind {k}"));
        }
        let n = tagged(g, b"GNDX")?;
        let vertex_groups = b(g.bytes(n))?.to_vec();
        let n = tagged(g, b"MTGC")?;
        let matrix_groups: Vec<u32> = (0..n).map(|_| b(g.u32())).collect::<R<_>>()?;
        let n = tagged(g, b"MATS")?;
        let matrix_indices: Vec<u32> = (0..n).map(|_| b(g.u32())).collect::<R<_>>()?;
        let (material, selection, flags) = (b(g.u32())?, b(g.u32())?, b(g.u32())?);
        if flags & !4 != 0 {
            return Err(format!("a geoset's selection flags {flags}"));
        }
        let lod = if v > 800 { Some((b(g.u32())?, fixed(g, 80)?)) } else { None };
        self.line(0, "Geoset {");
        let list3 = |w: &mut W, name: &str, items: &[[f32; 3]]| {
            w.line(1, &format!("{name} {} {{", items.len()));
            for p in items {
                w.line(2, &format!("{},", vec(p)));
            }
            w.line(1, "}");
        };
        list3(self, "Vertices", &vertices);
        list3(self, "Normals", &normals);
        // The extents first come after; the rest of the file's order.
        let mut ext = String::new();
        std::mem::swap(&mut ext, &mut self.out);
        self.extent(1, g)?;
        let n = b(g.u32())?;
        for _ in 0..n {
            self.line(1, "Anim {");
            self.extent(2, g)?;
            self.line(1, "}");
        }
        std::mem::swap(&mut ext, &mut self.out);
        let mut next = b(g.array::<4>())?;
        if &next == b"TANG" {
            let n = b(g.u32())?;
            self.line(1, &format!("Tangents {n} {{"));
            for _ in 0..n {
                let t = [b(g.f32())?, b(g.f32())?, b(g.f32())?, b(g.f32())?];
                self.line(2, &format!("{},", vec(&t)));
            }
            self.line(1, "}");
            next = b(g.array::<4>())?;
        }
        if &next == b"SKIN" {
            let n = b(g.u32())? as usize;
            let skin: Vec<String> = if v >= 1400 { (0..n).map(|_| b(g.u16()).map(|x| x.to_string())).collect::<R<_>>()? } else { (0..n).map(|_| b(g.u8()).map(|x| x.to_string())).collect::<R<_>>()? };
            self.line(1, &format!("SkinWeights {n} {{"));
            for chunk in skin.chunks(8) {
                self.line(2, &format!("{},", chunk.join(", ")));
            }
            self.line(1, "}");
            next = b(g.array::<4>())?;
        }
        if &next != b"UVAS" {
            return Err("UVAS expected".into());
        }
        let sets = b(g.u32())?;
        for _ in 0..sets {
            let n = tagged(g, b"UVBS")?;
            self.line(1, &format!("TVertices {n} {{"));
            for _ in 0..n {
                let uv = [b(g.f32())?, b(g.f32())?];
                self.line(2, &format!("{},", vec(&uv)));
            }
            self.line(1, "}");
        }
        self.line(1, "VertexGroup {");
        for vg in &vertex_groups {
            self.line(2, &format!("{vg},"));
        }
        self.line(1, "}");
        self.line(1, &format!("Faces {} {} {{", groups.len(), faces.len()));
        let mut at = 0;
        for (kind, n) in types.iter().zip(&groups) {
            let part = &faces[at..at + *n as usize];
            at += *n as usize;
            self.line(2, &format!("{} {{", crate::mdl::FACE_KINDS[*kind as usize]));
            self.line(3, &format!("{{ {} }},", part.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", ")));
            self.line(2, "}");
        }
        self.line(1, "}");
        self.line(1, &format!("Groups {} {} {{", matrix_groups.len(), matrix_indices.len()));
        let mut at = 0;
        for size in &matrix_groups {
            let end = (at + *size as usize).min(matrix_indices.len());
            self.line(2, &format!("Matrices {{ {} }},", matrix_indices[at..end].iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", ")));
            at = end;
        }
        self.line(1, "}");
        self.out += &ext;
        self.line(1, &format!("MaterialID {material},"));
        self.line(1, &format!("SelectionGroup {selection},"));
        if flags & 4 != 0 {
            self.line(1, "Unselectable,");
        }
        if let Some((lod, name)) = lod {
            self.line(1, &format!("LevelOfDetail {lod},"));
            self.line(1, &format!("Name \"{name}\","));
        }
        self.line(0, "}");
        Ok(())
    }

    fn emitter2(&mut self, r: &mut Reader) -> R<()> {
        for mut e in Self::inclusive(r)? {
            let n = Self::node(&mut e)?;
            let mut fl = [0.0f32; 8];
            for x in &mut fl {
                *x = b(e.f32())?;
            }
            let (filter, rows, columns, head) = (b(e.u32())?, b(e.u32())?, b(e.u32())?, b(e.u32())?);
            let (tail, time) = (b(e.f32())?, b(e.f32())?);
            let mut colors = [[0.0f32; 3]; 3];
            for c in &mut colors {
                *c = [b(e.f32())?, b(e.f32())?, b(e.f32())?];
            }
            let alphas = b(e.array::<3>())?;
            let scaling = [b(e.f32())?, b(e.f32())?, b(e.f32())?];
            let mut intervals = [[0u32; 3]; 4];
            for i in &mut intervals {
                *i = [b(e.u32())?, b(e.u32())?, b(e.u32())?];
            }
            let (texture, squirt, plane, replaceable) = (b(e.u32())?, b(e.u32())?, b(e.u32())?, b(e.u32())?);
            let kinds: Vec<(&[u8; 4], Kind)> = [b"KP2S", b"KP2R", b"KP2L", b"KP2G", b"KP2E", b"KP2N", b"KP2W", b"KP2V"].into_iter().map(|t| (t, Kind::Float)).collect();
            let tracks = Self::tracks(&mut e, &kinds)?;
            self.line(0, &format!("ParticleEmitter2 \"{}\" {{", n.name));
            self.node_fields(&n, 0x1000)?;
            for (name, i, tag) in [("Speed", 0, b"KP2S"), ("Variation", 1, b"KP2R"), ("Latitude", 2, b"KP2L"), ("Gravity", 3, b"KP2G"), ("EmissionRate", 5, b"KP2E"), ("Length", 6, b"KP2N"), ("Width", 7, b"KP2W")] {
                self.animated(1, name, f(fl[i]), &tracks, tag, Kind::Float)?;
            }

            self.line(1, &format!("{},", ["Blend", "Additive", "Modulate", "Modulate2x", "AlphaKey"].get(filter as usize).ok_or(format!("a filter mode {filter}"))?));
            self.line(1, &format!("{},", ["Head", "Tail", "Both"].get(head as usize).ok_or(format!("head or tail {head}"))?));
            match squirt {
                0 => {}
                1 => self.line(1, "Squirt,"),
                x => return Err(format!("squirt {x}")),
            }
            self.line(1, &format!("LifeSpan {},", f(fl[4])));
            self.line(1, &format!("TailLength {},", f(tail)));
            self.line(1, &format!("Time {},", f(time)));
            self.line(1, &format!("Rows {rows},"));
            self.line(1, &format!("Columns {columns},"));
            self.line(1, "SegmentColor {");
            for c in &colors {
                self.line(2, &format!("Color {},", vec(&[c[2], c[1], c[0]])));
            }
            self.line(1, "},");
            self.line(1, &format!("Alpha {{ {}, {}, {} }},", alphas[0], alphas[1], alphas[2]));
            self.line(1, &format!("ParticleScaling {},", vec(&scaling)));
            for (name, i) in [("LifeSpanUVAnim", 0), ("DecayUVAnim", 1), ("TailUVAnim", 2), ("TailDecayUVAnim", 3)] {
                let x = intervals[i];
                self.line(1, &format!("{name} {{ {}, {}, {} }},", x[0], x[1], x[2]));
            }
            self.line(1, &format!("TextureID {texture},"));
            self.line(1, &format!("ReplaceableId {replaceable},"));
            self.line(1, &format!("PriorityPlane {},", plane as i32));
            self.ordered(
                1,
                &tracks,
                &[
                    (b"KP2S", "Speed", Kind::Float),
                    (b"KP2R", "Variation", Kind::Float),
                    (b"KP2L", "Latitude", Kind::Float),
                    (b"KP2G", "Gravity", Kind::Float),
                    (b"KP2E", "EmissionRate", Kind::Float),
                    (b"KP2N", "Length", Kind::Float),
                    (b"KP2W", "Width", Kind::Float),
                    (b"KP2V", "Visibility", Kind::Float),
                ],
            )?;
            self.line(0, "}");
        }
        Ok(())
    }
}
