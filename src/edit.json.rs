//! Operations as JSON (`edit::json::op`), for the MCP tool and the model
//! viewer alike: `{"op": "rig", "geoset": 0, "vertices": [1, 2], "bones":
//! ["Root"]}`. A field left out (or `null`) is left as it is.

use serde_json::Value;

use crate::Model;
use crate::edit::{FILTER_MODES, Op};

pub fn number(o: &Value, key: &str) -> Result<Option<f64>, String> {
    match o.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v.as_f64().map(Some).ok_or(format!("`{key}`: a number")),
    }
}

pub fn index(o: &Value, key: &str) -> Result<Option<u32>, String> {
    match number(o, key)? {
        Some(n) if n >= 0.0 && n.fract() == 0.0 && n <= u32::MAX as f64 => Ok(Some(n as u32)),
        Some(n) => Err(format!("`{key}`: {n} isn't a whole number from 0")),
        None => Ok(None),
    }
}

pub fn need(o: &Value, key: &str) -> Result<usize, String> {
    index(o, key)?.map(|n| n as usize).ok_or(format!("`{key}` is needed"))
}

pub fn flag(o: &Value, key: &str) -> Result<Option<bool>, String> {
    match o.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v.as_bool().map(Some).ok_or(format!("`{key}`: true or false")),
    }
}

pub fn string(o: &Value, key: &str) -> Result<Option<String>, String> {
    match o.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v.as_str().map(|s| Some(s.to_string())).ok_or(format!("`{key}`: a string")),
    }
}

pub fn point(o: &Value, key: &str) -> Result<Option<[f32; 3]>, String> {
    match numbers(o, key)? {
        None => Ok(None),
        Some(v) => <[f32; 3]>::try_from(v.as_slice()).map(Some).map_err(|_| format!("`{key}`: [x, y, z]")),
    }
}

/// `vertices`: "all", [indices], {"min": [..], "max": [..]} or {"of": "Bone"}.
pub fn vertices(o: &Value) -> Result<crate::edit::Vertices, String> {
    use crate::edit::Vertices;
    let why = "`vertices`: \"all\", a list of indices, {\"min\": [x, y, z], \"max\": [x, y, z]} or {\"of\": a bone's name}";
    Ok(match o.get("vertices") {
        None => return Err(why.into()),
        Some(Value::String(s)) if s == "all" => Vertices::All,
        Some(Value::Array(a)) => Vertices::Indices(a.iter().map(|v| v.as_u64().map(|n| n as usize).ok_or(why)).collect::<Result<_, _>>()?),
        Some(v @ Value::Object(m)) if m.contains_key("of") => Vertices::Of(string(v, "of")?.ok_or(why)?),
        Some(v @ Value::Object(_)) => Vertices::Box { min: point(v, "min")?.ok_or(why)?, max: point(v, "max")?.ok_or(why)? },
        Some(_) => return Err(why.into()),
    })
}

/// `bones`: names, or {"name", "weight"} each.
fn rig_bones(o: &Value) -> Result<Vec<(String, Option<f32>)>, String> {
    let why = "`bones`: a list of names, or of {\"name\": ..., \"weight\": ...}";
    o.get("bones")
        .and_then(Value::as_array)
        .ok_or(why)?
        .iter()
        .map(|b| match b {
            Value::String(s) => Ok((s.clone(), None)),
            Value::Object(_) => Ok((string(b, "name")?.ok_or(why)?, number(b, "weight")?.map(|w| w as f32))),
            _ => Err(why.to_string()),
        })
        .collect()
}

fn track(o: &Value) -> Result<crate::edit::TrackKind, String> {
    let t = string(o, "track")?.ok_or("`track` is needed: translation, rotation or scaling")?;
    crate::edit::TrackKind::from_name(&t).ok_or(format!("track {t:?}: translation, rotation or scaling"))
}

fn frame(o: &Value) -> Result<i32, String> {
    let n = number(o, "frame")?.ok_or("`frame` is needed")?;
    if n.fract() != 0.0 || n.abs() > i32::MAX as f64 {
        return Err(format!("`frame`: {n} isn't a whole number"));
    }
    Ok(n as i32)
}

