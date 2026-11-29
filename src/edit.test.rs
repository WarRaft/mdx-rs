use super::*;
use crate::tests::model;

macro_rules! items_mut {
    ($model:expr, $variant:ident) => {
        $model.chunks.iter_mut().find_map(|c| if let Chunk::$variant(v) = c { Some(v) } else { None })
    };
}

#[test]
fn sets_fields_and_says_what() {
    let mut m = model(800);
    let said = apply(&mut m, &Op::SetLayer { material: 0, layer: 0, filter_mode: Some(2), texture: None, alpha: Some(0.5), unshaded: Some(true), two_sided: Some(true), texture_animation: None }).unwrap();
    assert!(said.contains("Blend"), "{said}");
    let l = &m.materials()[0].layers[0];
    assert_eq!((l.filter_mode, l.alpha, l.shading), (2, 0.5, 17));
    apply(&mut m, &Op::SetTexture { index: 0, path: Some("Textures\\Footman.blp".into()), replaceable_id: Some(0), wrap_width: Some(true), wrap_height: None }).unwrap();
    assert_eq!((m.textures()[0].path.text(), m.textures()[0].flags), ("Textures\\Footman.blp".to_string(), 1));
    apply(&mut m, &Op::SetSequence { index: 0, name: Some("Walk".into()), start: Some(100), end: None, move_speed: Some(270.0), rarity: None, looping: Some(false) }).unwrap();
    let s = &m.sequences()[0];
    assert_eq!((s.name.text().as_str(), s.start, s.end, s.flags), ("Walk", 100, 1000, 1));
    apply(&mut m, &Op::SetModel { name: Some("Mine".into()), blend_time: Some(300) }).unwrap();
    assert_eq!(m.info().unwrap().name.text(), "Mine");
    // Still writes and reads back.
    assert_eq!(crate::parse(&m.to_bytes().unwrap()).unwrap(), m);
}

#[test]
fn what_cant_be_done_changes_nothing() {
    let mut m = model(800);
    let was = m.clone();
    for op in [
        Op::SetLayer { material: 0, layer: 0, filter_mode: None, texture: Some(5), alpha: None, unshaded: None, two_sided: None, texture_animation: None },
        Op::SetLayer { material: 0, layer: 0, filter_mode: Some(9), texture: None, alpha: None, unshaded: None, two_sided: None, texture_animation: None },
        Op::SetSequence { index: 0, name: None, start: Some(2000), end: None, move_speed: None, rarity: None, looping: None },
        Op::DeleteGeoset { index: 3 },
        Op::RenameNode { name: "Nobody".into(), to: "X".into() },
        Op::Scale { factor: 0.0 },
    ] {
        assert!(apply(&mut m, &op).is_err(), "{op:?}");
        assert_eq!(m, was, "{op:?}");
    }
}

#[test]
fn a_geoset_deleted_takes_what_refers_to_it() {
    let mut m = model(800);
    apply(&mut m, &Op::DeleteGeoset { index: 0 }).unwrap();
    assert!(m.geosets().is_empty());
    assert!(m.geoset_animations().is_empty());
    assert_eq!((m.bones()[0].geoset_id, m.bones()[0].geoset_animation_id), (u32::MAX, u32::MAX));
}

#[test]
fn an_animation_deleted_takes_its_extents() {
    let mut m = model(800);
    apply(&mut m, &Op::DeleteSequence { index: 0 }).unwrap();
    assert!(m.sequences().is_empty());
    assert!(m.geosets()[0].sequence_extents.is_empty());
}

#[test]
fn scaled_and_moved() {
    let mut m = model(800);
    apply(&mut m, &Op::Scale { factor: 2.0 }).unwrap();
    assert_eq!(m.geosets()[0].vertices[1], [256.0, 0.0, 0.0]);
    assert_eq!(m.geosets()[0].extent.radius, 180.0);
    let NodeTrack::Translation(t) = &m.bones()[0].node.tracks[1] else { panic!() };
    assert_eq!(t.keys[0].value, [0.0, 0.0, 2.0]);
    apply(&mut m, &Op::Translate { by: [10.0, 0.0, 0.0] }).unwrap();
    assert_eq!(m.geosets()[0].vertices[0], [10.0, 0.0, 0.0]);
    assert_eq!(m.geosets()[0].extent.max[0], 266.0);
}

#[test]
fn a_node_renamed() {
    let mut m = model(800);
    apply(&mut m, &Op::RenameNode { name: "Root".into(), to: "Bone_Root".into() }).unwrap();
    assert_eq!(m.bones()[0].node.name.text(), "Bone_Root");
}

#[test]
fn extents_recalculated() {
    let mut m = model(800);
    apply(&mut m, &Op::RecalculateExtents).unwrap();
    let e = m.info().unwrap().extent;
    assert_eq!((e.min, e.max), ([0.0; 3], [128.0, 128.0, 64.0]));
    assert_eq!(m.sequences()[0].extent, e);
    assert_eq!(m.geosets()[0].sequence_extents[0], e);
    assert_eq!(e.radius, 96.0);
}

