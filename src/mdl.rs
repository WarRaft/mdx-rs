//! MDL, a model's text form, read into the binary one ([`to_mdx`], then
//! [`parse`]: [`crate::parse`] of those bytes).
//!
//! Sections and fields as the game's tools write them (and HiveWE and
//! Retera's Model Studio read them): `Version`, `Model`, `Sequences`,
//! `GlobalSequences`, `Textures`, `Materials`, `TextureAnims`, `Geoset`,
//! `GeosetAnim`, `Bone`, `Light`, `Helper`, `Attachment`, `PivotPoints`,
//! `ParticleEmitter`, `ParticleEmitter2`, `ParticleEmitterPopcorn`,
//! `RibbonEmitter`, `Camera`, `EventObject`, `CollisionShape`, `FaceFX`,
//! `BindPose`, `Glider`. A field or section it doesn't know is an error,
//! at its line.
//!
//! A static colour (`static Color { ... }`: a geoset animation's, a
//! light's, a ribbon's, a particle emitter's segments) is written the
//! other way round from the binary file's; an animated one's keys the
//! same way.

use crate::{Extent, Fixed, Geoset, Model, geoset, sized};
use parser_rs::bin::Writer;

/// What's wrong with a model's text, at a line (from 1).
#[derive(Debug, Clone, PartialEq)]
pub struct MdlError {
    pub line: u32,
    pub message: String,
}

impl std::fmt::Display for MdlError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for MdlError {}

type R<T> = Result<T, MdlError>;

/// A face group's kind, by its number (`PTYP`), as the text says it.
pub(crate) const FACE_KINDS: [&str; 10] =
    ["Points", "Lines", "LineLoop", "LineStrip", "Triangles", "TriangleStrip", "TriangleFan", "Quads", "QuadStrip", "Polygons"];

/// What a fixed field holds after its name's end (its first zero on, to
/// its last byte that isn't zero) as the text after `+`: printable
/// characters as they are, `\0` a zero, `\0{N}` N of them, `\xNN` any
/// other byte (a `"` and a `\` too).
pub fn tail_text(bytes: &[u8]) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == 0 {
            let run = bytes[i..].iter().take_while(|&&c| c == 0).count();
            if run > 1 {
                out.push_str(&format!("\\0{{{run}}}"));
            } else {
                out.push_str("\\0");
            }
            i += run;
            continue;
        }
        if (0x20..0x7f).contains(&b) && b != b'"' && b != b'\\' {
            out.push(b as char);
        } else {
            out.push_str(&format!("\\x{b:02X}"));
        }
        i += 1;
    }
    out
}

/// [`tail_text`]'s text back as its bytes.
fn tail_bytes(text: &str) -> Result<Vec<u8>, String> {
    let b = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'\\' {
            out.push(b[i]);
            i += 1;
            continue;
        }
        match b.get(i + 1) {
            Some(b'0') => {
                i += 2;
                if b.get(i) == Some(&b'{') {
                    let close = text[i..].find('}').ok_or("`\\0{` without its `}`")? + i;
                    let n: usize = text[i + 1..close].parse().map_err(|_| format!("`\\0{{{}}}`: a count expected", &text[i + 1..close]))?;
                    out.extend(std::iter::repeat_n(0, n));
                    i = close + 1;
                } else {
                    out.push(0);
                }
            }
            Some(b'x') => {
                let hex = text.get(i + 2..i + 4).ok_or("`\\x` without two hex digits")?;
                out.push(u8::from_str_radix(hex, 16).map_err(|_| format!("`\\x{hex}`: two hex digits expected"))?);
                i += 4;
            }
            _ => return Err("after the name, `\\` starts `\\0`, `\\0{N}` or `\\xNN`".into()),
        }
    }
    if out.first() != Some(&0) {
        return Err("what's left after a name starts with its end, `\\0`".into());
    }
    Ok(out)
}

/// The versions read: 800 (classic) to 1800.
pub const VERSIONS: [u32; 11] = [800, 900, 1000, 1100, 1200, 1300, 1400, 1500, 1600, 1700, 1800];

/// A model's text read: its binary form read back.
pub fn parse(text: &[u8]) -> R<Model> {
    let bytes = to_mdx(text)?;
    crate::parse(&bytes).map_err(|e| MdlError { line: 0, message: format!("its binary form: {e}") })
}

/// A model's text as its binary file (`.mdx`).
pub fn to_mdx(text: &[u8]) -> R<Vec<u8>> {
    let text = String::from_utf8_lossy(text);
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    let mut p = P { t: tokenize(text)?, at: 0, version: 800, next_id: 0 };
    p.model()
}

#[derive(Clone, Copy)]
struct Tok<'a> {
    text: &'a str,
    line: u32,
}

fn tokenize(s: &str) -> R<Vec<Tok<'_>>> {
    let b = s.as_bytes();
    let (mut i, mut line, mut out) = (0, 1, Vec::new());
    let comment = |i: usize| b[i] == b'/' && b.get(i + 1) == Some(&b'/');
    while i < b.len() {
        let c = b[i];
        if c == b'\n' {
            line += 1;
            i += 1;
        } else if matches!(c, b' ' | b'\t' | b'\r' | b',') {
            i += 1;
        } else if comment(i) {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
        } else if c == b'"' {
            // No escapes: a backslash is a path's.
            let (start, at) = (i, line);
            i += 1;
            while i < b.len() && b[i] != b'"' {
                line += (b[i] == b'\n') as u32;
                i += 1;
            }
            if i >= b.len() {
                return Err(MdlError { line: at, message: "a string that doesn't end".into() });
            }
            i += 1;
            out.push(Tok { text: &s[start..i], line: at });
        } else if matches!(c, b'{' | b'}' | b':') {
            out.push(Tok { text: &s[i..i + 1], line });
            i += 1;
        } else {
            let start = i;
            while i < b.len() && !matches!(b[i], b' ' | b'\t' | b'\r' | b'\n' | b',' | b'{' | b'}' | b':' | b'"') && !comment(i) {
                i += 1;
            }
            out.push(Tok { text: &s[start..i], line });
        }
    }
    Ok(out)
}

/// What a track keys.
#[derive(Clone, Copy)]
enum Kind {
    Float,
    Int,
    Vec3,
    Vec4,
}
use Kind::*;

/// Tracks by tag, in the text's order (the file's own, which differs
/// from model to model).
#[derive(Default)]
struct Tracks(Vec<([u8; 4], Vec<u8>)>);

impl Tracks {
    /// The tracks of the tags `kinds` has, in the text's order.
    fn write(&self, kinds: &[&[u8; 4]], w: &mut Writer) {
        for (tag, bytes) in &self.0 {
            if kinds.contains(&tag) {
                w.bytes(bytes);
            }
        }
    }
}

/// A node: a bone's, a helper's, an emitter's ...
struct Node {
    name: String,
    id: Option<u32>,
    parent: u32,
    flags: u32,
    tracks: Tracks,
}

const NODE_FLAGS: [(&str, u32); 11] = [
    ("Billboarded", 0x8),
    ("BillboardedLockX", 0x10),
    ("BillboardedLockY", 0x20),
    ("BillboardedLockZ", 0x40),
    ("CameraAnchored", 0x80),
    ("Unshaded", 0x8000),
    ("SortPrimsFarZ", 0x10000),
    ("LineEmitter", 0x20000),
    ("Unfogged", 0x40000),
    ("ModelSpace", 0x80000),
    ("XYQuad", 0x100000),
];

/// The chunks in the order they're written; a section adds to its own.
/// The chunks a section is for (the others: `Chunk "MDVI" { "0100…", }`).
pub(crate) const KNOWN: [&[u8; 4]; 24] = [
    b"VERS", b"MODL", b"SEQS", b"GLBS", b"MTLS", b"TEXS", b"TXAN", b"GEOS", b"GEOA", b"BONE", b"LITE", b"HELP", b"ATCH", b"PIVT", b"PREM",
    b"PRE2", b"CORN", b"RIBB", b"CAMS", b"EVTS", b"CLID", b"FAFX", b"BPOS", b"DILG",
];

const ORDER: [&[u8; 4]; 23] = [
    b"VERS", b"MODL", b"SEQS", b"GLBS", b"MTLS", b"TEXS", b"TXAN", b"GEOS", b"GEOA", b"BONE", b"LITE", b"HELP", b"ATCH", b"PIVT", b"PREM",
    b"PRE2", b"CORN", b"RIBB", b"CAMS", b"EVTS", b"CLID", b"FAFX", b"BPOS",
];

struct P<'a> {
    t: Vec<Tok<'a>>,
    at: usize,
    version: u32,
    /// The id of a node that doesn't say its own: one more than the
    /// last node's.
    next_id: u32,
}

