//! A model as a page draws it: its geosets with their layers (each a
//! texture's index, as the caller numbers them), its animation baked
//! (`anim`), its particles (`particles`); and the binary form a page
//! reads it in ([`encode_objects`]: the wc3-rs editor's `OBJECTS`
//! message's body, decoded by its `protocol.js`). Nothing here reads
//! files: the caller gives each texture's index ([`draw`]'s `texture`),
//! the World Editor and the extension's model viewer from the game's
//! files (wc3-rs editor `placed::load_parsed`), WarRaft's viewer from its
//! asset store (the pictures loaded by the page).


use crate::Chunk;

#[path = "view.anim.rs"]
pub mod anim;
#[path = "view.lights.rs"]
pub mod lights;
#[path = "view.particles.rs"]
pub mod particles;

#[cfg(test)]
#[path = "view.test.rs"]
mod tests;

/// A texture a layer is drawn with.
pub mod texture {
    /// The player's colour (replaceable 1).
    pub const TEAM_COLOR: i32 = -1;
    /// Not drawn: a replaceable texture nothing gives.
    pub const NONE: i32 = -2;
}

#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    /// An index into [`Objects::textures`], or [`texture`]'s.
    pub texture: i32,
    /// The file's filter mode (0 none ... 6 modulate 2x), one without a
    /// name (above 6) as none: the game draws it so (0x6F5103F0 turns a
    /// layer's mode into its own: 0, 1, 2, 3 and 4 both additive, 5, 6;
    /// any other 0, opaque).
    pub filter_mode: u32,
    pub shading: u32,
    pub alpha: f32,
    /// Reforged's HD layer (its textures by slot, more than a diffuse
    /// one): its normal map, ORM (occlusion, roughness, metalness; its
    /// alpha where team colour goes), emissive, team colour and
    /// reflections (an environment map) textures, each as
    /// [`texture`](Self::texture) ([`texture::NONE`] for none).
    pub hd: bool,
    pub normal: i32,
    pub orm: i32,
    pub emissive: i32,
    pub team: i32,
    pub reflections: i32,
    /// Its texture animation's index (`TXAN`), or -1.
    pub texture_animation: i32,
    /// Its texture team glow (replaceable 2): the game's
    /// `TeamGlow00`'s shape in the player's colour.
    pub glow: bool,
    /// Its texture at each frame baked (as [`texture`](Self::texture)),
    /// when it changes (`KMTF`); empty: always that one.
    pub flipbook: Vec<i32>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Geoset {
    pub positions: Vec<f32>,
    pub normals: Vec<f32>,
    pub uvs: Vec<f32>,
    pub indices: Vec<u16>,
    pub layers: Vec<Layer>,
    /// Each vertex's bones and weights (`anim::skin`), when the model's
    /// bones are baked.
    pub skin: Vec<u8>,
    /// Its index in the model: its colour's texel (`anim::Baked`).
    pub index: u32,
    /// Reforged's tangents (`TANG`), four a vertex (the fourth the
    /// bitangent's sign); none without them.
    pub tangents: Vec<f32>,
    /// `Unselectable` (its selection flag 4): the game's rays (what a unit
    /// stands on, a click) go through it.
    pub unselectable: bool,
}

/// A model and where it stands.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Model {
    pub path: String,
    pub geosets: Vec<Geoset>,
    /// The box of its vertices, the model's units.
    pub min: [f32; 3],
    pub max: [f32; 3],
    /// Each one placed, [`INSTANCE`] floats: x, y, z (cells, layers),
    /// angle (radians), scale x, y, z (of the model's units to cells),
    /// tint r, g, b, the player's colour r, g, b (0-1), kind (0 doodad, 1
    /// destructable, 2 unit, 3 item), its index in its file, picked (0
    /// or 1), its turn about y and about x (radians: the game's pitch and
    /// roll, after the angle about z), where in its animation's loop it
    /// is (0-1 of it, past the time), 0.
    pub instances: Vec<f32>,
    pub error: String,
    /// Its `Stand`, baked (`anim::bake`); `None` when nothing moves.
    pub anim: Option<anim::Baked>,
    /// Its particle emitters (`particles::emitters`).
    pub emitters: Vec<particles::Emitter>,
    /// Its ribbons (`particles::ribbons`).
    pub ribbons: Vec<particles::Ribbon>,
    /// What lights what's around it (`lights::lights`).
    pub lights: Vec<lights::Light>,
}

