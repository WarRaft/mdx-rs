use super::*;
use crate::{Chunk, Extent, Fixed, Key, LightTrack, Node, Sequence, Track};

#[test]
fn a_light_at_its_place_as_strong_as_its_tracks_say() {
    let node = |id| Node { name: Fixed::new("Omni", 80), object_id: id, parent_id: u32::MAX, flags: 0, tracks: vec![] };
    let light = |id, kind, tracks| crate::Light {
        node: node(id),
        kind,
        attenuation_start: 80.0,
        attenuation_end: 200.0,
        color: [1.0, 0.5, 0.0],
        intensity: 20.0,
        ambient_color: [1.0; 3],
        ambient_intensity: 2.0,
        shadows: 0,
        shadow_intensity: 0.0,
        shadow_start: 0.0,
        shadow_end: 0.0,
        falloff: [0.0; 3],
        tracks,
    };
    let key = |frame, value| Key { frame, value, tangents: None };
    let off = Track { interpolation: 0, global_sequence: -1, keys: vec![key(0, 1.0), key(500, 0.0)] };
    let stand = Sequence { name: Fixed::new("Stand", 80), start: 0, end: 1000, move_speed: 0.0, flags: 0, rarity: 0.0, sync_point: 0, extent: Extent::default() };
    let m = Model {
        chunks: vec![
            Chunk::Version(800),
            Chunk::Sequences(vec![stand]),
            Chunk::Lights(vec![light(0, 0, vec![]), light(1, 1, vec![]), light(2, 0, vec![(*b"KLAV", LightTrack::Number(off))])]),
            Chunk::Pivots(vec![[0.0, 0.0, 10.0], [0.0; 3], [5.0, 0.0, 0.0]]),
        ],
    };
    let list = lights(&m);
    // The directional one isn't there.
    assert_eq!(list.len(), 2);
    // Still: one frame.
    assert_eq!(list[0].frames, [0.0, 0.0, 10.0, 20.0, 10.0, 0.0, 2.0, 2.0, 2.0, 20.0, 2.0]);
    // Hidden half of the time: dark then.
    let frames: Vec<_> = list[1].frames.chunks(LIGHT_FRAME).collect();
    assert_eq!((frames[0][3], frames[0][9], frames.last().unwrap()[3], frames.last().unwrap()[10]), (20.0, 20.0, 0.0, 0.0));
}