#[test]
fn keys_set_and_deleted() {
    let mut m = model(800);
    let track = |m: &Model, kind: TrackKind| m.bones()[0].node.tracks.iter().find(|t| kind.of(t)).cloned();
    // Into the Hermite translation: in frame order, tangents of its value.
    apply(&mut m, &Op::SetKey { node: "Root".into(), track: TrackKind::Translation, frame: 500, value: vec![1.0, 2.0, 3.0], in_tan: None, out_tan: None }).unwrap();
    apply(&mut m, &Op::SetKey { node: "Root".into(), track: TrackKind::Translation, frame: 200, value: vec![0.0, 0.0, 5.0], in_tan: None, out_tan: None }).unwrap();
    let Some(NodeTrack::Translation(t)) = track(&m, TrackKind::Translation) else { panic!() };
    assert_eq!(t.keys.iter().map(|k| k.frame).collect::<Vec<_>>(), [0, 200, 500]);
    assert_eq!(t.keys[2].tangents, Some(([1.0, 2.0, 3.0], [1.0, 2.0, 3.0])));
    // A rotation in degrees: a quaternion; a scaling the bone hadn't: a linear track made.
    apply(&mut m, &Op::SetKey { node: "Root".into(), track: TrackKind::Rotation, frame: 0, value: vec![0.0, 0.0, 90.0], in_tan: None, out_tan: None }).unwrap();
    let Some(NodeTrack::Rotation(r)) = track(&m, TrackKind::Rotation) else { panic!() };
    let q = r.keys[0].value;
    assert!((q[2] - 0.70710677).abs() < 1e-6 && (q[3] - 0.70710677).abs() < 1e-6, "{q:?}");
    apply(&mut m, &Op::SetKey { node: "Root".into(), track: TrackKind::Scaling, frame: 100, value: vec![2.0, 2.0, 2.0], in_tan: None, out_tan: None }).unwrap();
    let Some(NodeTrack::Scaling(sc)) = track(&m, TrackKind::Scaling) else { panic!() };
    assert_eq!((sc.interpolation, sc.global_sequence, sc.keys[0].tangents), (1, -1, None));
    // Linear: the tangents gone; Bezier: back, of the values.
    apply(&mut m, &Op::SetTrack { node: "Root".into(), track: TrackKind::Translation, interpolation: Some(1), global_sequence: None }).unwrap();
    let Some(NodeTrack::Translation(t)) = track(&m, TrackKind::Translation) else { panic!() };
    assert!(t.keys.iter().all(|k| k.tangents.is_none()));
    apply(&mut m, &Op::DeleteKey { node: "Root".into(), track: TrackKind::Translation, frame: 200 }).unwrap();
    assert!(apply(&mut m, &Op::DeleteKey { node: "Root".into(), track: TrackKind::Translation, frame: 200 }).is_err());
    assert!(apply(&mut m, &Op::SetTrack { node: "Root".into(), track: TrackKind::Translation, interpolation: None, global_sequence: Some(0) }).is_err());
    apply(&mut m, &Op::DeleteTrack { node: "Root".into(), track: TrackKind::Scaling }).unwrap();
    assert!(track(&m, TrackKind::Scaling).is_none());
    // Writes and reads back, as MDL too (without the made-up ATCH).
    m.chunks.retain(|c| !matches!(c, Chunk::Other { .. }));
    let bytes = m.to_bytes().unwrap();
    assert_eq!(crate::parse(&bytes).unwrap(), m);
    // (The MDL's chunks in its own order: the bones compared.)
    let text = crate::mdl::to_mdl(&m).unwrap();
    assert_eq!(crate::mdl::parse(text.as_bytes()).unwrap().bones(), m.bones());
}

#[test]
fn bones_added_and_vertices_rigged() {
    let mut m = model(800);
    m.chunks.retain(|c| !matches!(c, Chunk::Other { .. }));
    apply(&mut m, &Op::AddBone { name: "Arm".into(), parent: Some("Root".into()), pivot: [128.0, 0.0, 0.0] }).unwrap();
    apply(&mut m, &Op::AddBone { name: "Hand".into(), parent: Some("Arm".into()), pivot: [160.0, 0.0, 0.0] }).unwrap();
    assert_eq!(m.bones().iter().map(|b| (b.node.name.text(), b.node.object_id, b.node.parent_id)).collect::<Vec<_>>(), [("Root".to_string(), 0, u32::MAX), ("Arm".into(), 1, 0), ("Hand".into(), 2, 1)]);
    assert_eq!(m.pivots()[2], [160.0, 0.0, 0.0]);
    assert!(apply(&mut m, &Op::AddBone { name: "Arm".into(), parent: None, pivot: [0.0; 3] }).is_err());
    // No loops.
    assert!(apply(&mut m, &Op::SetParent { node: "Root".into(), parent: Some("Hand".into()) }).is_err());
    apply(&mut m, &Op::SetPivot { node: "Hand".into(), pivot: [150.0, 0.0, 0.0] }).unwrap();
    assert_eq!(m.pivots()[2], [150.0, 0.0, 0.0]);
    // The vertex at x 128 to Arm: a group of its own; then to Arm and
    // Hand; then the others too, and Root's group gone.
    let box_ = Vertices::Box { min: [100.0, -1.0, -1.0], max: [200.0, 1.0, 1.0] };
    apply(&mut m, &Op::Rig { geoset: 0, vertices: box_.clone(), bones: vec![("Arm".into(), None)] }).unwrap();
    let g = &m.geosets()[0];
    assert_eq!((g.vertex_groups.clone(), g.matrix_groups.clone(), g.matrix_indices.clone()), (vec![0, 1, 0], vec![1, 1], vec![0, 1]));
    apply(&mut m, &Op::Rig { geoset: 0, vertices: Vertices::Of("Arm".into()), bones: vec![("Arm".into(), None), ("Hand".into(), None)] }).unwrap();
    let g = &m.geosets()[0];
    assert_eq!((g.vertex_groups.clone(), g.matrix_groups.clone(), g.matrix_indices.clone()), (vec![0, 1, 0], vec![1, 2], vec![0, 1, 2]));
    apply(&mut m, &Op::Rig { geoset: 0, vertices: Vertices::Indices(vec![0, 2]), bones: vec![("Arm".into(), None), ("Hand".into(), None)] }).unwrap();
    let g = &m.geosets()[0];
    assert_eq!((g.vertex_groups.clone(), g.matrix_groups.clone(), g.matrix_indices.clone()), (vec![0, 0, 0], vec![2], vec![1, 2]));
    assert!(apply(&mut m, &Op::Rig { geoset: 0, vertices: Vertices::Indices(vec![9]), bones: vec![("Arm".into(), None)] }).is_err());
    // Writes and reads back, through MDL too.
    let bytes = m.to_bytes().unwrap();
    assert_eq!(crate::parse(&bytes).unwrap(), m);
    let back = crate::mdl::parse(crate::mdl::to_mdl(&m).unwrap().as_bytes()).unwrap();
    assert_eq!((back.bones(), back.pivots(), back.geosets()), (m.bones(), m.pivots(), m.geosets()));
}

#[test]
fn reforged_skin_rigged_with_weights() {
    let mut m = model(1100);
    m.chunks.retain(|c| !matches!(c, Chunk::Other { .. }));
    apply(&mut m, &Op::AddBone { name: "Arm".into(), parent: None, pivot: [0.0; 3] }).unwrap();
    apply(&mut m, &Op::Rig { geoset: 0, vertices: Vertices::Indices(vec![1]), bones: vec![("Root".into(), Some(1.0)), ("Arm".into(), Some(3.0))] }).unwrap();
    let skin = m.geosets()[0].skin_of(1100).unwrap();
    assert_eq!(skin[1], [0, 1, 0, 0, 64, 191, 0, 0]);
    assert!(apply(&mut m, &Op::Rig { geoset: 0, vertices: Vertices::All, bones: (0..5).map(|i| (format!("B{i}"), None)).collect() }).is_err());
}

fn plain(version: u32) -> Model {
    let mut m = model(version);
    m.chunks.retain(|c| !matches!(c, Chunk::Other { .. }));
    m
}