pub fn numbers(o: &Value, key: &str) -> Result<Option<Vec<f32>>, String> {
    match o.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Array(a)) => a.iter().map(|v| v.as_f64().map(|n| n as f32).ok_or(format!("`{key}`: numbers"))).collect::<Result<Vec<_>, _>>().map(Some),
        Some(_) => Err(format!("`{key}`: a list of numbers")),
    }
}

/// `n` numbers of `key`.
fn fixed_numbers<const N: usize>(o: &Value, key: &str) -> Result<Option<[f32; N]>, String> {
    match numbers(o, key)? {
        None => Ok(None),
        Some(v) => <[f32; N]>::try_from(v.as_slice()).map(Some).map_err(|_| format!("`{key}`: {N} numbers")),
    }
}

/// A particle emitter's fields (`set_emitter`).
fn emitter_fields(o: &Value) -> Result<crate::edit::EmitterFields, String> {
    use crate::edit::EMITTER_FILTER_MODES;
    let f = |k: &str| number(o, k).map(|n| n.map(|n| n as f32));
    let u = |k: &str| index(o, k);
    let cells = |k: &str| -> Result<Option<[u32; 3]>, String> { Ok(fixed_numbers::<3>(o, k)?.map(|v| v.map(|x| x.max(0.0) as u32))) };
    let colors = match o.get("colors") {
        None | Some(Value::Null) => None,
        Some(Value::Array(a)) if a.len() == 3 => {
            let mut out = [[0.0f32; 3]; 3];
            for (i, c) in a.iter().enumerate() {
                let c = c.as_array().filter(|c| c.len() == 3).ok_or("`colors`: three [red, green, blue], 0 to 1")?;
                for (k, x) in c.iter().enumerate() {
                    out[i][k] = x.as_f64().ok_or("`colors`: numbers")? as f32;
                }
            }
            Some(out)
        }
        Some(_) => return Err("`colors`: three [red, green, blue], 0 to 1".into()),
    };
    let filter_mode = match o.get("filter_mode") {
        Some(Value::String(s)) => Some(EMITTER_FILTER_MODES.iter().position(|m| m.eq_ignore_ascii_case(s)).ok_or(format!("filter mode {s:?}: {}", EMITTER_FILTER_MODES.join(", ")))? as u32),
        _ => u("filter_mode")?,
    };
    let head_or_tail = match o.get("head_or_tail") {
        Some(Value::String(s)) => Some(["head", "tail", "both"].iter().position(|m| m.eq_ignore_ascii_case(s)).ok_or("`head_or_tail`: head, tail or both")? as u32),
        _ => u("head_or_tail")?,
    };
    Ok(crate::edit::EmitterFields {
        speed: f("speed")?,
        variation: f("variation")?,
        latitude: f("latitude")?,
        gravity: f("gravity")?,
        life_span: f("life_span")?,
        emission_rate: f("emission_rate")?,
        width: f("width")?,
        length: f("length")?,
        filter_mode,
        rows: u("rows")?,
        columns: u("columns")?,
        head_or_tail,
        tail_length: f("tail_length")?,
        time_middle: f("time_middle")?,
        colors,
        alphas: fixed_numbers::<3>(o, "alphas")?.map(|v| v.map(|x| x.clamp(0.0, 255.0) as u8)),
        scaling: fixed_numbers::<3>(o, "scaling")?,
        head_intervals: cells("head_intervals")?,
        head_decay_intervals: cells("head_decay_intervals")?,
        tail_intervals: cells("tail_intervals")?,
        tail_decay_intervals: cells("tail_decay_intervals")?,
        texture: u("texture")?,
        squirt: flag(o, "squirt")?,
        priority_plane: number(o, "priority_plane")?.map(|n| n as i32),
        replaceable_id: u("replaceable_id")?,
        unshaded: flag(o, "unshaded")?,
        unfogged: flag(o, "unfogged")?,
        sort_far_z: flag(o, "sort_far_z")?,
        line_emitter: flag(o, "line_emitter")?,
        model_space: flag(o, "model_space")?,
        xy_quad: flag(o, "xy_quad")?,
    })
}