impl<'a> P<'a> {
    fn peek(&self) -> &'a str {
        self.t.get(self.at).map_or("", |t| t.text)
    }

    fn line(&self) -> u32 {
        self.t.get(self.at).or(self.t.last()).map_or(1, |t| t.line)
    }

    fn err<T>(&self, message: impl Into<String>) -> R<T> {
        Err(MdlError { line: self.line(), message: message.into() })
    }

    fn next(&mut self) -> R<Tok<'a>> {
        match self.t.get(self.at) {
            Some(t) => {
                self.at += 1;
                Ok(*t)
            }
            None => self.err("the file ends early"),
        }
    }

    /// Is the next token `s`? Then it's read.
    fn is(&mut self, s: &str) -> bool {
        let yes = self.peek() == s;
        self.at += yes as usize;
        yes
    }

    fn expect(&mut self, s: &str) -> R<()> {
        if self.is(s) {
            return Ok(());
        }
        match self.t.get(self.at) {
            Some(t) => self.err(format!("`{s}` expected, `{}` found", t.text)),
            None => self.err(format!("`{s}` expected, the file ends")),
        }
    }

    /// In a block: is there more before its `}` (read then)?
    fn more(&mut self) -> R<bool> {
        if self.is("}") {
            return Ok(false);
        }
        if self.at >= self.t.len() {
            return self.err("`}` expected, the file ends");
        }
        Ok(true)
    }

    /// A count before a block (`Vertices 24 {`), when there is one.
    fn count(&mut self) -> R<()> {
        while self.peek() != "{" {
            self.int()?;
        }
        Ok(())
    }

    fn int(&mut self) -> R<i64> {
        let t = self.next()?;
        t.text
            .parse::<i64>()
            .ok()
            .or_else(|| t.text.parse::<f64>().ok().filter(|f| f.fract() == 0.0).map(|f| f as i64))
            .ok_or_else(|| MdlError { line: t.line, message: format!("a whole number expected, `{}` found", t.text) })
    }

    fn u32(&mut self) -> R<u32> {
        Ok(self.int()? as u32)
    }

    fn f32(&mut self) -> R<f32> {
        let t = self.next()?;
        t.text.parse::<f32>().map_err(|_| MdlError { line: t.line, message: format!("a number expected, `{}` found", t.text) })
    }

    fn string(&mut self) -> R<String> {
        let t = self.next()?;
        let mut out = match t.text.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
            Some(s) if t.text.len() >= 2 => s.to_string(),
            _ => return Err(MdlError { line: t.line, message: format!("a string in quotes expected, `{}` found", t.text) }),
        };
        // `+ "\0{252}PDR"`: what its fixed field holds after its end.
        if self.is("+") {
            let t = self.next()?;
            let Some(tail) = t.text.strip_prefix('"').and_then(|s| s.strip_suffix('"')).filter(|_| t.text.len() >= 2) else {
                return Err(MdlError { line: t.line, message: format!("after `+`, a string of what's left after the name expected, `{}` found", t.text) });
            };
            let bytes = tail_bytes(tail).map_err(|m| MdlError { line: t.line, message: m })?;
            out.extend(bytes.into_iter().map(crate::tail_char));
        }
        Ok(out)
    }

    /// `{ 1, 2, 3 }`: as many numbers as there are.
    fn numbers(&mut self) -> R<Vec<f32>> {
        self.expect("{")?;
        let mut out = Vec::new();
        while !self.is("}") {
            out.push(self.f32()?);
            self.is(",");
        }
        Ok(out)
    }

    fn vec<const N: usize>(&mut self) -> R<[f32; N]> {
        self.expect("{")?;
        let mut out = [0.0; N];
        for v in &mut out {
            *v = self.f32()?;
        }
        self.expect("}")?;
        Ok(out)
    }

    /// A static colour: the binary file's order is the other way round.
    fn color(&mut self) -> R<[f32; 3]> {
        let [a, b, c] = self.vec::<3>()?;
        Ok([c, b, a])
    }

    fn value(&mut self, kind: Kind, w: &mut Writer) -> R<()> {
        match kind {
            Float => {
                let braced = self.is("{");
                w.f32(self.f32()?);
                if braced {
                    self.expect("}")?;
                }
            }
            Int => w.u32(self.u32()?),
            Vec3 => self.vec::<3>()?.iter().for_each(|v| w.f32(*v)),
            Vec4 => self.vec::<4>()?.iter().for_each(|v| w.f32(*v)),
        }
        Ok(())
    }

    /// `n { Linear, GlobalSeqId g, frame: value, (InTan v, OutTan v) ... }`
    /// as the binary track `tag`, added to `tracks`.
    fn track(&mut self, tag: &[u8; 4], kind: Kind, tracks: &mut Tracks) -> R<()> {
        self.count()?;
        self.expect("{")?;
        let t = self.next()?;
        let interpolation = match t.text {
            "DontInterp" => 0,
            "Linear" => 1,
            "Hermite" => 2,
            "Bezier" => 3,
            other => return Err(MdlError { line: t.line, message: format!("DontInterp, Linear, Hermite or Bezier expected, `{other}` found") }),
        };
        let global = if self.is("GlobalSeqId") { self.int()? as i32 } else { -1 };
        let (mut keys, mut n) = (Writer::new(), 0u32);
        while self.more()? {
            keys.i32(self.int()? as i32);
            self.expect(":")?;
            self.value(kind, &mut keys)?;
            if interpolation > 1 {
                self.expect("InTan")?;
                self.value(kind, &mut keys)?;
                self.expect("OutTan")?;
                self.value(kind, &mut keys)?;
            }
            n += 1;
        }
        let mut w = Writer::new();
        w.bytes(tag);
        w.u32(n);
        w.u32(interpolation);
        w.i32(global);
        w.bytes(&keys.into_bytes());
        tracks.0.push((*tag, w.into_bytes()));
        Ok(())
    }

    /// A field a value or its track has: `static Alpha 1` or `Alpha n {
    /// ... }`.
    fn animated<T>(&mut self, is_static: bool, tag: &[u8; 4], kind: Kind, tracks: &mut Tracks, read: impl FnOnce(&mut Self) -> R<T>, out: &mut T) -> R<()> {
        if is_static {
            *out = read(self)?;
            Ok(())
        } else {
            self.track(tag, kind, tracks)
        }
    }

    fn unknown<T>(&self, section: &str, t: Tok) -> R<T> {
        Err(MdlError { line: t.line, message: format!("{section}: no field `{}`", t.text) })
    }

    fn node(&mut self, flags: u32) -> R<Node> {
        let name = self.string()?;
        self.expect("{")?;
        Ok(Node { name, id: None, parent: u32::MAX, flags, tracks: Tracks::default() })
    }

    /// A field every node has, read when the next one is.
    fn node_field(&mut self, n: &mut Node) -> R<bool> {
        let key = self.peek();
        if let Some((_, flag)) = NODE_FLAGS.iter().find(|(k, _)| *k == key) {
            n.flags |= flag;
            self.at += 1;
            return Ok(true);
        }
        match key {
            "ObjectId" => {
                self.at += 1;
                n.id = Some(self.u32()?);
            }
            // Bits no word says, as the writer puts them.
            "NodeFlags" => {
                self.at += 1;
                n.flags |= self.u32()?;
            }
            // The kind's bit, which its section sets, not in the file.
            "NodeFlagsUnset" => {
                self.at += 1;
                n.flags &= !self.u32()?;
            }
            "Parent" => {
                self.at += 1;
                n.parent = self.int()? as u32;
            }
            "DontInherit" => {
                self.at += 1;
                self.expect("{")?;
                while self.more()? {
                    let t = self.next()?;
                    n.flags |= match t.text {
                        "Translation" => 1,
                        "Rotation" => 2,
                        "Scaling" => 4,
                        _ => return self.unknown("DontInherit", t),
                    };
                }
            }
            "Translation" | "Rotation" | "Scaling" => {
                self.at += 1;
                let (tag, kind) = match key {
                    "Translation" => (b"KGTR", Vec3),
                    "Rotation" => (b"KGRT", Vec4),
                    _ => (b"KGSC", Vec3),
                };
                self.track(tag, kind, &mut n.tracks)?;
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn write_node(&mut self, n: &Node, w: &mut Writer) {
        let id = n.id.unwrap_or(self.next_id);
        self.next_id = id + 1;
        let mut nw = Writer::new();
        nw.bytes(&Fixed::new(&n.name, 80).0);
        nw.u32(id);
        nw.u32(n.parent);
        nw.u32(n.flags);
        n.tracks.write(&[b"KGTR", b"KGRT", b"KGSC"], &mut nw);
        sized(w, nw);
    }

    fn extent_field(&mut self, key: &str, e: &mut Extent) -> R<bool> {
        match key {
            "MinimumExtent" => e.min = self.vec()?,
            "MaximumExtent" => e.max = self.vec()?,
            "BoundsRadius" => e.radius = self.f32()?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn model(&mut self) -> R<Vec<u8>> {
        let mut chunks: Vec<([u8; 4], Writer)> = Vec::new();
        // A `Chunk`'s tag and the chunk before it in the text.
        let mut after: Vec<([u8; 4], Option<[u8; 4]>)> = Vec::new();
        let chunk = |chunks: &mut Vec<([u8; 4], Writer)>, tag: &[u8; 4]| -> usize {
            match chunks.iter().position(|(t, _)| t == tag) {
                Some(i) => i,
                None => {
                    chunks.push((*tag, Writer::new()));
                    chunks.len() - 1
                }
            }
        };
        // The version first: what follows is read by it.
        self.expect("Version")?;
        self.expect("{")?;
        while self.more()? {
            let t = self.next()?;
            match t.text {
                "FormatVersion" => self.version = self.u32()?,
                _ => return self.unknown("Version", t),
            }
        }
        if !VERSIONS.contains(&self.version) {
            return self.err(format!("version {}: {} are known", self.version, VERSIONS.map(|v| v.to_string()).join(", ")));
        }
        let i = chunk(&mut chunks, b"VERS");
        chunks[i].1.u32(self.version);
        while self.at < self.t.len() {
            let t = self.next()?;
            // `EmptyChunk "PREM",`: a chunk with nothing in it, kept in its place.
            // `Chunk "MDVI" { "0100…", }`: a chunk no section is for, its
            // bytes; after the chunk before it in the text.
            if t.text == "Chunk" {
                let line = t.line;
                let name = self.string()?;
                let tag: [u8; 4] = name.as_bytes().try_into().map_err(|_| MdlError { line, message: format!("`Chunk \"{name}\"`: a chunk's four letters expected") })?;
                let i = chunk(&mut chunks, &tag);
                after.push((tag, chunks.get(i.wrapping_sub(1)).map(|c| c.0)));
                self.expect("{")?;
                while self.more()? {
                    let t = self.next()?;
                    let hex = t.text.strip_prefix('"').and_then(|s| s.strip_suffix('"')).filter(|s| t.text.len() >= 2 && s.len() % 2 == 0);
                    let bytes = hex.and_then(|h| (0..h.len()).step_by(2).map(|k| u8::from_str_radix(&h[k..k + 2], 16).ok()).collect::<Option<Vec<u8>>>());
                    let Some(bytes) = bytes else {
                        return Err(MdlError { line: t.line, message: format!("a chunk's bytes in hex, in quotes, expected, `{}` found", t.text) });
                    };
                    chunks[i].1.bytes(&bytes);
                    self.is(",");
                }
                continue;
            }
            if t.text == "EmptyChunk" {
                let line = t.line;
                let name = self.string()?;
                let tag: [u8; 4] = name.as_bytes().try_into().map_err(|_| MdlError { line, message: format!("`EmptyChunk \"{name}\"`: a chunk's four letters expected") })?;
                chunk(&mut chunks, &tag);
                self.is(",");
                continue;
            }
            let tag: &[u8; 4] = match t.text {
                "Model" => b"MODL",
                "Sequences" => b"SEQS",
                "GlobalSequences" => b"GLBS",
                "Textures" => b"TEXS",
                "Materials" => b"MTLS",
                "TextureAnims" => b"TXAN",
                "Geoset" => b"GEOS",
                "GeosetAnim" => b"GEOA",
                "Bone" => b"BONE",
                "Light" => b"LITE",
                "Helper" => b"HELP",
                "Attachment" => b"ATCH",
                "PivotPoints" => b"PIVT",
                "ParticleEmitter" => b"PREM",
                "ParticleEmitter2" => b"PRE2",
                "ParticleEmitterPopcorn" => b"CORN",
                "RibbonEmitter" => b"RIBB",
                "Camera" => b"CAMS",
                "EventObject" => b"EVTS",
                "CollisionShape" => b"CLID",
                "FaceFX" => b"FAFX",
                "BindPose" => b"BPOS",
                "Glider" => b"DILG",
                other => return Err(MdlError { line: t.line, message: format!("no section `{other}`") }),
            };
            let i = chunk(&mut chunks, tag);
            let w = &mut chunks[i].1;
            match tag {
                b"MODL" => self.info(w)?,
                b"SEQS" => self.sequences(w)?,
                b"GLBS" => self.global_sequences(w)?,
                b"TEXS" => self.textures(w)?,
                b"MTLS" => self.materials(w)?,
                b"TXAN" => self.texture_anims(w)?,
                b"GEOS" => self.geoset(w)?,
                b"GEOA" => self.geoset_anim(w)?,
                b"BONE" => self.bone(w)?,
                b"LITE" => self.light(w)?,
                b"HELP" => self.helper(w)?,
                b"ATCH" => self.attachment(w)?,
                b"PIVT" => self.pivots(w)?,
                b"PREM" => self.emitter1(w)?,
                b"PRE2" => self.emitter2(w)?,
                b"CORN" => self.popcorn(w)?,
                b"RIBB" => self.ribbon(w)?,
                b"CAMS" => self.camera(w)?,
                b"EVTS" => self.event(w)?,
                b"CLID" => self.collision(w)?,
                b"FAFX" => self.facefx(w)?,
                b"BPOS" => self.bind_pose(w)?,
                _ => self.glider(w)?,
            }
        }
        let mut out = Writer::new();
        out.bytes(&crate::MAGIC);
        // A known chunk by ORDER; one no section is for right after the
        // chunk before it in the text (the last, none before it).
        let known = |t: &[u8; 4]| ORDER.iter().position(|o| *o == t);
        let rank = |t: &[u8; 4]| -> (usize, usize) {
            let mut t = *t;
            for depth in 1..=after.len() + 1 {
                if let Some(r) = known(&t) {
                    return (r, depth);
                }
                match after.iter().find(|(u, _)| *u == t) {
                    Some((_, Some(before))) => t = *before,
                    _ => return (if depth == 1 { ORDER.len() } else { 0 }, depth),
                }
            }
            (ORDER.len(), 0)
        };
        chunks.sort_by_key(|(t, _)| rank(t));
        for (tag, w) in chunks {
            out.bytes(&tag);
            out.u32(w.len() as u32);
            out.bytes(&w.into_bytes());
        }
        Ok(out.into_bytes())
    }

    fn info(&mut self, w: &mut Writer) -> R<()> {
        let name = self.string()?;
        self.expect("{")?;
        let (mut extent, mut blend, mut file) = (Extent::default(), 150, String::new());
        while self.more()? {
            let t = self.next()?;
            if self.extent_field(t.text, &mut extent)? {
                continue;
            }
            match t.text {
                "BlendTime" => blend = self.u32()?,
                "AnimationFile" => file = self.string()?,
                k if k.starts_with("Num") => {
                    self.int()?;
                }
                _ => return self.unknown("Model", t),
            }
        }
        w.bytes(&Fixed::new(&name, 80).0);
        w.bytes(&Fixed::new(&file, 260).0);
        crate::extent(w, &extent);
        w.u32(blend);
        Ok(())
    }

    fn sequences(&mut self, w: &mut Writer) -> R<()> {
        self.count()?;
        self.expect("{")?;
        while self.more()? {
            self.expect("Anim")?;
            let name = self.string()?;
            self.expect("{")?;
            let (mut start, mut end, mut speed, mut flags, mut rarity, mut sync, mut extent) = (0, 0, 0.0, 0, 0.0, 0, Extent::default());
            while self.more()? {
                let t = self.next()?;
                if self.extent_field(t.text, &mut extent)? {
                    continue;
                }
                match t.text {
                    "Interval" => {
                        self.expect("{")?;
                        start = self.u32()?;
                        end = self.u32()?;
                        self.expect("}")?;
                    }
                    "MoveSpeed" => speed = self.f32()?,
                    "NonLooping" => flags |= 1,
                    "Rarity" => rarity = self.f32()?,
                    "SyncPoint" => sync = self.u32()?,
                    _ => return self.unknown("Anim", t),
                }
            }
            w.bytes(&Fixed::new(&name, 80).0);
            w.u32(start);
            w.u32(end);
            w.f32(speed);
            w.u32(flags);
            w.f32(rarity);
            w.u32(sync);
            crate::extent(w, &extent);
        }
        Ok(())
    }

    fn global_sequences(&mut self, w: &mut Writer) -> R<()> {
        self.count()?;
        self.expect("{")?;
        while self.more()? {
            self.expect("Duration")?;
            w.u32(self.u32()?);
        }
        Ok(())
    }

    fn textures(&mut self, w: &mut Writer) -> R<()> {
        self.count()?;
        self.expect("{")?;
        while self.more()? {
            self.expect("Bitmap")?;
            self.expect("{")?;
            let (mut path, mut id, mut flags) = (String::new(), 0, 0);
            while self.more()? {
                let t = self.next()?;
                match t.text {
                    "Image" => path = self.string()?,
                    "ReplaceableId" => id = self.u32()?,
                    "WrapWidth" => flags |= 1,
                    "WrapHeight" => flags |= 2,
                    _ => return self.unknown("Bitmap", t),
                }
            }
            w.u32(id);
            w.bytes(&Fixed::new(&path, 260).0);
            w.u32(flags);
        }
        Ok(())
    }

    fn materials(&mut self, w: &mut Writer) -> R<()> {
        self.count()?;
        self.expect("{")?;
        while self.more()? {
            self.expect("Material")?;
            self.expect("{")?;
            let (mut plane, mut flags, mut shader, mut layers) = (0i32, 0u32, 0u32, Vec::new());
            // Its text as written, for the fixed field (any name, a rest kept).
            let mut shader_text = None;
            while self.more()? {
                let t = self.next()?;
                match t.text {
                    "ConstantColor" => flags |= 0x1,
                    "TwoSided" => flags |= 0x2,
                    "SortPrimsNearZ" => flags |= 0x8,
                    "SortPrimsFarZ" => flags |= 0x10,
                    "FullResolution" => flags |= 0x20,
                    "PriorityPlane" => plane = self.int()? as i32,
                    "Shader" => {
                        let text = self.string()?;
                        shader = shader_of(&text);
                        shader_text = Some(text);
                    }
                    "Layer" => layers.push(self.layer(shader)?),
                    _ => return self.unknown("Material", t),
                }
            }
            let mut mw = Writer::new();
            mw.i32(plane);
            mw.u32(flags);
            let hd = shader == 1 || shader == 24;
            if matches!(self.version, 900 | 1000) {
                mw.bytes(&Fixed::new(shader_text.as_deref().unwrap_or(if hd { shader_name(shader) } else { "" }), 80).0);
            }
            mw.bytes(b"LAYS");
            if self.version < 1100 {
                // Before 1100 a layer has one texture: an HD material's
                // layer is one a texture.
                let fan = matches!(self.version, 900 | 1000) && hd;
                let entries: Vec<(&LayerData, usize)> =
                    layers.iter().flat_map(|l| (0..if fan { l.textures.len().max(1) } else { 1 }).map(move |s| (l, s))).collect();
                mw.u32(entries.len() as u32);
                for (l, slot) in entries {
                    let mut lw = Writer::new();
                    l.head(&mut lw, l.textures.get(slot).map_or(0, |t| t.id));
                    if self.version > 800 {
                        lw.f32(l.emissive);
                    }
                    if self.version > 900 {
                        l.fresnel(&mut lw);
                    }
                    if let Some(track) = l.textures.get(slot).and_then(|t| t.track.as_ref()) {
                        lw.bytes(track);
                    }
                    if slot == 0 {
                        l.tracks.write(&[b"KMTF", b"KMTA", b"KMTE", b"KFC3", b"KFCA", b"KFTC"], &mut lw);
                    }
                    sized(&mut mw, lw);
                }
            } else {
                mw.u32(layers.len() as u32);
                for l in &layers {
                    let mut lw = Writer::new();
                    // The old field: 0 (the game's), unless the text
                    // says (`LegacyTextureID`).
                    l.head(&mut lw, l.legacy_texture);
                    lw.f32(l.emissive);
                    l.fresnel(&mut lw);
                    lw.u32(l.shader);
                    lw.u32(l.textures.len() as u32);
                    for (i, t) in l.textures.iter().enumerate() {
                        lw.u32(t.id);
                        lw.u32(t.slot.unwrap_or(i as u32));
                        if let Some(track) = &t.track {
                            lw.bytes(track);
                        }
                    }
                    l.tracks.write(&[b"KMTA", b"KMTE", b"KFC3", b"KFCA", b"KFTC"], &mut lw);
                    sized(&mut mw, lw);
                }
            }
            sized(w, mw);
        }
        Ok(())
    }

    fn layer(&mut self, shader: u32) -> R<LayerData> {
        self.expect("{")?;
        let mut l = LayerData {
            filter: 0,
            shading: 0,
            textures: Vec::new(),
            animation: u32::MAX,
            coord: 0,
            alpha: 1.0,
            emissive: 1.0,
            fresnel_color: [1.0; 3],
            fresnel_opacity: 0.0,
            fresnel_team: 0.0,
            shader,
            legacy_texture: 0,
            tracks: Tracks::default(),
        };
        // A `static TextureID` its track may follow: the same texture's.
        let mut open_static = false;
        while self.more()? {
            let is_static = self.is("static");
            let t = self.next()?;
            let mut tracks = std::mem::take(&mut l.tracks);
            let was_open = std::mem::take(&mut open_static);
            match t.text {
                "Shader" => l.shader = shader_of(&self.string()?),
                "FilterMode" => {
                    let m = self.next()?;
                    l.filter = match m.text {
                        "None" => 0,
                        "Transparent" => 1,
                        "Blend" => 2,
                        "Additive" => 3,
                        "AddAlpha" => 4,
                        "Modulate" => 5,
                        "Modulate2x" => 6,
                        // One without a name (a file's own value: the game
                        // reads any, 0x6F7A85C0), as its number.
                        other => other.parse().map_err(|_| MdlError { line: m.line, message: format!("no filter mode `{other}`") })?,
                    }
                }
                "Unshaded" => l.shading |= 1,
                "SphereEnvMap" => l.shading |= 2,
                "WrapWidth" => l.shading |= 4,
                "WrapHeight" => l.shading |= 8,
                "TwoSided" => l.shading |= 16,
                "Unfogged" => l.shading |= 32,
                "NoDepthTest" => l.shading |= 64,
                "NoDepthSet" => l.shading |= 128,
                "Unlit" => l.shading |= 256,
                "BackFacesForShadows" => l.shading |= 512,
                "AmbientOcclusion" => l.shading |= 1024,
                "TVertexAnimId" => l.animation = self.int()? as u32,
                "CoordId" => l.coord = self.u32()?,
                "LegacyTextureID" => l.legacy_texture = self.u32()?,
                "TextureID" => {
                    if is_static || !self.next_is_track() {
                        let id = self.u32()?;
                        let slot = if self.is("<=") { Some(self.u32()?) } else { None };
                        l.textures.push(LayerTexture { id, slot, track: None });
                        open_static = is_static;
                    } else if self.version < 1100 {
                        // Before 1100 the one texture's track is the
                        // layer's, in its place among the others.
                        let at = tracks.0.len();
                        self.track(b"KMTF", Int, &mut tracks)?;
                        if l.textures.is_empty() {
                            let bytes = &tracks.0[at].1;
                            let id = if u32::from_le_bytes(bytes[4..8].try_into().unwrap()) > 0 { u32::from_le_bytes(bytes[20..24].try_into().unwrap()) } else { 0 };
                            l.textures.push(LayerTexture { id, slot: None, track: None });
                        }
                    } else if was_open {
                        let mut one = Tracks::default();
                        self.track(b"KMTF", Int, &mut one)?;
                        l.textures.last_mut().expect("the static one").track = one.0.pop().map(|(_, b)| b);
                    } else {
                        let mut one = Tracks::default();
                        self.track(b"KMTF", Int, &mut one)?;
                        let bytes = one.0.pop().map(|(_, b)| b).unwrap_or_default();
                        // The first key's texture stands for it where one is.
                        let id = if bytes.len() >= 20 && u32::from_le_bytes(bytes[4..8].try_into().unwrap()) > 0 {
                            u32::from_le_bytes(bytes[20..24].try_into().unwrap())
                        } else {
                            0
                        };
                        l.textures.push(LayerTexture { id, slot: None, track: Some(bytes) });
                    }
                }
                "Alpha" => self.animated(is_static, b"KMTA", Float, &mut tracks, Self::f32, &mut l.alpha)?,
                "EmissiveGain" => self.animated(is_static, b"KMTE", Float, &mut tracks, Self::f32, &mut l.emissive)?,
                "FresnelColor" => self.animated(is_static, b"KFC3", Vec3, &mut tracks, Self::vec::<3>, &mut l.fresnel_color)?,
                "FresnelOpacity" => self.animated(is_static, b"KFCA", Float, &mut tracks, Self::f32, &mut l.fresnel_opacity)?,
                "FresnelTeamColor" => self.animated(is_static, b"KFTC", Float, &mut tracks, Self::f32, &mut l.fresnel_team)?,
                _ => return self.unknown("Layer", t),
            }
            l.tracks = tracks;
        }
        Ok(l)
    }

    /// Is what follows a track's `n {`?
    fn next_is_track(&self) -> bool {
        self.t.get(self.at + 1).is_some_and(|t| t.text == "{")
    }

    fn texture_anims(&mut self, w: &mut Writer) -> R<()> {
        self.count()?;
        self.expect("{")?;
        while self.more()? {
            self.expect("TVertexAnim")?;
            self.expect("{")?;
            let mut tracks = Tracks::default();
            while self.more()? {
                let t = self.next()?;
                match t.text {
                    "Translation" => self.track(b"KTAT", Vec3, &mut tracks)?,
                    "Rotation" => self.track(b"KTAR", Vec4, &mut tracks)?,
                    "Scaling" => self.track(b"KTAS", Vec3, &mut tracks)?,
                    _ => return self.unknown("TVertexAnim", t),
                }
            }
            let mut tw = Writer::new();
            tracks.write(&[b"KTAT", b"KTAR", b"KTAS"], &mut tw);
            sized(w, tw);
        }
        Ok(())
    }

    /// `{ a, b, c ... }` after an optional count, each as `f`.
    fn list<T>(&mut self, f: impl Fn(&mut Self) -> R<T>) -> R<Vec<T>> {
        self.count()?;
        self.expect("{")?;
        let mut out = Vec::new();
        while self.more()? {
            out.push(f(self)?);
        }
        Ok(out)
    }

    fn geoset(&mut self, w: &mut Writer) -> R<()> {
        self.expect("{")?;
        let mut g = Geoset { face_types: vec![4], ..Default::default() };
        let mut face_groups: Option<(Vec<u32>, Vec<u32>)> = None;
        let (mut lod, mut lod_name) = (0, String::new());
        let mut skin = Vec::new();
        while self.more()? {
            let t = self.next()?;
            if self.extent_field(t.text, &mut g.extent)? {
                continue;
            }
            match t.text {
                "Vertices" => g.vertices = self.list(Self::vec::<3>)?,
                "Normals" => g.normals = self.list(Self::vec::<3>)?,
                "TVertices" => {
                    let set = self.list(Self::vec::<2>)?;
                    g.uv_sets.push(set);
                }
                "Tangents" => g.tangents = Some(self.list(Self::vec::<4>)?),
                "SkinWeights" => skin = self.list(Self::u32)?,
                "VertexGroup" => g.vertex_groups = self.list(Self::u32)?.into_iter().map(|v| v as u8).collect(),
                "Faces" => {
                    // Each block a group of its kind.
                    self.count()?;
                    self.expect("{")?;
                    let (mut kinds, mut groups) = (Vec::new(), Vec::new());
                    while self.more()? {
                        let k = self.next()?;
                        let Some(kind) = FACE_KINDS.iter().position(|n| *n == k.text) else {
                            return self.unknown("Faces", k);
                        };
                        let before = g.faces.len();
                        self.expect("{")?;
                        while self.more()? {
                            if self.is("{") {
                                while self.more()? {
                                    g.faces.push(self.u32()? as u16);
                                }
                            } else {
                                g.faces.push(self.u32()? as u16);
                            }
                        }
                        kinds.push(kind as u32);
                        groups.push((g.faces.len() - before) as u32);
                    }
                    face_groups = Some((kinds, groups));
                }
                "Groups" => {
                    self.count()?;
                    self.expect("{")?;
                    while self.more()? {
                        self.expect("Matrices")?;
                        let m = self.list(Self::u32)?;
                        g.matrix_groups.push(m.len() as u32);
                        g.matrix_indices.extend(m);
                    }
                }
                "Anim" => {
                    self.expect("{")?;
                    let mut e = Extent::default();
                    while self.more()? {
                        let k = self.next()?;
                        if !self.extent_field(k.text, &mut e)? {
                            return self.unknown("Geoset's Anim", k);
                        }
                    }
                    g.sequence_extents.push(e);
                }
                "MaterialID" => g.material_id = self.u32()?,
                "SelectionGroup" => g.selection_group = self.u32()?,
                "Unselectable" => g.selection_flags |= 4,
                "LevelOfDetail" => lod = self.u32()?,
                "Name" => lod_name = self.string()?,
                _ => return self.unknown("Geoset", t),
            }
        }
        match face_groups {
            Some((kinds, groups)) => (g.face_types, g.face_groups) = (kinds, groups),
            None => g.face_groups = vec![g.faces.len() as u32],
        }
        if self.version > 800 {
            g.lod = Some((lod, Fixed::new(&lod_name, 80)));
        }
        if !skin.is_empty() {
            g.skin = Some(if self.version >= 1400 { skin.iter().flat_map(|v| (*v as u16).to_le_bytes()).collect() } else { skin.iter().map(|v| *v as u8).collect() });
        }
        sized(w, geoset(&g, self.version));
        Ok(())
    }

    fn geoset_anim(&mut self, w: &mut Writer) -> R<()> {
        self.expect("{")?;
        let (mut alpha, mut flags, mut color, mut id, mut tracks) = (1.0, 0, [1.0; 3], u32::MAX, Tracks::default());
        let mut said_flags = None;
        while self.more()? {
            let is_static = self.is("static");
            let t = self.next()?;
            match t.text {
                "GeosetId" => id = if self.is("None") { u32::MAX } else { self.u32()? },
                "Alpha" => self.animated(is_static, b"KGAO", Float, &mut tracks, Self::f32, &mut alpha)?,
                "Color" => {
                    flags |= 2;
                    self.animated(is_static, b"KGAC", Vec3, &mut tracks, Self::color, &mut color)?;
                }
                "DropShadow" => flags |= 1,
                // Its flags as they are, when the words don't say them.
                "GeosetAnimFlags" => said_flags = Some(self.u32()?),
                _ => return self.unknown("GeosetAnim", t),
            }
        }
        let mut aw = Writer::new();
        aw.f32(alpha);
        aw.u32(said_flags.unwrap_or(flags));
        color.iter().for_each(|v| aw.f32(*v));
        aw.u32(id);
        tracks.write(&[b"KGAO", b"KGAC"], &mut aw);
        sized(w, aw);
        Ok(())
    }

    fn bone(&mut self, w: &mut Writer) -> R<()> {
        let mut n = self.node(0x100)?;
        let (mut geoset, mut anim) = (u32::MAX, u32::MAX);
        while self.more()? {
            if self.node_field(&mut n)? {
                continue;
            }
            let t = self.next()?;
            match t.text {
                "GeosetId" => {
                    geoset = if self.is("Multiple") {
                        u32::MAX - 1
                    } else if self.is("None") {
                        u32::MAX
                    } else {
                        self.int()? as u32
                    }
                }
                "GeosetAnimId" => anim = if self.is("None") { u32::MAX } else { self.int()? as u32 },
                _ => return self.unknown("Bone", t),
            }
        }
        self.write_node(&n, w);
        w.u32(geoset);
        w.u32(anim);
        Ok(())
    }

    fn helper(&mut self, w: &mut Writer) -> R<()> {
        let mut n = self.node(0)?;
        while self.more()? {
            if !self.node_field(&mut n)? {
                let t = self.next()?;
                return self.unknown("Helper", t);
            }
        }
        self.write_node(&n, w);
        Ok(())
    }

    fn light(&mut self, w: &mut Writer) -> R<()> {
        let mut n = self.node(0x200)?;
        let mut kind = 0;
        let mut f = [0.0f32; 10]; // start, end, intensity, ambient intensity, shadow intensity, shadow start, end, quadratic, linear, damping
        f[4] = 0.4;
        let (mut color, mut ambient, mut shadows) = ([1.0; 3], [1.0; 3], 0);
        let mut tracks = Tracks::default();
        while self.more()? {
            if self.node_field(&mut n)? {
                continue;
            }
            let is_static = self.is("static");
            let t = self.next()?;
            let field = |tag: &'static [u8; 4], i: usize| (tag, i);
            let scalar = match t.text {
                "Omnidirectional" => {
                    kind = 0;
                    None
                }
                "Directional" => {
                    kind = 1;
                    None
                }
                "Ambient" => {
                    kind = 2;
                    None
                }
                "LightType" => {
                    kind = self.u32()?;
                    None
                }
                "ShadowCasting" => {
                    shadows = 1;
                    None
                }
                "Color" => {
                    self.animated(is_static, b"KLAC", Vec3, &mut tracks, Self::color, &mut color)?;
                    None
                }
                "AmbColor" => {
                    self.animated(is_static, b"KLBC", Vec3, &mut tracks, Self::color, &mut ambient)?;
                    None
                }
                "Visibility" => {
                    self.track(b"KLAV", Float, &mut tracks)?;
                    None
                }
                "AttenuationStart" => Some(field(b"KLAS", 0)),
                "AttenuationEnd" => Some(field(b"KLAE", 1)),
                "Intensity" => Some(field(b"KLAI", 2)),
                "AmbIntensity" => Some(field(b"KLBI", 3)),
                "ShadowIntensity" => Some(field(b"KLSI", 4)),
                "ShadowCastingStart" => Some(field(b"KLSS", 5)),
                "ShadowCastingEnd" => Some(field(b"KLSE", 6)),
                "QuadraticFalloff" => Some(field(b"KLQF", 7)),
                "LinearFalloff" => Some(field(b"KLLF", 8)),
                "Damping" => Some(field(b"KLDA", 9)),
                _ => return self.unknown("Light", t),
            };
            if let Some((tag, i)) = scalar {
                // ShadowIntensity has no track.
                let is_static = is_static || i == 4;
                self.animated(is_static, tag, Float, &mut tracks, Self::f32, &mut f[i])?;
            }
        }
        let v = self.version;
        let mut lw = Writer::new();
        self.write_node(&n, &mut lw);
        lw.u32(kind);
        if v >= 1300 {
            lw.u32(shadows);
        }
        lw.f32(f[0]);
        lw.f32(f[1]);
        color.iter().for_each(|c| lw.f32(*c));
        lw.f32(f[2]);
        ambient.iter().for_each(|c| lw.f32(*c));
        lw.f32(f[3]);
        if v >= 1200 {
            lw.f32(f[4]);
        }
        if v >= 1300 {
            lw.f32(f[5]);
            lw.f32(f[6]);
        }
        if v >= 1600 {
            lw.f32(f[7]);
            lw.f32(f[8]);
            lw.f32(f[9]);
        }
        let mut kinds: Vec<&[u8; 4]> = vec![b"KLAS", b"KLAE", b"KLAC", b"KLAI", b"KLBI", b"KLBC", b"KLAV"];
        if v >= 1300 {
            kinds.extend([b"KLSS", b"KLSE"]);
        }
        if v >= 1600 {
            kinds.extend([b"KLQF", b"KLLF", b"KLDA"]);
        }
        tracks.write(&kinds, &mut lw);
        sized(w, lw);
        Ok(())
    }

    fn attachment(&mut self, w: &mut Writer) -> R<()> {
        let mut n = self.node(0x800)?;
        let (mut id, mut path, mut tracks) = (0, String::new(), Tracks::default());
        while self.more()? {
            if self.node_field(&mut n)? {
                continue;
            }
            let t = self.next()?;
            match t.text {
                "AttachmentID" => id = self.u32()?,
                "Path" => path = self.string()?,
                "Visibility" => self.track(b"KATV", Float, &mut tracks)?,
                _ => return self.unknown("Attachment", t),
            }
        }
        let mut aw = Writer::new();
        self.write_node(&n, &mut aw);
        aw.bytes(&Fixed::new(&path, 256).0);
        aw.u32(0);
        aw.u32(id);
        tracks.write(&[b"KATV"], &mut aw);
        sized(w, aw);
        Ok(())
    }

    fn pivots(&mut self, w: &mut Writer) -> R<()> {
        for p in self.list(Self::vec::<3>)? {
            p.iter().for_each(|v| w.f32(*v));
        }
        Ok(())
    }

    fn emitter1(&mut self, w: &mut Writer) -> R<()> {
        let mut n = self.node(0x1000)?;
        let mut f = [0.0f32; 6]; // emission rate, gravity, longitude, latitude, life span, speed
        let (mut path, mut tracks) = (String::new(), Tracks::default());
        while self.more()? {
            if self.node_field(&mut n)? {
                continue;
            }
            let is_static = self.is("static");
            let t = self.next()?;
            let (tag, i): (&[u8; 4], usize) = match t.text {
                "EmitterUsesMDL" => {
                    n.flags |= 0x8000;
                    continue;
                }
                "EmitterUsesTGA" => {
                    n.flags |= 0x10000;
                    continue;
                }
                "Visibility" => {
                    self.track(b"KPEV", Float, &mut tracks)?;
                    continue;
                }
                "Particle" => {
                    self.expect("{")?;
                    while self.more()? {
                        let is_static = self.is("static");
                        let k = self.next()?;
                        match k.text {
                            "LifeSpan" => self.animated(is_static, b"KPEL", Float, &mut tracks, Self::f32, &mut f[4])?,
                            "InitVelocity" => self.animated(is_static, b"KPES", Float, &mut tracks, Self::f32, &mut f[5])?,
                            "Path" => path = self.string()?,
                            _ => return self.unknown("ParticleEmitter's Particle", k),
                        }
                    }
                    continue;
                }
                "EmissionRate" => (b"KPEE", 0),
                "Gravity" => (b"KPEG", 1),
                "Longitude" => (b"KPLN", 2),
                "Latitude" => (b"KPLT", 3),
                _ => return self.unknown("ParticleEmitter", t),
            };
            self.animated(is_static, tag, Float, &mut tracks, Self::f32, &mut f[i])?;
        }
        let mut ew = Writer::new();
        self.write_node(&n, &mut ew);
        f[..4].iter().for_each(|v| ew.f32(*v));
        ew.bytes(&Fixed::new(&path, 260).0);
        ew.f32(f[4]);
        ew.f32(f[5]);
        tracks.write(&[b"KPEE", b"KPEG", b"KPLN", b"KPLT", b"KPEL", b"KPES", b"KPEV"], &mut ew);
        sized(w, ew);
        Ok(())
    }

    fn emitter2(&mut self, w: &mut Writer) -> R<()> {
        let mut n = self.node(0x1000)?;
        // speed, variation, latitude, gravity, life span, emission rate, length, width, tail length, time
        let mut f = [0.0f32; 10];
        f[9] = 0.5;
        let (mut filter, mut rows, mut columns, mut head_or_tail) = (0u32, 1u32, 1u32, 0u32);
        let mut colors = [[1.0f32; 3]; 3];
        let (mut alphas, mut scaling) = ([255u8; 3], [1.0f32; 3]);
        let mut intervals = [[0u32; 3]; 4];
        let (mut texture, mut squirt, mut plane, mut replaceable) = (0u32, 0u32, 0u32, 0u32);
        let mut tracks = Tracks::default();
        while self.more()? {
            if self.node_field(&mut n)? {
                continue;
            }
            let is_static = self.is("static");
            let t = self.next()?;
            let animated: Option<(&[u8; 4], usize)> = match t.text {
                "Speed" => Some((b"KP2S", 0)),
                "Variation" => Some((b"KP2R", 1)),
                "Latitude" => Some((b"KP2L", 2)),
                "Gravity" => Some((b"KP2G", 3)),
                "EmissionRate" => Some((b"KP2E", 5)),
                "Length" => Some((b"KP2N", 6)),
                "Width" => Some((b"KP2W", 7)),
                _ => None,
            };
            if let Some((tag, i)) = animated {
                self.animated(is_static, tag, Float, &mut tracks, Self::f32, &mut f[i])?;
                continue;
            }
            match t.text {
                "Blend" => filter = 0,
                "Additive" => filter = 1,
                "Modulate" => filter = 2,
                "Modulate2x" => filter = 3,
                "AlphaKey" => filter = 4,
                "Squirt" => squirt = 1,
                "Head" => head_or_tail = 0,
                "Tail" => head_or_tail = 1,
                "Both" => head_or_tail = 2,
                "Visibility" => self.track(b"KP2V", Float, &mut tracks)?,
                "LifeSpan" => f[4] = self.f32()?,
                "TailLength" => f[8] = self.f32()?,
                "Time" => f[9] = self.f32()?,
                "Rows" => rows = self.u32()?,
                "Columns" => columns = self.u32()?,
                "TextureID" => texture = self.u32()?,
                "ReplaceableId" => replaceable = self.u32()?,
                "PriorityPlane" => plane = self.int()? as u32,
                "Alpha" => alphas = self.vec::<3>()?.map(|v| v as u8),
                "ParticleScaling" => scaling = self.vec()?,
                "LifeSpanUVAnim" => intervals[0] = self.vec::<3>()?.map(|v| v as u32),
                "DecayUVAnim" => intervals[1] = self.vec::<3>()?.map(|v| v as u32),
                "TailUVAnim" => intervals[2] = self.vec::<3>()?.map(|v| v as u32),
                "TailDecayUVAnim" => intervals[3] = self.vec::<3>()?.map(|v| v as u32),
                "SegmentColor" => {
                    self.expect("{")?;
                    let mut i = 0;
                    while self.more()? {
                        self.expect("Color")?;
                        let c = self.color()?;
                        if let Some(slot) = colors.get_mut(i) {
                            *slot = c;
                        }
                        i += 1;
                    }
                }
                _ => return self.unknown("ParticleEmitter2", t),
            }
        }
        let mut ew = Writer::new();
        self.write_node(&n, &mut ew);
        f[..8].iter().for_each(|v| ew.f32(*v));
        for v in [filter, rows, columns, head_or_tail] {
            ew.u32(v);
        }
        ew.f32(f[8]);
        ew.f32(f[9]);
        colors.iter().flatten().for_each(|v| ew.f32(*v));
        ew.bytes(&alphas);
        scaling.iter().for_each(|v| ew.f32(*v));
        intervals.iter().flatten().for_each(|v| ew.u32(*v));
        for v in [texture, squirt, plane, replaceable] {
            ew.u32(v);
        }
        tracks.write(&[b"KP2S", b"KP2R", b"KP2L", b"KP2G", b"KP2E", b"KP2N", b"KP2W", b"KP2V"], &mut ew);
        sized(w, ew);
        Ok(())
    }

    fn popcorn(&mut self, w: &mut Writer) -> R<()> {
        let mut n = self.node(0x1000)?;
        let (mut life, mut rate, mut speed, mut color, mut alpha, mut replaceable) = (0.0, 0.0, 0.0, [1.0; 3], 1.0, 0);
        let (mut path, mut guide, mut tracks) = (String::new(), String::new(), Tracks::default());
        while self.more()? {
            if self.node_field(&mut n)? {
                continue;
            }
            let is_static = self.is("static");
            let t = self.next()?;
            match t.text {
                "PopcornScaling" => n.flags |= 0x40000,
                "LifeSpan" => self.animated(is_static, b"KPPL", Float, &mut tracks, Self::f32, &mut life)?,
                "EmissionRate" => self.animated(is_static, b"KPPE", Float, &mut tracks, Self::f32, &mut rate)?,
                "Speed" => self.animated(is_static, b"KPPS", Float, &mut tracks, Self::f32, &mut speed)?,
                "Color" => color = self.color()?,
                "Alpha" => self.animated(is_static, b"KPPA", Float, &mut tracks, Self::f32, &mut alpha)?,
                "ReplaceableId" => replaceable = self.u32()?,
                "Path" => path = self.string()?,
                "AnimVisibilityGuide" => guide = self.string()?,
                "Visibility" => self.track(b"KPPV", Float, &mut tracks)?,
                _ => return self.unknown("ParticleEmitterPopcorn", t),
            }
        }
        let mut cw = Writer::new();
        self.write_node(&n, &mut cw);
        cw.f32(life);
        cw.f32(rate);
        cw.f32(speed);
        color.iter().for_each(|v| cw.f32(*v));
        cw.f32(alpha);
        cw.u32(replaceable);
        cw.bytes(&Fixed::new(&path, 260).0);
        cw.bytes(&Fixed::new(&guide, 260).0);
        tracks.write(&[b"KPPA", b"KPPE", b"KPPV", b"KPPL", b"KPPS"], &mut cw);
        sized(w, cw);
        Ok(())
    }

    fn ribbon(&mut self, w: &mut Writer) -> R<()> {
        let mut n = self.node(0x4000)?;
        let (mut above, mut below, mut alpha, mut color, mut life) = (0.0, 0.0, 1.0, [1.0; 3], 0.0);
        let (mut slot, mut rate, mut rows, mut columns, mut material, mut gravity) = (0, 0, 1, 1, 0, 0.0);
        let mut tracks = Tracks::default();
        while self.more()? {
            if self.node_field(&mut n)? {
                continue;
            }
            let is_static = self.is("static");
            let t = self.next()?;
            match t.text {
                "HeightAbove" => self.animated(is_static, b"KRHA", Float, &mut tracks, Self::f32, &mut above)?,
                "HeightBelow" => self.animated(is_static, b"KRHB", Float, &mut tracks, Self::f32, &mut below)?,
                "Alpha" => self.animated(is_static, b"KRAL", Float, &mut tracks, Self::f32, &mut alpha)?,
                "Color" => self.animated(is_static, b"KRCO", Vec3, &mut tracks, Self::color, &mut color)?,
                "TextureSlot" => self.animated(is_static, b"KRTX", Int, &mut tracks, Self::u32, &mut slot)?,
                "Visibility" => {
                    let mut ignored = 0.0;
                    self.animated(is_static, b"KRVS", Float, &mut tracks, Self::f32, &mut ignored)?;
                }
                "LifeSpan" => life = self.f32()?,
                "EmissionRate" => rate = self.u32()?,
                "Rows" => rows = self.u32()?,
                "Columns" => columns = self.u32()?,
                "MaterialID" => material = self.u32()?,
                "Gravity" => gravity = self.f32()?,
                _ => return self.unknown("RibbonEmitter", t),
            }
        }
        let mut rw = Writer::new();
        self.write_node(&n, &mut rw);
        rw.f32(above);
        rw.f32(below);
        rw.f32(alpha);
        color.iter().for_each(|v| rw.f32(*v));
        rw.f32(life);
        for v in [slot, rate, rows, columns, material] {
            rw.u32(v);
        }
        rw.f32(gravity);
        tracks.write(&[b"KRHA", b"KRHB", b"KRAL", b"KRCO", b"KRTX", b"KRVS"], &mut rw);
        sized(w, rw);
        Ok(())
    }

    fn camera(&mut self, w: &mut Writer) -> R<()> {
        let name = self.string()?;
        self.expect("{")?;
        let (mut position, mut target, mut fov, mut far, mut near) = ([0.0; 3], [0.0; 3], 0.0, 0.0, 0.0);
        // Reforged's: the size's top byte, and with 1 or 2 twelve bytes
        // the game reads past.
        let (mut variant, mut reserved) = (0u32, [0u32; 3]);
        let mut tracks = Tracks::default();
        // A value of its own, as a track of one key.
        let single = |p: &mut Self, tag: &[u8; 4], tracks: &mut Tracks| -> R<()> {
            let v = p.f32()?;
            let mut t = Writer::new();
            t.bytes(tag);
            t.u32(1);
            t.u32(0);
            t.i32(-1);
            t.i32(0);
            t.f32(v);
            tracks.0.push((*tag, t.into_bytes()));
            Ok(())
        };
        while self.more()? {
            let t = self.next()?;
            match t.text {
                "Position" => position = self.vec()?,
                "Variant" => variant = self.u32()?,
                "Reserved" => {
                    self.expect("{")?;
                    for r in &mut reserved {
                        *r = self.u32()?;
                    }
                    self.expect("}")?;
                }
                "Translation" => self.track(b"KCTR", Vec3, &mut tracks)?,
                "Rotation" => self.track(b"KCRL", Float, &mut tracks)?,
                "FieldOfView" => fov = self.f32()?,
                "FarClip" => far = self.f32()?,
                "NearClip" => near = self.f32()?,
                "Visibility" => self.track(b"KCVS", Float, &mut tracks)?,
                "FocusDistanceKeys" => self.track(b"IDUF", Float, &mut tracks)?,
                "FocalLengthKeys" => self.track(b"ELAF", Float, &mut tracks)?,
                "FStopKeys" => self.track(b"PTSF", Float, &mut tracks)?,
                "DOFDistance" => single(self, b"IDUF", &mut tracks)?,
                "FocalLength" => single(self, b"ELAF", &mut tracks)?,
                "FStop" => single(self, b"PTSF", &mut tracks)?,
                "Target" => {
                    self.expect("{")?;
                    while self.more()? {
                        let k = self.next()?;
                        match k.text {
                            "Position" => target = self.vec()?,
                            "Translation" => self.track(b"KTTR", Vec3, &mut tracks)?,
                            _ => return self.unknown("Camera's Target", k),
                        }
                    }
                }
                _ => return self.unknown("Camera", t),
            }
        }
        let mut cw = Writer::new();
        cw.bytes(&Fixed::new(&name, 80).0);
        position.iter().for_each(|v| cw.f32(*v));
        cw.f32(fov);
        cw.f32(far);
        cw.f32(near);
        if matches!(variant, 1 | 2) {
            reserved.iter().for_each(|v| cw.u32(*v));
        }
        target.iter().for_each(|v| cw.f32(*v));
        tracks.write(&[b"KCTR", b"KCRL", b"KTTR", b"KCVS", b"IDUF", b"ELAF", b"PTSF"], &mut cw);
        if variant > 255 {
            return self.err(format!("a camera's variant {variant}: 0 to 255"));
        }
        w.u32((cw.len() as u32 + 4) | variant << 24);
        w.bytes(&cw.into_bytes());
        Ok(())
    }

    fn event(&mut self, w: &mut Writer) -> R<()> {
        let mut n = self.node(0x400)?;
        let (mut global, mut times, mut track) = (-1i32, Vec::new(), false);
        while self.more()? {
            if self.node_field(&mut n)? {
                continue;
            }
            let t = self.next()?;
            match t.text {
                "EventTrack" => {
                    track = true;
                    self.count()?;
                    self.expect("{")?;
                    if self.is("GlobalSeqId") {
                        global = self.int()? as i32;
                    }
                    while self.more()? {
                        times.push(self.u32()?);
                    }
                }
                _ => return self.unknown("EventObject", t),
            }
        }
        self.write_node(&n, w);
        if track {
            w.bytes(b"KEVT");
            w.u32(times.len() as u32);
            w.i32(global);
            times.iter().for_each(|t| w.u32(*t));
        }
        Ok(())
    }

    fn collision(&mut self, w: &mut Writer) -> R<()> {
        let mut n = self.node(0x2000)?;
        let (mut shape, mut vertices, mut radius) = (0u32, Vec::new(), 0.0);
        while self.more()? {
            if self.node_field(&mut n)? {
                continue;
            }
            let t = self.next()?;
            match t.text {
                "Box" => shape = 0,
                "Plane" => shape = 1,
                "Sphere" => shape = 2,
                "Cylinder" => shape = 3,
                "ShapeType" => shape = self.u32()?,
                // A vertex of three numbers, or of x and y (the game's
                // version: `collision_layout`).
                "Vertices" => vertices = self.list(Self::numbers)?,
                "BoundsRadius" => radius = self.f32()?,
                _ => return self.unknown("CollisionShape", t),
            }
        }
        let (whole, part, has_radius) = crate::collision_layout(self.version, shape);
        self.write_node(&n, w);
        w.u32(shape);
        for i in 0..whole + part as usize {
            let v = vertices.get(i).cloned().unwrap_or_default();
            for k in 0..if i < whole { 3 } else { 2 } {
                w.f32(v.get(k).copied().unwrap_or(0.0));
            }
        }
        if has_radius {
            w.f32(radius);
        }
        Ok(())
    }

    fn facefx(&mut self, w: &mut Writer) -> R<()> {
        let name = self.string()?;
        self.expect("{")?;
        let mut path = String::new();
        while self.more()? {
            let t = self.next()?;
            match t.text {
                "Path" => path = self.string()?,
                _ => return self.unknown("FaceFX", t),
            }
        }
        w.bytes(&Fixed::new(&name, 80).0);
        w.bytes(&Fixed::new(&path, 260).0);
        Ok(())
    }

    fn bind_pose(&mut self, w: &mut Writer) -> R<()> {
        self.expect("{")?;
        self.expect("Matrices")?;
        let matrices = self.list(|p| {
            p.expect("{")?;
            let mut m = [0.0f32; 12];
            for v in &mut m {
                *v = p.f32()?;
            }
            p.expect("}")?;
            Ok(m)
        })?;
        self.expect("}")?;
        w.u32(matrices.len() as u32);
        matrices.iter().flatten().for_each(|v| w.f32(*v));
        Ok(())
    }

    fn glider(&mut self, w: &mut Writer) -> R<()> {
        self.expect("{")?;
        self.expect("GeosetId")?;
        w.u32(self.u32()?);
        self.expect("}")
    }
}

struct LayerTexture {
    id: u32,
    slot: Option<u32>,
    /// `KMTF`, when it's animated.
    track: Option<Vec<u8>>,
}

struct LayerData {
    filter: u32,
    shading: u32,
    textures: Vec<LayerTexture>,
    animation: u32,
    coord: u32,
    alpha: f32,
    emissive: f32,
    fresnel_color: [f32; 3],
    fresnel_opacity: f32,
    fresnel_team: f32,
    shader: u32,
    /// From 1100, the texture field every version has (the textures by
    /// slot say which): 0 in the game's files.
    legacy_texture: u32,
    tracks: Tracks,
}

impl LayerData {
    /// The fields every version has.
    fn head(&self, w: &mut Writer, texture: u32) {
        w.u32(self.filter);
        w.u32(self.shading);
        w.u32(texture);
        w.u32(self.animation);
        w.u32(self.coord);
        w.f32(self.alpha);
    }

    fn fresnel(&self, w: &mut Writer) {
        self.fresnel_color.iter().for_each(|v| w.f32(*v));
        w.f32(self.fresnel_opacity);
        w.f32(self.fresnel_team);
    }
}

/// A shader by its name (any case): 0 SD, 1 HD, 2 SD on HD, 24
/// crystal; SD for another.
fn shader_of(name: &str) -> u32 {
    // (Up to a fixed field's rest, if any.)
    let name = name.split(|c: char| (0xF0000..0xF0100).contains(&(c as u32))).next().unwrap_or("");
    [("Shader_SD_Legacy", 0), ("Shader_HD_DefaultUnit", 1), ("Shader_SD_FixedFunction", 2), ("Shader_HD_Crystal", 24)]
        .iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(name))
        .map_or(0, |(_, s)| *s)
}

fn shader_name(shader: u32) -> &'static str {
    match shader {
        1 => "Shader_HD_DefaultUnit",
        2 => "Shader_SD_FixedFunction",
        24 => "Shader_HD_Crystal",
        _ => "Shader_SD_Legacy",
    }
}

#[path = "mdl.write.rs"]
mod write;
pub use write::{stops_at, to_mdl};

#[cfg(test)]
#[path = "mdl.test.rs"]
mod tests;

/// Highlighting of a model's text, line by line as MDL is written: a
/// section or a block of keys (a line's first word, the line ending in
/// `{`: `Geoset {`, `Bone "Root" {`, `Translation 3 {`) a keyword, as
/// `static` is; a field (a line's first word, its value after it:
/// `FilterMode Blend,`, `Interval { 0, 1000 },`) a property; a word
/// alone on its line (a flag: `Unshaded,`, `NonLooping,`; a track's
/// interpolation: `Hermite,`) and a value's word (`Blend`) an enum
/// member; numbers (a key's frame `100:` too), strings and `//`
/// comments as they are.
pub fn semantic_tokens(src: &str) -> Vec<parser_rs::semantic::SemanticToken> {
    use parser_rs::semantic::{Modifiers, SemanticToken, SemanticType as T};
    let mut out = Vec::new();
    for (i, line) in parser_rs::lines::lines(src).enumerate() {
        let chars: Vec<char> = line.chars().collect();
        // Words, strings and comments of the line, by column (from 0).
        let mut words: Vec<(usize, usize, T)> = Vec::new();
        let mut c = 0;
        while c < chars.len() {
            let ch = chars[c];
            if ch == '/' && chars.get(c + 1) == Some(&'/') {
                words.push((c, chars.len(), T::Comment));
                break;
            } else if ch == '"' {
                let start = c;
                c += 1;
                while c < chars.len() && chars[c] != '"' {
                    c += 1;
                }
                c = (c + 1).min(chars.len());
                words.push((start, c, T::String));
            } else if ch.is_whitespace() || matches!(ch, ',' | '{' | '}' | ':') {
                c += 1;
            } else {
                let start = c;
                while c < chars.len() && !(chars[c].is_whitespace() || matches!(chars[c], ',' | '{' | '}' | ':' | '"')) && !(chars[c] == '/' && chars.get(c + 1) == Some(&'/')) {
                    c += 1;
                }
                let word: String = chars[start..c].iter().collect();
                let number = word.parse::<f64>().is_ok() || word.eq_ignore_ascii_case("nan") || word.eq_ignore_ascii_case("inf") || word.eq_ignore_ascii_case("-inf");
                words.push((start, c, if number { T::Number } else { T::Variable }));
            }
        }
        let code_end = words.iter().find(|w| w.2 == T::Comment).map_or(chars.len(), |w| w.0);
        let opens = chars[..code_end].iter().rev().find(|c| !c.is_whitespace()) == Some(&'{');
        let mut first = true;
        let mut after_static = false;
        let alone = words.iter().filter(|w| w.2 != T::Comment).count() == 1;
        for (start, end, ty) in words {
            let ty = match ty {
                T::Variable if first || after_static => {
                    let word: String = chars[start..end].iter().collect();
                    if first && word == "static" {
                        after_static = true;
                        first = false;
                        out.push(SemanticToken::new(i + 1, start + 1, end + 1, T::Keyword, Modifiers::NONE));
                        continue;
                    }
                    after_static = false;
                    if opens { T::Keyword } else if alone { T::EnumMember } else { T::Property }
                }
                T::Variable => T::EnumMember,
                other => other,
            };
            if ty != T::Comment {
                first = false;
            }
            out.push(SemanticToken::new(i + 1, start + 1, end + 1, ty, Modifiers::NONE));
        }
    }
    out
}

/// [`semantic_tokens`] in the editor's wire format.
pub fn encoded_semantic_tokens(src: &str) -> Vec<u32> {
    let src = src.strip_prefix('\u{FEFF}').unwrap_or(src);
    parser_rs::semantic::encode(semantic_tokens(src), src)
}