#[test]
fn a_geoset_imported_with_its_bones() {
    let from = Box::new(plain(800));
    let mut m = plain(800);
    apply(&mut m, &Op::RenameNode { name: "Root".into(), to: "Pelvis".into() }).unwrap();
    // Its bone missing: said, nothing changed.
    let was = m.clone();
    let e = apply(&mut m, &Op::ImportGeoset { from: from.clone(), geoset: 0, bones: BoneMatch::ByName { add_missing: false } }).unwrap_err();
    assert!(e.contains("Root"), "{e}");
    assert_eq!(m, was);
    // Added: a bone without keys; the texture the same, so not added; a material of its own.
    let said = apply(&mut m, &Op::ImportGeoset { from: from.clone(), geoset: 0, bones: BoneMatch::ByName { add_missing: true } }).unwrap();
    assert!(said.contains("0 texture(s) added") && said.contains("Root"), "{said}");
    let root = m.bones().iter().find(|b| b.node.name.text() == "Root").unwrap();
    assert!(root.node.tracks.is_empty());
    let g = &m.geosets()[1];
    assert_eq!((g.matrix_indices.clone(), g.material_id, g.sequence_extents.len()), (vec![root.node.object_id], 1, 1));
    assert_eq!((m.materials().len(), m.textures().len()), (2, 1));
    // To one bone.
    apply(&mut m, &Op::ImportGeoset { from, geoset: 0, bones: BoneMatch::To("Pelvis".into()) }).unwrap();
    assert_eq!(m.geosets()[2].matrix_indices, [0]);
    assert_eq!(crate::parse(&m.to_bytes().unwrap()).unwrap(), m);
    // Another version: no.
    assert!(apply(&mut m, &Op::ImportGeoset { from: Box::new(plain(900)), geoset: 0, bones: BoneMatch::To("Pelvis".into()) }).is_err());
}

#[test]
fn an_animation_imported_after_the_last() {
    let mut src = plain(800);
    // Root's translation: 0 at 100, 10 at 300, 20 at 900 (Stand 0-1000 ... a Walk 200-800).
    apply(&mut src, &Op::DeleteTrack { node: "Root".into(), track: TrackKind::Translation }).unwrap();
    for (f, z) in [(100, 0.0), (300, 10.0), (900, 20.0)] {
        apply(&mut src, &Op::SetKey { node: "Root".into(), track: TrackKind::Translation, frame: f, value: vec![0.0, 0.0, z], in_tan: None, out_tan: None }).unwrap();
    }
    apply(&mut src, &Op::SetSequence { index: 0, name: Some("Walk".into()), start: Some(200), end: Some(800), move_speed: None, rarity: None, looping: None }).unwrap();
    let mut m = plain(800);
    let said = apply(&mut m, &Op::ImportSequence { from: Box::new(src.clone()), sequence: 0, name: None, start: None }).unwrap();
    assert!(said.contains("1200-1800"), "{said}");
    let s = &m.sequences()[1];
    assert_eq!((s.name.text().as_str(), s.start, s.end), ("Walk", 1200, 1800));
    let Some(NodeTrack::Translation(t)) = m.bones()[0].node.tracks.iter().find(|t| matches!(t, NodeTrack::Translation(_))).cloned() else { panic!() };
    // The ends' keys made (5 at 200, 18.3 at 800), the one inside moved; the model's own key at 0 kept.
    let got: Vec<(i32, f32)> = t.keys.iter().map(|k| (k.frame, k.value[2])).collect();
    assert_eq!(got, [(0, 1.0), (1200, 5.0), (1300, 10.0), (1800, 18.333332)]);
    assert!(t.keys.iter().all(|k| k.tangents.is_some()), "the track's Hermite: tangents");
    assert_eq!(m.geosets()[0].sequence_extents.len(), 2);
    // Its frames overlapping another's: no.
    assert!(apply(&mut m, &Op::ImportSequence { from: Box::new(src), sequence: 0, name: Some("Walk 2".into()), start: Some(1500) }).is_err());
}

/// A quad of two triangles, flat at z 0 (normals up), and one more
/// triangle standing at x 0 (normals along x): five vertices, the
/// standing one sharing the place of vertex 0.
fn quad() -> Model {
    let mut m = plain(800);
    let g = &mut items_mut!(m, Geosets).unwrap()[0];
    g.vertices = vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [10.0, 10.0, 0.0], [0.0, 10.0, 0.0], [0.0, 0.0, 0.0], [0.0, 10.0, 10.0]];
    g.normals = vec![[0.0, 0.0, 1.0]; 6];
    g.uv_sets = vec![vec![[0.0; 2]; 6]];
    g.vertex_groups = vec![0; 6];
    g.faces = vec![0, 1, 2, 0, 2, 3, 4, 3, 5];
    g.face_groups = vec![9];
    m
}

#[test]
fn a_geoset_split() {
    let mut m = quad();
    apply(&mut m, &Op::SplitGeoset { geoset: 0, vertices: Vertices::Box { min: [-1.0, -1.0, -1.0], max: [1.0, 11.0, 11.0] } }).unwrap();
    let (a, b) = (&m.geosets()[0], &m.geosets()[1]);
    assert_eq!((a.vertices.len(), a.faces.len(), b.vertices.len(), b.faces.clone()), (4, 6, 3, vec![1, 0, 2]));
    assert_eq!(b.vertices, [[0.0, 10.0, 0.0], [0.0, 0.0, 0.0], [0.0, 10.0, 10.0]]);
    // Its visibility copied.
    assert_eq!(m.geoset_animations().iter().map(|a| a.geoset_id).collect::<Vec<_>>(), [0, 1]);
    assert!(apply(&mut m, &Op::SplitGeoset { geoset: 1, vertices: Vertices::All }).is_err());
    assert_eq!(crate::parse(&m.to_bytes().unwrap()).unwrap(), m);
}

#[test]
fn team_colour_added() {
    let mut m = quad();
    apply(&mut m, &Op::AddTeamColor { geoset: 0, vertices: None }).unwrap();
    let mat = &m.materials()[1];
    let tc = &m.textures()[mat.layers[0].texture_id as usize];
    assert_eq!((tc.replaceable_id, mat.layers[0].filter_mode, mat.layers[0].shading, mat.layers[1].filter_mode), (1, 0, 1, 2));
    assert_eq!(m.geosets()[0].material_id, 1);
    assert!(apply(&mut m, &Op::AddTeamColor { geoset: 0, vertices: None }).is_err());
    // Of some triangles: split off first.
    let mut m = quad();
    let said = apply(&mut m, &Op::AddTeamColor { geoset: 0, vertices: Some(Vertices::Indices(vec![4, 3, 5])) }).unwrap();
    assert!(said.contains("geoset 1"), "{said}");
    assert_eq!((m.geosets()[0].material_id, m.geosets()[1].material_id), (0, 1));
    assert!(apply(&mut plain(1100), &Op::AddTeamColor { geoset: 0, vertices: None }).is_err());
}

