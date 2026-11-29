use super::*;
use crate::tests::model;

#[test]
fn sets_fields_and_says_what() {
    let mut m = model(800);
    let said = apply(&mut m, &Op::SetLayer { material: 0, layer: 0, filter_mode: Some(2), texture: None, alpha: Some(0.5), unshaded: Some(true), two_sided: Some(true) }).unwrap();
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
        Op::SetLayer { material: 0, layer: 0, filter_mode: None, texture: Some(5), alpha: None, unshaded: None, two_sided: None },
        Op::SetLayer { material: 0, layer: 0, filter_mode: Some(9), texture: None, alpha: None, unshaded: None, two_sided: None },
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