/// Floats per instance.
pub const INSTANCE: usize = 20;

/// A texture, RGBA, rows top to bottom.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Texture {
    pub path: String,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
    pub error: String,
}


/// The model `m` as a page draws it (`path` its name): `texture` gives a
/// texture's index for a path (the caller's: each once), `replaceable`
/// the files of its replaceable textures by id (a tree's, a cliff's);
/// its `Stand` baked (as `rate` says, `layers` played over it), its
/// particles.
pub fn draw(path: &str, m: &crate::Model, replaceable: &[(u32, String)], texture: &mut dyn FnMut(&str) -> i32, rate: anim::Rate, layers: &[anim::Layer]) -> Model {
    let mut model = Model { path: path.to_string(), ..Default::default() };
    let m = m.clone();
    let texs: Vec<i32> = m
        .textures()
        .iter()
        .map(|t| match t.replaceable_id {
            0 => texture(&t.path.text()),
            1 => texture::TEAM_COLOR,
            2 => texture("ReplaceableTextures\\TeamGlow\\TeamGlow00.blp"),
            id => match replaceable.iter().find(|(r, _)| *r == id) {
                Some((_, file)) => texture(file),
                None => texture::NONE,
            },
        })
        .collect();
    model.anim = anim::bake_layered(&m, rate, layers);
    model.emitters = particles::emitters(&m, &mut |id, replaceable| match replaceable {
        1 => texture::TEAM_COLOR,
        0 => texs.get(id as usize).copied().unwrap_or(texture::NONE),
        _ => texture::NONE,
    });
    model.ribbons = particles::ribbons(&m, &mut |id| texs.get(id as usize).copied().unwrap_or(texture::NONE));
    model.lights = lights::lights(&m);
    let slots = anim::Skeleton::of(&m).slots;
    let version = m.version();
    let texanims = m.texture_animations().len();
    // Those whose alpha changes: each its own after the texture animations.
    let fading = if model.anim.is_some() { anim::fading_layers(&m) } else { Vec::new() };
    let (mut min, mut max) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3]);
    // A geoset hidden all through Stand (its alpha 0 in every frame
    // baked, or at its start when nothing is): not drawn.
    let hidden = |gi: usize| match &model.anim {
        Some(a) => {
            let row = a.bones as usize * anim::BONE + a.geosets as usize * 4;
            (0..a.frames as usize).all(|f| a.matrices[f * row + a.bones as usize * anim::BONE + gi * 4 + 3] <= 0.0)
        }
        None => !m.shown(gi, "Stand"),
    };
    let skinned = model.anim.as_ref().is_some_and(|a| a.bones > 0);
    for (gi, g) in m.geosets().iter().enumerate() {
        // Reforged's models have each part at four levels of detail (LOD 0
        // the closest): only the first drawn, as HiveWE does; the others
        // over it were four times the work.
        let far = g.lod.as_ref().is_some_and(|(lod, _)| *lod != 0);
        if far || hidden(gi) || g.uv_sets.is_empty() || g.uv_sets[0].len() != g.vertices.len() || g.normals.len() != g.vertices.len() {
            continue;
        }
        for v in &g.vertices {
            for k in 0..3 {
                min[k] = min[k].min(v[k]);
                max[k] = max[k].max(v[k]);
            }
        }
        // Which texture coordinates each layer takes (one it hasn't: the first).
        let sets: Vec<usize> = m.materials().get(g.material_id as usize).map_or(Vec::new(), |mat| {
            mat.layers.iter().map(|l| if g.uv_sets.get(l.coord_id as usize).is_some_and(|s| s.len() == g.vertices.len()) { l.coord_id as usize } else { 0 }).collect()
        });
        let layers: Vec<Layer> = m
            .materials()
            .get(g.material_id as usize)
            .map(|mat| {
                mat.layers
                    .iter()
                    .enumerate()
                    .map(|(li, l)| {
                        let fades = fading.iter().position(|f| f.material == g.material_id as usize && f.layer == li);
                        let slots = l.textures(version).unwrap_or_default();
                        let hd = slots.len() > 1;
                        // A replaceable texture of an HD layer (a tree's):
                        // its stand-in with the slot's suffix
                        // (`LordaeronFallTree_Diffuse`, `_Normal`, `_ORM`,
                        // `_Emissive`), as HiveWE takes it: the texture
                        // doesn't say which it is, its slot does.
                        let mut slot = |n: u32| -> i32 {
                            let Some(t) = slots.iter().find(|t| t.slot == n) else { return texture::NONE };
                            let rid = m.textures().get(t.texture_id as usize).map_or(0, |x| x.replaceable_id);
                            if let (true, Some((_, file)), Some(suffix)) = (hd && rid > 1, replaceable.iter().find(|(r, _)| *r == rid), ["_Diffuse", "_Normal", "_ORM", "_Emissive"].get(n as usize)) {
                                return texture(&format!("{}{suffix}.blp", strip_extension(file)));
                            }
                            texs.get(t.texture_id as usize).copied().unwrap_or(texture::NONE)
                        };
                        let diffuse = if hd { slot(0) } else { texs.get(l.diffuse(version) as usize).copied().unwrap_or(texture::NONE) };
                        Layer {
                            texture: diffuse,
                            filter_mode: if l.filter_mode > 6 { 0 } else { l.filter_mode },
                            shading: l.shading,
                            alpha: if fades.is_some() { 1.0 } else { l.alpha },
                            hd: slots.len() > 1,
                            normal: slot(1),
                            orm: slot(2),
                            emissive: slot(3),
                            team: slot(4),
                            reflections: slot(5),
                            texture_animation: if let Some(i) = fades { (texanims + i) as i32 } else if (l.texture_animation_id as usize) < texanims { l.texture_animation_id as i32 } else { -1 },
                            flipbook: if hd { Vec::new() } else { anim::flipbook(&m, l, rate, model.anim.as_ref().map_or(0, |a| a.frames as usize)).into_iter().map(|t| texs.get(t as usize).copied().unwrap_or(texture::NONE)).collect() },
                            glow: !hd && m.textures().get(l.diffuse(version) as usize).is_some_and(|t| t.replaceable_id == 2),
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        // The geoset once for each run of layers of the same coordinates: a
        // cave's rubble over its cliff has its own.
        let mut runs: Vec<(usize, Vec<Layer>)> = Vec::new();
        for (l, set) in layers.into_iter().zip(sets) {
            match runs.last_mut() {
                Some((s, run)) if *s == set => run.push(l),
                _ => runs.push((set, vec![l])),
            }
        }
        if runs.is_empty() {
            runs.push((0, Vec::new()));
        }
        let whole = Geoset {
            positions: g.vertices.iter().flatten().copied().collect(),
            normals: g.normals.iter().flatten().copied().collect(),
            uvs: Vec::new(),
            indices: g.faces.clone(),
            layers: Vec::new(),
            skin: if skinned { anim::skin(g, &slots, version) } else { Vec::new() },
            index: gi as u32,
            unselectable: g.selection_flags & 4 != 0,
            tangents: g.tangents.as_ref().filter(|t| t.len() == g.vertices.len()).map(|t| t.iter().flatten().copied().collect()).unwrap_or_default(),
        };
        model.geosets.extend(runs.into_iter().map(|(set, layers)| Geoset { uvs: g.uv_sets[set].iter().flatten().copied().collect(), layers, ..whole.clone() }));
    }
    // Nothing shown (a model of particles alone): nothing to draw yet,
    // and nothing to pick.
    if !model.geosets.is_empty() {
        (model.min, model.max) = (min, max);
    }
    model
}

fn strip_extension(path: &str) -> &str {
    let file_start = path.rfind(['\\', '/']).map_or(0, |i| i + 1);
    match path[file_start..].rfind('.') {
        Some(dot) => &path[..file_start + dot],
        None => path,
    }
}

/// `m` with the animation `chosen` its only one, named `Stand` (what's
/// baked and shows a geoset in). A flipbook on a global sequence is where
/// it'd be with the animations before it played in turn: a cinematic's
/// (`ArthasIllidanFight`) has its shadows' pictures on one of the whole
/// film's length, each scene's at its place there.
pub fn only(m: &crate::Model, chosen: Option<usize>) -> crate::Model {
    let mut out = m.clone();
    let before: u64 = m.sequences().iter().take(chosen.unwrap_or(0)).map(|s| u64::from(s.end.saturating_sub(s.start))).sum();
    for c in &mut out.chunks {
        if let Chunk::Materials(v) = c {
            v.iter_mut().flat_map(|mat| &mut mat.layers).for_each(|l| l.texture_track_on(m.version(), m.global_sequences(), before));
        }
    }
    for c in &mut out.chunks {
        if let Chunk::Sequences(v) = c {
            let picked: Vec<crate::Sequence> = chosen.and_then(|i| v.get(i).cloned()).into_iter().collect();
            *v = picked;
            if let Some(s) = v.first_mut() {
                s.name = crate::Fixed::new("Stand", 80);
            }
        }
    }
    out
}

/// `m` as its file has it, still: no animations, every geoset shown (no
/// geoset animations).
pub fn still(m: &crate::Model) -> crate::Model {
    let mut out = m.clone();
    out.chunks.retain(|c| !matches!(c, Chunk::Sequences(_) | Chunk::GeosetAnimations(_)));
    out
}

/// The `OBJECTS` message's body: textures added at `first_texture`,
/// models at `first_model` (0, 0: all anew), notes.
pub fn encode_objects(first_texture: u32, first_model: u32, textures: &[Texture], models: &[Model], notes: &[String]) -> Vec<u8> {
    let mut w = W(Vec::new());
    w.u32(first_texture);
    w.u32(first_model);
    w.u32(textures.len() as u32);
    for t in textures {
        w.string(&t.path);
        w.u32(t.width);
        w.u32(t.height);
        w.bytes(&t.rgba);
        w.string(&t.error);
    }
    w.u32(models.len() as u32);
    for m in models {
        w.string(&m.path);
        m.min.iter().chain(&m.max).for_each(|v| w.f32(*v));
        w.u32(m.geosets.len() as u32);
        for g in &m.geosets {
            w.f32s(&g.positions);
            w.f32s(&g.normals);
            w.f32s(&g.uvs);
            w.u16s(&g.indices);
            w.u32(g.layers.len() as u32);
            for l in &g.layers {
                w.u32(l.texture as u32);
                w.u32(l.filter_mode);
                w.u32(l.shading);
                w.f32(l.alpha);
                w.0.push(l.hd as u8 | (l.glow as u8) << 1);
                for t in [l.normal, l.orm, l.emissive, l.team, l.reflections, l.texture_animation] {
                    w.u32(t as u32);
                }
                w.u32(l.flipbook.len() as u32);
                l.flipbook.iter().for_each(|t| w.u32(*t as u32));
            }
            w.bytes(&g.skin);
            w.u32(g.index);
            w.f32s(&g.tangents);
        }
        w.f32s(&m.instances);
        w.string(&m.error);
        let a = m.anim.clone().unwrap_or_default();
        w.u32(a.bones);
        w.u32(a.geosets);
        w.u32(a.texanims);
        w.u32(a.frames);
        w.f32(a.fps);
        w.f32s(&a.matrices);
        w.u32(m.emitters.len() as u32);
        for e in &m.emitters {
            w.f32s(&e.params);
            w.f32s(&e.segments);
            w.f32s(&e.head);
            w.f32s(&e.tail);
            w.u32(e.texture as u32);
            w.f32(e.fps);
            w.f32s(&e.frames);
        }
        w.u32(m.ribbons.len() as u32);
        for r in &m.ribbons {
            w.f32s(&r.params);
            w.f32s(&r.color);
            w.u32(r.texture as u32);
            w.f32(r.fps);
            w.f32s(&r.frames);
        }
        w.u32(m.lights.len() as u32);
        for l in &m.lights {
            w.f32(l.fps);
            w.f32s(&l.frames);
        }
    }
    w.u32(notes.len() as u32);
    for n in notes {
        w.string(n);
    }
    w.0
}

/// Little-endian; an array its byte count first.
struct W(Vec<u8>);

impl W {
    fn u32(&mut self, v: u32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn f32(&mut self, v: f32) {
        self.0.extend_from_slice(&v.to_le_bytes());
    }
    fn bytes(&mut self, b: &[u8]) {
        self.u32(b.len() as u32);
        self.0.extend_from_slice(b);
    }
    fn string(&mut self, s: &str) {
        self.bytes(s.as_bytes());
    }
    fn f32s(&mut self, v: &[f32]) {
        self.u32((v.len() * 4) as u32);
        v.iter().for_each(|x| self.f32(*x));
    }
    fn u16s(&mut self, v: &[u16]) {
        self.u32((v.len() * 2) as u32);
        v.iter().for_each(|x| self.0.extend_from_slice(&x.to_le_bytes()));
    }
}