#[test]
fn normals_flipped_and_made_again() {
    let mut m = quad();
    apply(&mut m, &Op::FlipNormals { geoset: Some(0), faces: true }).unwrap();
    assert_eq!((m.geosets()[0].normals[0], &m.geosets()[0].faces[..3]), ([-0.0, -0.0, -1.0], &[0u16, 2, 1][..]));
    let mut m = quad();
    // Not shared across the seam (90 degrees over 45): up, and along x.
    apply(&mut m, &Op::RecalculateNormals { geoset: None, angle: 45.0 }).unwrap();
    let n = &m.geosets()[0].normals;
    assert_eq!((n[0], n[2]), ([0.0, 0.0, 1.0], [0.0, 0.0, 1.0]));
    assert!((n[4][0].abs() - 1.0).abs() < 1e-6 && n[4][2].abs() < 1e-6, "{:?}", n[4]);
    // Shared (under 100 degrees): between them.
    apply(&mut m, &Op::RecalculateNormals { geoset: Some(0), angle: 100.0 }).unwrap();
    let n = &m.geosets()[0].normals;
    assert!(n[0][2] > 0.1 && n[0][0].abs() > 0.1 && n[0] == n[4], "{:?} {:?}", n[0], n[4]);
}

#[test]
fn vertices_transformed_and_deleted() {
    let mut m = quad();
    // Vertex 1 (10, 0, 0) turned 90 degrees about Z about the origin: (0, 10, 0); its normal stays up.
    apply(&mut m, &Op::TransformVertices { geoset: 0, vertices: Vertices::Indices(vec![1]), about: Some([0.0; 3]), scale: [1.0; 3], rotate: [0.0, 0.0, 90.0], translate: [0.0; 3] }).unwrap();
    let v = m.geosets()[0].vertices[1];
    assert!(v[0].abs() < 1e-4 && (v[1] - 10.0).abs() < 1e-4, "{v:?}");
    // Scaled 2 about their middle, then moved up 5.
    apply(&mut m, &Op::TransformVertices { geoset: 0, vertices: Vertices::Indices(vec![2, 3]), about: None, scale: [2.0, 2.0, 2.0], rotate: [0.0; 3], translate: [0.0, 0.0, 5.0] }).unwrap();
    assert_eq!((m.geosets()[0].vertices[2], m.geosets()[0].vertices[3]), ([15.0, 10.0, 5.0], [-5.0, 10.0, 5.0]));
    assert_eq!(m.geosets()[0].extent.max[2], 10.0);
    // Vertex 5's triangle (the standing one) deleted, and its vertices 4 and 5 with it.
    let said = apply(&mut m, &Op::DeleteVertices { geoset: 0, vertices: Vertices::Indices(vec![5]) }).unwrap();
    assert!(said.contains("1 triangles and 2 vertices"), "{said}");
    assert_eq!((m.geosets()[0].vertices.len(), m.geosets()[0].faces.len()), (4, 6));
    assert!(apply(&mut m, &Op::DeleteVertices { geoset: 0, vertices: Vertices::All }).is_err());
    assert!(apply(&mut m, &Op::TransformVertices { geoset: 0, vertices: Vertices::All, about: None, scale: [0.0; 3], rotate: [0.0; 3], translate: [0.0; 3] }).is_err());
}

#[test]
fn materials_and_textures_added() {
    let mut m = quad();
    apply(&mut m, &Op::AddTexture { path: "Textures\\Glow.blp".into(), replaceable_id: 0 }).unwrap();
    apply(&mut m, &Op::AddMaterial { like: Some(0), texture: 0 }).unwrap();
    apply(&mut m, &Op::AddLayer { material: 1, texture: 1, filter_mode: 3 }).unwrap();
    apply(&mut m, &Op::SetGeosetMaterial { geoset: 0, material: 1 }).unwrap();
    let mat = &m.materials()[1];
    assert_eq!((mat.layers.len(), mat.layers[1].texture_id, mat.layers[1].filter_mode, m.geosets()[0].material_id), (2, 1, 3, 1));
    apply(&mut m, &Op::DeleteLayer { material: 1, layer: 0 }).unwrap();
    assert!(apply(&mut m, &Op::DeleteLayer { material: 1, layer: 0 }).is_err());
    assert!(apply(&mut m, &Op::AddLayer { material: 1, texture: 9, filter_mode: 0 }).is_err());
    assert!(apply(&mut m, &Op::SetGeosetMaterial { geoset: 0, material: 5 }).is_err());
    apply(&mut m, &Op::AddMaterial { like: None, texture: 1 }).unwrap();
    assert_eq!(m.materials().len(), 3);
    assert_eq!(crate::parse(&m.to_bytes().unwrap()).unwrap(), m);
}

#[test]
fn a_geosets_visibility_keyed() {
    let mut m = plain(800);
    // The test model's geoset animation: alpha 0 at 0, 1 at 2000.
    apply(&mut m, &Op::SetGeosetAlpha { geoset: 0, frame: Some(500), alpha: 0.0 }).unwrap();
    let keys: Vec<(i32, f32)> = m.geoset_animations()[0].alpha_track().unwrap().keys.iter().map(|k| (k.frame, k.value)).collect();
    assert_eq!(keys, [(0, 0.0), (500, 0.0), (2000, 1.0)]);
    apply(&mut m, &Op::DeleteGeosetAlphaKey { geoset: 0, frame: 0 }).unwrap();
    apply(&mut m, &Op::DeleteGeosetAlphaKey { geoset: 0, frame: 500 }).unwrap();
    apply(&mut m, &Op::DeleteGeosetAlphaKey { geoset: 0, frame: 2000 }).unwrap();
    assert!(m.geoset_animations()[0].alpha_track().is_none());
    assert!(apply(&mut m, &Op::DeleteGeosetAlphaKey { geoset: 0, frame: 2000 }).is_err());
    // A geoset without an animation: one made, its key not interpolated.
    let mut m = quad();
    m.chunks.retain(|c| !matches!(c, Chunk::GeosetAnimations(_)));
    apply(&mut m, &Op::SetGeosetAlpha { geoset: 0, frame: Some(100), alpha: 0.0 }).unwrap();
    // Stand's (0-1000) first: a key at its start as it was (shown) too.
    let keys: Vec<(i32, f32)> = m.geoset_animations()[0].alpha_track().unwrap().keys.iter().map(|k| (k.frame, k.value)).collect();
    assert_eq!(keys, [(0, 1.0), (100, 0.0)]);
    apply(&mut m, &Op::SetGeosetAlpha { geoset: 0, frame: None, alpha: 0.5 }).unwrap();
    let a = &m.geoset_animations()[0];
    assert_eq!((a.geoset_id, a.alpha, a.alpha_track().unwrap().interpolation), (0, 0.5, 0));
    assert_eq!(crate::parse(&m.to_bytes().unwrap()).unwrap(), m);
}