/// An operation from its JSON: `{"op": "set_layer", "material": 0, ...}`
/// (the names and fields as wc3-mcp's `mdx_edit` says them). `other`
/// reads an import's other model of the operation (its `from`).
pub fn op(o: &Value, other: &dyn Fn(&Value) -> Result<Box<Model>, String>) -> Result<Op, String> {
    let f32_of = |k: &str| number(o, k).map(|n| n.map(|n| n as f32));
    Ok(match o.get("op").and_then(Value::as_str).ok_or("each operation needs `op`")? {
        "set_model" => Op::SetModel { name: string(o, "name")?, blend_time: index(o, "blend_time")? },
        "set_texture" => Op::SetTexture { index: need(o, "index")?, path: string(o, "path")?, replaceable_id: index(o, "replaceable_id")?, wrap_width: flag(o, "wrap_width")?, wrap_height: flag(o, "wrap_height")? },
        "set_material" => Op::SetMaterial { index: need(o, "index")?, priority_plane: number(o, "priority_plane")?.map(|n| n as i32) },
        "set_layer" => {
            let filter_mode = match o.get("filter_mode") {
                Some(Value::String(s)) => Some(FILTER_MODES.iter().position(|m| m.eq_ignore_ascii_case(s)).ok_or(format!("filter mode {s:?}: {}", FILTER_MODES.join(", ")))? as u32),
                _ => index(o, "filter_mode")?,
            };
            Op::SetLayer { material: need(o, "material")?, layer: need(o, "layer")?, filter_mode, texture: index(o, "texture")?, alpha: f32_of("alpha")?, unshaded: flag(o, "unshaded")?, two_sided: flag(o, "two_sided")?, texture_animation: number(o, "texture_animation")?.map(|n| n as i32) }
        }
        "add_texture" => Op::AddTexture { path: string(o, "path")?.unwrap_or_default(), replaceable_id: index(o, "replaceable_id")?.unwrap_or(0) },
        "add_material" => Op::AddMaterial { like: index(o, "like")?.map(|i| i as usize), texture: index(o, "texture")?.unwrap_or(0) },
        "add_layer" => {
            let filter_mode = match o.get("filter_mode") {
                Some(Value::String(s)) => FILTER_MODES.iter().position(|m| m.eq_ignore_ascii_case(s)).ok_or(format!("filter mode {s:?}: {}", FILTER_MODES.join(", ")))? as u32,
                _ => index(o, "filter_mode")?.unwrap_or(0),
            };
            Op::AddLayer { material: need(o, "material")?, texture: index(o, "texture")?.ok_or("`texture` is needed")?, filter_mode }
        }
        "delete_layer" => Op::DeleteLayer { material: need(o, "material")?, layer: need(o, "layer")? },
        "set_geoset_material" => Op::SetGeosetMaterial { geoset: need(o, "geoset")?, material: need(o, "material")? },
        "set_geoset_alpha" => Op::SetGeosetAlpha { geoset: need(o, "geoset")?, frame: number(o, "frame")?.map(|f| f.round() as i32), alpha: number(o, "alpha")?.ok_or("`alpha` is needed (0 hidden, 1 shown)")? as f32 },
        "delete_geoset_alpha_key" => Op::DeleteGeosetAlphaKey { geoset: need(o, "geoset")?, frame: number(o, "frame")?.ok_or("`frame` is needed")?.round() as i32 },
        "set_emitter" => Op::SetEmitter { name: string(o, "name")?.ok_or("`name` is needed")?, set: Box::new(emitter_fields(o)?) },
        "set_ribbon" => Op::SetRibbon {
            name: string(o, "name")?.ok_or("`name` is needed")?,
            set: crate::edit::RibbonFields {
                height_above: number(o, "height_above")?.map(|n| n as f32),
                height_below: number(o, "height_below")?.map(|n| n as f32),
                alpha: number(o, "alpha")?.map(|n| n as f32),
                color: fixed_numbers::<3>(o, "color")?,
                life_span: number(o, "life_span")?.map(|n| n as f32),
                texture_slot: index(o, "texture_slot")?,
                emission_rate: index(o, "emission_rate")?,
                rows: index(o, "rows")?,
                columns: index(o, "columns")?,
                material: index(o, "material")?,
                gravity: number(o, "gravity")?.map(|n| n as f32),
            },
        },
        "set_light" => {
            let kind = match o.get("kind") {
                Some(Value::String(s)) => Some(crate::edit::LIGHT_KINDS.iter().position(|m| m.eq_ignore_ascii_case(s)).ok_or(format!("light kind {s:?}: {}", crate::edit::LIGHT_KINDS.join(", ")))? as u32),
                _ => index(o, "kind")?,
            };
            let n = |k: &str| number(o, k).map(|n| n.map(|n| n as f32));
            Op::SetLight {
                name: string(o, "name")?.ok_or("`name` is needed")?,
                set: crate::edit::LightFields {
                    kind,
                    attenuation_start: n("attenuation_start")?,
                    attenuation_end: n("attenuation_end")?,
                    color: fixed_numbers::<3>(o, "color")?,
                    intensity: n("intensity")?,
                    ambient_color: fixed_numbers::<3>(o, "ambient_color")?,
                    ambient_intensity: n("ambient_intensity")?,
                    shadows: flag(o, "shadows")?,
                    shadow_intensity: n("shadow_intensity")?,
                    shadow_start: n("shadow_start")?,
                    shadow_end: n("shadow_end")?,
                    falloff: fixed_numbers::<3>(o, "falloff")?,
                },
            }
        }
        "set_attachment" => Op::SetAttachment {
            name: string(o, "name")?.ok_or("`name` is needed")?,
            rename: string(o, "rename")?,
            path: string(o, "path")?,
            // `null`: at the top.
            parent: match o.get("parent") {
                Some(Value::Null) => Some(String::new()),
                _ => string(o, "parent")?,
            },
            pivot: point(o, "pivot")?,
        },
        "add_attachment" => Op::AddAttachment { name: string(o, "name")?.ok_or("`name` is needed")?, parent: string(o, "parent")?, pivot: point(o, "pivot")?.unwrap_or([0.0; 3]), path: string(o, "path")?.unwrap_or_default() },
        "set_camera" => {
            let n = |k: &str| number(o, k).map(|n| n.map(|n| n as f32));
            Op::SetCamera { name: string(o, "name")?.ok_or("`name` is needed")?, rename: string(o, "rename")?, position: point(o, "position")?, target: point(o, "target")?, field_of_view: n("field_of_view")?, near: n("near")?, far: n("far")? }
        }
        "add_camera" => {
            let n = |k: &str, d: f32| number(o, k).map(|n| n.map_or(d, |n| n as f32));
            Op::AddCamera {
                name: string(o, "name")?.ok_or("`name` is needed")?,
                like: string(o, "like")?,
                position: point(o, "position")?.unwrap_or([200.0, 0.0, 100.0]),
                target: point(o, "target")?.unwrap_or([0.0, 0.0, 50.0]),
                field_of_view: n("field_of_view", 0.7853982)?,
                near: n("near", 16.0)?,
                far: n("far", 2000.0)?,
            }
        }
        "delete_camera" => Op::DeleteCamera { name: string(o, "name")?.ok_or("`name` is needed")? },
        "delete_node" => Op::DeleteNode { name: string(o, "name")?.ok_or("`name` is needed")?, rebind: flag(o, "rebind")?.unwrap_or(false) },
        "add_sequence" => Op::AddSequence {
            name: string(o, "name")?.ok_or("`name` is needed")?,
            start: index(o, "start")?,
            length: index(o, "length")?,
            copy_of: index(o, "copy_of")?.map(|i| i as usize),
            looping: flag(o, "looping")?,
            move_speed: number(o, "move_speed")?.map(|n| n as f32),
            rarity: number(o, "rarity")?.map(|n| n as f32),
        },
        "add_light" => Op::AddLight { name: string(o, "name")?.ok_or("`name` is needed")?, parent: string(o, "parent")?, pivot: point(o, "pivot")?.unwrap_or([0.0; 3]), like: string(o, "like")? },
        "add_ribbon" => Op::AddRibbon { name: string(o, "name")?.ok_or("`name` is needed")?, parent: string(o, "parent")?, pivot: point(o, "pivot")?.unwrap_or([0.0; 3]), like: string(o, "like")? },
        "add_emitter" => Op::AddEmitter { name: string(o, "name")?.ok_or("`name` is needed")?, parent: string(o, "parent")?, pivot: point(o, "pivot")?.unwrap_or([0.0; 3]), like: string(o, "like")? },
        "set_sequence" => Op::SetSequence { index: need(o, "index")?, name: string(o, "name")?, start: index(o, "start")?, end: index(o, "end")?, move_speed: f32_of("move_speed")?, rarity: f32_of("rarity")?, looping: flag(o, "looping")? },
        "delete_sequence" => Op::DeleteSequence { index: need(o, "index")? },
        "rename_node" => Op::RenameNode { name: string(o, "name")?.ok_or("`name` is needed")?, to: string(o, "to")?.ok_or("`to` is needed")? },
        "delete_geoset" => Op::DeleteGeoset { index: need(o, "index")? },
        "recalculate_extents" => Op::RecalculateExtents,
        "add_texture_animation" => Op::AddTextureAnimation { like: index(o, "like")?.map(|i| i as usize) },
        "delete_texture_animation" => Op::DeleteTextureAnimation { index: need(o, "index")? },
        "set_texture_animation_key" => {
            let track = track(o)?;
            // A rotation as degrees about Z, or a quaternion.
            let value = match (track, o.get("angle").and_then(Value::as_f64)) {
                (crate::edit::TrackKind::Rotation, Some(deg)) => {
                    let h = (deg as f32).to_radians() / 2.0;
                    vec![0.0, 0.0, h.sin(), h.cos()]
                }
                _ => numbers(o, "value")?.ok_or("`value` is needed (or `angle`, degrees, for a rotation)")?,
            };
            Op::SetTextureAnimationKey { index: need(o, "index")?, track, frame: frame(o)?, value, in_tan: numbers(o, "in_tan")?, out_tan: numbers(o, "out_tan")? }
        }
        "delete_texture_animation_key" => Op::DeleteTextureAnimationKey { index: need(o, "index")?, track: track(o)?, frame: frame(o)? },
        "set_texture_animation_track" => {
            let interpolation = match o.get("interpolation") {
                Some(Value::String(s)) => Some(crate::edit::INTERPOLATIONS.iter().position(|m| m.eq_ignore_ascii_case(s)).ok_or(format!("interpolation {s:?}: {}", crate::edit::INTERPOLATIONS.join(", ")))? as u32),
                _ => index(o, "interpolation")?,
            };
            Op::SetTextureAnimationTrack { index: need(o, "index")?, track: track(o)?, interpolation, global_sequence: number(o, "global_sequence")?.map(|n| n as i32) }
        }
        "set_key" => Op::SetKey { node: string(o, "node")?.ok_or("`node` is needed")?, track: track(o)?, frame: frame(o)?, value: numbers(o, "value")?.ok_or("`value` is needed")?, in_tan: numbers(o, "in_tan")?, out_tan: numbers(o, "out_tan")? },
        "delete_key" => Op::DeleteKey { node: string(o, "node")?.ok_or("`node` is needed")?, track: track(o)?, frame: frame(o)? },
        "set_track" => {
            let interpolation = match o.get("interpolation") {
                Some(Value::String(s)) => Some(crate::edit::INTERPOLATIONS.iter().position(|m| m.eq_ignore_ascii_case(s)).ok_or(format!("interpolation {s:?}: {}", crate::edit::INTERPOLATIONS.join(", ")))? as u32),
                _ => index(o, "interpolation")?,
            };
            Op::SetTrack { node: string(o, "node")?.ok_or("`node` is needed")?, track: track(o)?, interpolation, global_sequence: number(o, "global_sequence")?.map(|n| n as i32) }
        }
        "add_bone" => Op::AddBone { name: string(o, "name")?.ok_or("`name` is needed")?, parent: string(o, "parent")?, pivot: point(o, "pivot")?.unwrap_or([0.0; 3]) },
        "set_parent" => Op::SetParent { node: string(o, "node")?.ok_or("`node` is needed")?, parent: string(o, "parent")? },
        "set_pivot" => Op::SetPivot { node: string(o, "node")?.ok_or("`node` is needed")?, pivot: point(o, "pivot")?.ok_or("`pivot` is needed")? },
        "rig" => Op::Rig { geoset: need(o, "geoset")?, vertices: vertices(o)?, bones: rig_bones(o)? },
        "import_geoset" => {
            let bones = match o.get("bones") {
                None | Some(Value::Null) => crate::edit::BoneMatch::ByName { add_missing: false },
                Some(Value::String(s)) if s == "by_name" => crate::edit::BoneMatch::ByName { add_missing: false },
                Some(Value::String(s)) if s == "add_missing" => crate::edit::BoneMatch::ByName { add_missing: true },
                Some(v @ Value::Object(_)) => crate::edit::BoneMatch::To(string(v, "to")?.ok_or("`bones`: \"by_name\", \"add_missing\" or {\"to\": a bone}")?),
                Some(_) => return Err("`bones`: \"by_name\", \"add_missing\" or {\"to\": a bone}".into()),
            };
            Op::ImportGeoset { from: other(o)?, geoset: need(o, "geoset")?, bones }
        }
        "transform_vertices" => {
            let scale = match o.get("scale") {
                Some(Value::Number(n)) => [n.as_f64().unwrap_or(1.0) as f32; 3],
                _ => point(o, "scale")?.unwrap_or([1.0; 3]),
            };
            Op::TransformVertices { geoset: need(o, "geoset")?, vertices: vertices(o)?, about: point(o, "about")?, scale, rotate: point(o, "rotate")?.unwrap_or([0.0; 3]), translate: point(o, "translate")?.unwrap_or([0.0; 3]) }
        }
        "delete_vertices" => Op::DeleteVertices { geoset: need(o, "geoset")?, vertices: vertices(o)? },
        "split_geoset" => Op::SplitGeoset { geoset: need(o, "geoset")?, vertices: vertices(o)? },
        "add_team_color" => Op::AddTeamColor { geoset: need(o, "geoset")?, vertices: if o.get("vertices").is_some_and(|v| !v.is_null()) { Some(vertices(o)?) } else { None } },
        "flip_normals" => Op::FlipNormals { geoset: index(o, "geoset")?.map(|g| g as usize), faces: flag(o, "faces")?.unwrap_or(false) },
        "recalculate_normals" => Op::RecalculateNormals { geoset: index(o, "geoset")?.map(|g| g as usize), angle: number(o, "angle")?.unwrap_or(45.0) as f32 },
        "import_sequence" => {
            let from = other(o)?;
            let sequence = match o.get("sequence") {
                Some(Value::String(name)) => from.sequences().iter().position(|s| s.name.text().eq_ignore_ascii_case(name)).ok_or(format!("the other model has no animation {name:?}"))?,
                _ => need(o, "sequence")?,
            };
            Op::ImportSequence { from, sequence, name: string(o, "name")?, start: index(o, "start")? }
        }
        "delete_track" => Op::DeleteTrack { node: string(o, "node")?.ok_or("`node` is needed")?, track: track(o)? },
        "scale" => Op::Scale { factor: f32_of("factor")?.ok_or("`factor` is needed")? },
        "translate" => {
            let by = o.get("by").and_then(Value::as_array).filter(|a| a.len() == 3).ok_or("`by`: [x, y, z]")?;
            let mut v = [0.0; 3];
            for (i, n) in by.iter().enumerate() {
                v[i] = n.as_f64().ok_or("`by`: [x, y, z], numbers")? as f32;
            }
            Op::Translate { by: v }
        }
        other => return Err(format!("no operation {other:?}: set_model, set_texture, set_material, set_layer, set_sequence, delete_sequence, rename_node, delete_geoset, scale, translate, recalculate_extents, set_key, delete_key, set_track, delete_track, add_bone, set_parent, set_pivot, rig, import_geoset, import_sequence, split_geoset, add_team_color, flip_normals, recalculate_normals, transform_vertices, delete_vertices, add_texture, add_material, add_layer, delete_layer, set_geoset_material, set_geoset_alpha, delete_geoset_alpha_key, set_emitter, add_emitter, set_ribbon, add_ribbon, add_texture_animation, delete_texture_animation, set_texture_animation_key, delete_texture_animation_key, set_texture_animation_track, set_light, add_light, set_attachment, add_attachment, set_camera, add_camera, delete_camera, add_sequence, delete_node")),
    })
}

#[cfg(test)]
#[path = "edit.json.test.rs"]
mod tests;
