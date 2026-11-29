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
            Op::SetLayer { material: need(o, "material")?, layer: need(o, "layer")?, filter_mode, texture: index(o, "texture")?, alpha: f32_of("alpha")?, unshaded: flag(o, "unshaded")?, two_sided: flag(o, "two_sided")? }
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
        "set_sequence" => Op::SetSequence { index: need(o, "index")?, name: string(o, "name")?, start: index(o, "start")?, end: index(o, "end")?, move_speed: f32_of("move_speed")?, rarity: f32_of("rarity")?, looping: flag(o, "looping")? },
        "delete_sequence" => Op::DeleteSequence { index: need(o, "index")? },
        "rename_node" => Op::RenameNode { name: string(o, "name")?.ok_or("`name` is needed")?, to: string(o, "to")?.ok_or("`to` is needed")? },
        "delete_geoset" => Op::DeleteGeoset { index: need(o, "index")? },
        "recalculate_extents" => Op::RecalculateExtents,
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
        other => return Err(format!("no operation {other:?}: set_model, set_texture, set_material, set_layer, set_sequence, delete_sequence, rename_node, delete_geoset, scale, translate, recalculate_extents, set_key, delete_key, set_track, delete_track, add_bone, set_parent, set_pivot, rig, import_geoset, import_sequence, split_geoset, add_team_color, flip_normals, recalculate_normals, transform_vertices, delete_vertices, add_texture, add_material, add_layer, delete_layer, set_geoset_material, set_geoset_alpha, delete_geoset_alpha_key")),
    })
}

#[cfg(test)]
#[path = "edit.json.test.rs"]
mod tests;