#[test]
fn an_imported_geosets_visibility_by_the_animations_names() {
    // The other model: Stand 0-1000, its geoset hidden at 0, shown at 2000 (outside).
    let mut from = plain(800);
    apply(&mut from, &Op::SetGeosetAlpha { geoset: 0, frame: Some(300), alpha: 1.0 }).unwrap();
    // This one: Stand at 5000-6000.
    let mut m = plain(800);
    apply(&mut m, &Op::SetSequence { index: 0, name: None, start: Some(5000), end: Some(6000), move_speed: None, rarity: None, looping: None }).unwrap();
    let said = apply(&mut m, &Op::ImportGeoset { from: Box::new(from), geoset: 0, bones: BoneMatch::To("Root".into()) }).unwrap();
    assert!(said.contains("1 animation(s) of the same names"), "{said}");
    let a = m.geoset_animations().iter().find(|a| a.geoset_id == 1).unwrap();
    let keys: Vec<(i32, f32)> = a.alpha_track().unwrap().keys.iter().map(|k| (k.frame, k.value)).collect();
    assert_eq!(keys, [(5000, 0.0), (5300, 1.0)]);
}

#[test]
fn particle_emitters_added_and_set() {
    let mut m = quad();
    apply(&mut m, &Op::AddEmitter { name: "Smoke".into(), parent: Some("Root".into()), pivot: [0.0, 0.0, 50.0], like: None }).unwrap();
    let e = &m.emitters2()[0];
    assert_eq!((e.node.object_id, e.node.parent_id, e.node.flags, m.pivots()[1]), (1, 0, 0x1000, [0.0, 0.0, 50.0]));
    let set = EmitterFields { emission_rate: Some(40.0), filter_mode: Some(1), colors: Some([[1.0, 0.5, 0.0]; 3]), alphas: Some([0, 255, 0]), unshaded: Some(true), ..Default::default() };
    apply(&mut m, &Op::SetEmitter { name: "Smoke".into(), set: Box::new(set) }).unwrap();
    let e = &m.emitters2()[0];
    assert_eq!((e.emission_rate, e.filter_mode, e.segment_colors[0], e.segment_alphas, e.node.flags), (40.0, 1, [1.0, 0.5, 0.0], [0, 255, 0], 0x9000));
    // As it, another.
    apply(&mut m, &Op::AddEmitter { name: "Smoke2".into(), parent: None, pivot: [10.0, 0.0, 0.0], like: Some("Smoke".into()) }).unwrap();
    assert_eq!((m.emitters2()[1].emission_rate, m.emitters2()[1].node.object_id), (40.0, 2));
    assert!(apply(&mut m, &Op::SetEmitter { name: "Smoke".into(), set: Box::new(EmitterFields { texture: Some(9), ..Default::default() }) }).is_err());
    assert!(apply(&mut m, &Op::AddEmitter { name: "Smoke".into(), parent: None, pivot: [0.0; 3], like: None }).is_err());
    assert_eq!(crate::parse(&m.to_bytes().unwrap()).unwrap(), m);
    let text = crate::mdl::to_mdl(&m).unwrap();
    assert!(text.contains("ParticleEmitter2 \"Smoke2\""), "{text}");
}

#[test]
fn ribbons_added_and_set() {
    let mut m = quad();
    apply(&mut m, &Op::AddRibbon { name: "Trail".into(), parent: Some("Root".into()), pivot: [0.0, 0.0, 30.0], like: None }).unwrap();
    let r = &m.ribbons()[0];
    assert_eq!((r.node.object_id, r.node.parent_id, r.node.flags, m.pivots()[1]), (1, 0, 0x4000, [0.0, 0.0, 30.0]));
    apply(&mut m, &Op::SetRibbon { name: "Trail".into(), set: RibbonFields { color: Some([1.0, 0.0, 0.0]), height_above: Some(50.0), emission_rate: Some(60), ..Default::default() } }).unwrap();
    let r = &m.ribbons()[0];
    assert_eq!((r.color, r.height_above, r.emission_rate), ([1.0, 0.0, 0.0], 50.0, 60));
    apply(&mut m, &Op::AddRibbon { name: "Trail2".into(), parent: None, pivot: [0.0; 3], like: Some("Trail".into()) }).unwrap();
    assert_eq!((m.ribbons()[1].color, m.ribbons()[1].node.object_id), ([1.0, 0.0, 0.0], 2));
    assert!(apply(&mut m, &Op::SetRibbon { name: "Trail".into(), set: RibbonFields { material: Some(7), ..Default::default() } }).is_err());
    assert_eq!(crate::parse(&m.to_bytes().unwrap()).unwrap(), m);
    assert!(crate::mdl::to_mdl(&m).unwrap().contains("RibbonEmitter \"Trail2\""));
}

#[test]
fn texture_animations_added_keyed_and_deleted() {
    let mut m = quad();
    apply(&mut m, &Op::AddTextureAnimation { like: None }).unwrap();
    apply(&mut m, &Op::SetTextureAnimationKey { index: 0, track: TrackKind::Translation, frame: 0, value: vec![0.0, 0.0, 0.0], in_tan: None, out_tan: None }).unwrap();
    apply(&mut m, &Op::SetTextureAnimationKey { index: 0, track: TrackKind::Translation, frame: 1000, value: vec![1.0, 0.0, 0.0], in_tan: None, out_tan: None }).unwrap();
    apply(&mut m, &Op::SetTextureAnimationKey { index: 0, track: TrackKind::Rotation, frame: 0, value: vec![0.0, 0.0, 0.0, 1.0], in_tan: None, out_tan: None }).unwrap();
    apply(&mut m, &Op::SetLayer { material: 0, layer: 0, filter_mode: None, texture: None, alpha: None, unshaded: None, two_sided: None, texture_animation: Some(0) }).unwrap();
    let a = &m.texture_animations()[0];
    assert_eq!((a.translation.as_ref().unwrap().keys.len(), a.rotation.is_some(), a.scaling.is_none()), (2, true, true));
    assert_eq!(m.materials()[0].layers[0].texture_animation_id, 0);
    let order: Vec<[u8; 4]> = m.chunks.iter().map(chunk_tag).collect();
    let at = |t: &[u8; 4]| order.iter().position(|x| x == t).unwrap();
    assert!(at(b"TEXS") < at(b"TXAN") && at(b"TXAN") < at(b"GEOS"), "{order:?}");
    let back = crate::parse(&m.to_bytes().unwrap()).unwrap();
    assert_eq!(back.texture_animations(), m.texture_animations());
    assert!(crate::mdl::to_mdl(&m).unwrap().contains("TVertexAnim"));
    apply(&mut m, &Op::DeleteTextureAnimationKey { index: 0, track: TrackKind::Rotation, frame: 0 }).unwrap();
    assert!(m.texture_animations()[0].rotation.is_none());
    apply(&mut m, &Op::AddTextureAnimation { like: Some(0) }).unwrap();
    apply(&mut m, &Op::DeleteTextureAnimation { index: 0 }).unwrap();
    assert_eq!((m.texture_animations().len(), m.materials()[0].layers[0].texture_animation_id), (1, u32::MAX));
    apply(&mut m, &Op::DeleteTextureAnimation { index: 0 }).unwrap();
    assert!(!m.chunks.iter().any(|c| matches!(c, crate::Chunk::Other { tag, .. } if tag == b"TXAN")));
    assert!(apply(&mut m, &Op::SetTextureAnimationKey { index: 0, track: TrackKind::Scaling, frame: 0, value: vec![1.0; 3], in_tan: None, out_tan: None }).is_err());
}

#[test]
fn lights_added_and_set() {
    let mut m = quad();
    apply(&mut m, &Op::AddLight { name: "Glow".into(), parent: Some("Root".into()), pivot: [0.0, 0.0, 60.0], like: None }).unwrap();
    let l = &m.lights()[0];
    assert_eq!((l.node.object_id, l.node.parent_id, l.node.flags, m.pivots()[1]), (1, 0, 0x200, [0.0, 0.0, 60.0]));
    apply(&mut m, &Op::SetLight { name: "Glow".into(), set: LightFields { kind: Some(1), color: Some([1.0, 0.5, 0.0]), intensity: Some(2.0), ..Default::default() } }).unwrap();
    let l = &m.lights()[0];
    // A static colour red, green, blue, as the file has it.
    assert_eq!((l.kind, l.color, l.intensity), (1, [1.0, 0.5, 0.0], 2.0));
    assert!(apply(&mut m, &Op::SetLight { name: "Glow".into(), set: LightFields { falloff: Some([1.0; 3]), ..Default::default() } }).is_err());
    apply(&mut m, &Op::AddLight { name: "Glow2".into(), parent: None, pivot: [0.0; 3], like: Some("Glow".into()) }).unwrap();
    assert_eq!((m.lights()[1].color, m.lights()[1].node.object_id), ([1.0, 0.5, 0.0], 2));
    assert_eq!(crate::parse(&m.to_bytes().unwrap()).unwrap(), m);
    let text = crate::mdl::to_mdl(&m).unwrap();
    assert!(text.contains("Light \"Glow2\"") && text.contains("Directional"), "{text}");
}

#[test]
fn attachments_added_and_set() {
    let mut m = quad();
    apply(&mut m, &Op::AddAttachment { name: "Hand Right Ref".into(), parent: Some("Root".into()), pivot: [10.0, 0.0, 40.0], path: String::new() }).unwrap();
    apply(&mut m, &Op::AddAttachment { name: "Overhead Ref".into(), parent: None, pivot: [0.0, 0.0, 120.0], path: String::new() }).unwrap();
    let a = m.attachments();
    assert_eq!((a[0].node.object_id, a[0].node.parent_id, a[0].id, a[1].node.object_id, a[1].id), (1, 0, 0, 2, 1));
    assert_eq!(m.pivots()[2], [0.0, 0.0, 120.0]);
    apply(&mut m, &Op::SetAttachment { name: "Hand Right Ref".into(), rename: Some("Hand Left Ref".into()), path: Some("Abilities\\Weapons\\Sword.mdx".into()), parent: Some(String::new()), pivot: Some([-10.0, 0.0, 40.0]) }).unwrap();
    let a = &m.attachments()[0];
    assert_eq!((a.node.name.text(), a.path.as_str(), a.node.parent_id, m.pivots()[1]), ("Hand Left Ref".to_string(), "Abilities\\Weapons\\Sword.mdx", u32::MAX, [-10.0, 0.0, 40.0]));
    assert!(apply(&mut m, &Op::AddAttachment { name: "Overhead Ref".into(), parent: None, pivot: [0.0; 3], path: String::new() }).is_err());
    assert!(apply(&mut m, &Op::SetAttachment { name: "Nope".into(), rename: None, path: None, parent: None, pivot: None }).is_err());
    let back = crate::parse(&m.to_bytes().unwrap()).unwrap();
    assert_eq!(back.attachments(), m.attachments());
    let text = crate::mdl::to_mdl(&m).unwrap();
    assert!(text.contains("Attachment \"Hand Left Ref\"") && text.contains("Sword.mdx"), "{text}");
}

#[test]
fn cameras_added_set_and_deleted() {
    let mut m = quad();
    apply(&mut m, &Op::AddCamera { name: "Portrait".into(), like: None, position: [100.0, 0.0, 80.0], target: [0.0, 0.0, 60.0], field_of_view: 0.7, near: 8.0, far: 1000.0 }).unwrap();
    let c = &m.cameras()[0];
    assert_eq!((c.name.as_str(), c.position, c.target, c.field_of_view, c.near, c.far), ("Portrait", [100.0, 0.0, 80.0], [0.0, 0.0, 60.0], 0.7, 8.0, 1000.0));
    apply(&mut m, &Op::SetCamera { name: "Portrait".into(), rename: Some("Close".into()), position: Some([50.0, 10.0, 70.0]), target: None, field_of_view: Some(0.5), near: None, far: None }).unwrap();
    apply(&mut m, &Op::AddCamera { name: "Far".into(), like: Some("Close".into()), position: [0.0; 3], target: [0.0; 3], field_of_view: 0.0, near: 0.0, far: 0.0 }).unwrap();
    let cs = m.cameras();
    assert_eq!((cs[0].name.as_str(), cs[0].position, cs[0].field_of_view, cs[1].name.as_str(), cs[1].position), ("Close", [50.0, 10.0, 70.0], 0.5, "Far", [50.0, 10.0, 70.0]));
    assert_eq!(crate::parse(&m.to_bytes().unwrap()).unwrap().cameras(), cs);
    assert!(crate::mdl::to_mdl(&m).unwrap().contains("Camera \"Far\""));
    assert!(apply(&mut m, &Op::AddCamera { name: "Far".into(), like: None, position: [0.0; 3], target: [0.0; 3], field_of_view: 0.7, near: 1.0, far: 2.0 }).is_err());
    apply(&mut m, &Op::DeleteCamera { name: "Close".into() }).unwrap();
    apply(&mut m, &Op::DeleteCamera { name: "Far".into() }).unwrap();
    assert!(m.cameras().is_empty() && !m.chunks.iter().any(|c| matches!(c, crate::Chunk::Other { tag, .. } if tag == b"CAMS")));
}

#[test]
fn sequences_added_empty_and_copied() {
    let mut m = quad();
    // The plain model's Stand, 0-1000.
    let stand = m.sequences().iter().position(|s| s.name.text() == "Stand").unwrap();
    assert!(apply(&mut m, &Op::AddSequence { name: "Clash".into(), start: Some(500), length: Some(10), copy_of: None, looping: None, move_speed: None, rarity: None }).is_err());
    apply(&mut m, &Op::AddSequence { name: "Walk".into(), start: None, length: Some(800), copy_of: None, looping: Some(true), move_speed: Some(270.0), rarity: None }).unwrap();
    apply(&mut m, &Op::SetKey { node: "Root".into(), track: TrackKind::Translation, frame: 0, value: vec![0.0, 0.0, 0.0], in_tan: None, out_tan: None }).unwrap();
    apply(&mut m, &Op::SetKey { node: "Root".into(), track: TrackKind::Translation, frame: 500, value: vec![0.0, 0.0, 10.0], in_tan: None, out_tan: None }).unwrap();
    apply(&mut m, &Op::SetGeosetAlpha { geoset: 0, frame: Some(1000), alpha: 0.0 }).unwrap();
    let said = apply(&mut m, &Op::AddSequence { name: "Stand - 2".into(), start: None, length: None, copy_of: Some(stand), looping: None, move_speed: Some(100.0), rarity: None }).unwrap();
    let s = m.sequences().last().unwrap().clone();
    assert_eq!((s.name.text(), s.end - s.start, s.move_speed, s.flags & 1), ("Stand - 2".to_string(), 1000, 100.0, 0), "{said}");
    let k: Vec<i32> = m.bones().iter().find(|b| b.node.name.text() == "Root").unwrap().node.tracks.iter().flat_map(|t| match t {
        crate::NodeTrack::Translation(t) => t.keys.iter().map(|k| k.frame).collect::<Vec<_>>(),
        _ => vec![],
    }).collect();
    let start = s.start as i32;
    assert!(k.contains(&start) && k.contains(&(start + 500)), "{k:?}");
    let alpha: Vec<i32> = m.geoset_animations()[0].alpha_track().unwrap().keys.iter().map(|k| k.frame).collect();
    assert!(alpha.contains(&(start + 1000)), "{alpha:?}");
    assert_eq!(m.geosets()[0].sequence_extents.len(), m.sequences().len());
    assert_eq!(crate::parse(&m.to_bytes().unwrap()).unwrap(), m);
}

#[test]
fn nodes_deleted_and_the_rest_renumbered() {
    let mut m = quad();
    // Root 0 (the vertices'), then Arm 1 under it, Hand 2 under Arm, a light 3 under Arm, a point 4 under Hand.
    apply(&mut m, &Op::AddBone { name: "Arm".into(), parent: Some("Root".into()), pivot: [1.0, 0.0, 0.0] }).unwrap();
    apply(&mut m, &Op::AddBone { name: "Hand".into(), parent: Some("Arm".into()), pivot: [2.0, 0.0, 0.0] }).unwrap();
    apply(&mut m, &Op::AddLight { name: "Glow".into(), parent: Some("Arm".into()), pivot: [3.0, 0.0, 0.0], like: None }).unwrap();
    apply(&mut m, &Op::AddAttachment { name: "Hand Ref".into(), parent: Some("Hand".into()), pivot: [4.0, 0.0, 0.0], path: String::new() }).unwrap();
    apply(&mut m, &Op::Rig { geoset: 0, vertices: Vertices::Indices(vec![0, 1]), bones: vec![("Hand".into(), None)] }).unwrap();
    // Hand has vertices: not without rebind.
    assert!(apply(&mut m, &Op::DeleteNode { name: "Hand".into(), rebind: false }).is_err());
    let said = apply(&mut m, &Op::DeleteNode { name: "Arm".into(), rebind: false }).unwrap();
    // Hand and Glow now under Root; every id after 1 one less.
    let hand = m.bones().iter().find(|b| b.node.name.text() == "Hand").unwrap().node.clone();
    assert_eq!((hand.object_id, hand.parent_id), (1, 0), "{said}");
    assert_eq!((m.lights()[0].node.object_id, m.lights()[0].node.parent_id), (2, 0));
    let a = &m.attachments()[0];
    assert_eq!((a.node.object_id, a.node.parent_id), (3, 1));
    assert_eq!(m.pivots(), [[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [3.0, 0.0, 0.0], [4.0, 0.0, 0.0]]);
    assert!(m.geosets()[0].matrix_indices.contains(&1));
    // Hand's vertices to Root.
    apply(&mut m, &Op::DeleteNode { name: "Hand".into(), rebind: true }).unwrap();
    assert!(m.geosets()[0].matrix_indices.iter().all(|i| *i == 0), "{:?}", m.geosets()[0].matrix_indices);
    assert_eq!((m.attachments()[0].node.object_id, m.attachments()[0].node.parent_id), (2, 0));
    apply(&mut m, &Op::DeleteNode { name: "Hand Ref".into(), rebind: false }).unwrap();
    assert!(m.attachments().is_empty() && m.pivots().len() == 2);
    assert_eq!(crate::parse(&m.to_bytes().unwrap()).unwrap(), m);
}

#[test]
#[ignore]
fn the_games_models_with_a_node_deleted() {
    fn walk(p: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(p).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() { walk(&p, out) } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("mdx")) { out.push(p) }
        }
    }
    let mut files = Vec::new();
    walk(std::path::Path::new("/Volumes/TrascendSSD/Work/War3.mpq/extract"), &mut files);
    let (mut done, mut refused) = (0, 0);
    for f in files {
        let Ok(mut m) = crate::parse(&std::fs::read(&f).unwrap()) else { continue };
        let ids = |m: &Model| {
            let mut v: Vec<u32> = node_ids(m).iter().map(|n| n.1).chain(m.extras().iter().map(|e| e.node.object_id)).collect();
            v.sort_unstable();
            v
        };
        let before = ids(&m);
        if before.len() < 3 || before != (0..before.len() as u32).collect::<Vec<_>>() {
            continue;
        }
        // The middle one.
        let name = node_ids(&m).iter().chain(std::iter::empty()).map(|n| (n.0.clone(), n.1)).chain(m.extras().iter().map(|e| (e.node.name.text(), e.node.object_id))).find(|n| n.1 == before.len() as u32 / 2).unwrap().0;
        match apply(&mut m, &Op::DeleteNode { name: name.clone(), rebind: true }) {
            Ok(_) => {
                done += 1;
                assert_eq!(ids(&m), (0..before.len() as u32 - 1).collect::<Vec<_>>(), "{} {name}", f.display());
                assert_eq!(m.pivots().len(), before.len() - 1, "{}", f.display());
                let back = crate::parse(&m.to_bytes().unwrap()).unwrap();
                assert_eq!(back, m, "{}", f.display());
                crate::mdl::to_mdl(&m).unwrap();
            }
            Err(_) => refused += 1,
        }
    }
    eprintln!("{done} models with a node deleted, {refused} refused");
}

#[test]
fn a_skin_names_places_in_the_matrices() {
    // Bones Root 0, A 1, B 2; the geoset's matrices [2, 1]: its skin's
    // 0 is B, 1 is A.
    let mut m = quad();
    apply(&mut m, &Op::AddBone { name: "A".into(), parent: Some("Root".into()), pivot: [1.0, 0.0, 0.0] }).unwrap();
    apply(&mut m, &Op::AddBone { name: "B".into(), parent: Some("A".into()), pivot: [2.0, 0.0, 0.0] }).unwrap();
    let version = 1000;
    let g = &mut items_mut!(m, Geosets).unwrap()[0];
    g.matrix_groups = vec![1, 1];
    g.matrix_indices = vec![2, 1];
    g.vertex_groups = vec![0, 0, 0, 1, 1, 1];
    // Vertices 0-2: place 0 (B); 3-5: place 1 (A).
    g.skin = Some([[0u8, 0, 0, 0, 255, 0, 0, 0]; 3].into_iter().chain([[1u8, 0, 0, 0, 255, 0, 0, 0]; 3]).flatten().collect());
    let bones = |m: &Model| m.geosets()[0].skin_of(version).unwrap().iter().map(|e| e[0]).collect::<Vec<_>>();
    assert_eq!(bones(&m), [2, 2, 2, 1, 1, 1]);
    // Written by node: places found, or added.
    let mut g = m.geosets()[0].clone();
    g.set_skin_nodes(version, &[[1, 0, 0, 0, 255, 0, 0, 0], [0, 0, 0, 0, 255, 0, 0, 0]]);
    assert_eq!((g.skin_raw(version).unwrap()[0][0], g.skin_raw(version).unwrap()[1][0], g.matrix_indices.clone()), (1, 2, vec![2, 1, 0]));
    // A deleted (B its child, under Root): B is 1 now; the skin's places
    // the same, its bones by node B and Root.
    let mut m2 = m.clone();
    m2.renumber_nodes(1, 0);
    assert_eq!(m2.geosets()[0].matrix_indices, [1, 0]);
    assert_eq!(bones(&m2), [1, 1, 1, 0, 0, 0]);
}

/// Reforged's HD models (CASC_GAME): a vertex rigged, and a bone deleted
/// (its vertices its parent's): every other vertex's skin bones (by node)
/// as they were, renumbered.
#[test]
#[ignore]
fn reforged_skins_kept_through_edits() {
    let Some(game) = std::env::var_os("CASC_GAME") else { return };
    let s = casc_rs::Storage::open(std::path::Path::new(&game)).unwrap();
    let (mut rigged, mut deleted) = (0, 0);
    for entry in &s.entries {
        let lower = entry.name.to_ascii_lowercase();
        if !lower.ends_with(".mdx") || !lower.contains("_hd.w3mod:units") || !s.has(&entry.name) {
            continue;
        }
        let Ok(bytes) = s.read(&entry.name) else { continue };
        let Ok(m) = crate::parse(&bytes) else { continue };
        let version = m.version();
        let Some(gi) = m.geosets().iter().position(|g| g.skin_of(version).is_some_and(|k| k.len() == g.vertices.len() && k.len() > 1)) else { continue };
        let before = m.geosets()[gi].skin_of(version).unwrap();
        // Vertex 0 to its own heaviest bone.
        let id = before[0][0] as u32;
        let Some(name) = node_ids(&m).iter().find(|n| n.1 == id).map(|n| n.0.clone()) else { continue };
        let mut a = m.clone();
        apply(&mut a, &Op::Rig { geoset: gi, vertices: Vertices::Indices(vec![0]), bones: vec![(name, None)] }).unwrap();
        let after = a.geosets()[gi].skin_of(version).unwrap();
        for v in 1..before.len() {
            let w = |e: &[u16; 8]| { let mut x: Vec<(u16, u16)> = (0..4).filter(|k| e[4 + k] > 0).map(|k| (e[k], e[4 + k])).collect(); x.sort(); x };
            assert_eq!(w(&after[v]), w(&before[v]), "{} rigged: vertex {v}", entry.name);
        }
        crate::parse(&a.to_bytes().unwrap()).unwrap();
        rigged += 1;
        // A bone with a bone for a parent, deleted.
        let bones: Vec<(String, u32, u32)> = m.bones().iter().map(|b| (b.node.name.text(), b.node.object_id, b.node.parent_id)).collect();
        let Some((name, gone, heir)) = bones.iter().find(|b| bones.iter().any(|p| p.1 == b.2)).cloned() else { continue };
        let mut d = m.clone();
        apply(&mut d, &Op::DeleteNode { name, rebind: true }).unwrap();
        let fix = |x: u32| if x == gone { if heir > gone { heir - 1 } else { heir } } else if x > gone { x - 1 } else { x };
        let after = d.geosets()[gi].skin_of(version).unwrap();
        for v in 0..before.len() {
            for k in 0..4 {
                if before[v][4 + k] > 0 {
                    assert_eq!(after[v][k] as u32, fix(before[v][k] as u32), "{} deleted: vertex {v}", entry.name);
                }
            }
        }
        crate::parse(&d.to_bytes().unwrap()).unwrap();
        deleted += 1;
    }
    eprintln!("{rigged} HD unit models rigged, {deleted} with a bone deleted: every other vertex's bones kept");
}
