use super::*;

/// A small model: a version, a texture, a material, a triangle.
fn model(version: u32) -> Model {
    let geoset = Geoset {
        vertices: vec![[0.0, 0.0, 0.0], [128.0, 0.0, 0.0], [0.0, 128.0, 64.0]],
        normals: vec![[0.0, 0.0, 1.0]; 3],
        face_types: vec![4],
        face_groups: vec![3],
        faces: vec![0, 1, 2],
        vertex_groups: vec![0; 3],
        matrix_groups: vec![1],
        matrix_indices: vec![0],
        material_id: 0,
        selection_group: 0,
        selection_flags: 0,
        lod: (version > 800).then(|| (0, Fixed::new("", 80))),
        extent: Extent { radius: 90.0, min: [0.0; 3], max: [128.0, 128.0, 64.0] },
        sequence_extents: vec![Extent::default()],
        tangents: (version >= 1100).then(|| vec![[1.0, 0.0, 0.0, 1.0]; 3]),
        skin: (version >= 1100).then(|| vec![0; 24]),
        uv_sets: vec![vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]],
    };
    Model {
        chunks: vec![
            Chunk::Version(version),
            Chunk::Info(Info { name: Fixed::new("Cliff", 80), animation_file: Fixed::new("", 260), extent: Extent::default(), blend_time: 150 }),
            Chunk::Sequences(vec![Sequence {
                name: Fixed::new("Stand", 80),
                start: 0,
                end: 1000,
                move_speed: 0.0,
                flags: 0,
                rarity: 0.0,
                sync_point: 0,
                extent: Extent::default(),
            }]),
            Chunk::Textures(vec![Texture { replaceable_id: 11, path: Fixed::new("", 260), flags: 0 }]),
            Chunk::Materials(vec![Material {
                priority_plane: 0,
                flags: 0,
                shader: (version == 900 || version == 1000).then(|| Fixed::new("Shader_SD_FixedFunction", 80)),
                layers: vec![Layer { filter_mode: 0, shading: 0, texture_id: 0, texture_animation_id: u32::MAX, coord_id: 0, alpha: 1.0, rest: vec![] }],
            }]),
            Chunk::Geosets(vec![geoset]),
            Chunk::Bones(vec![Bone {
                node: Node {
                    name: Fixed::new("Root", 80),
                    object_id: 0,
                    parent_id: u32::MAX,
                    flags: 0x100,
                    tracks: vec![
                        NodeTrack::Rotation(Track { interpolation: 1, global_sequence: -1, keys: vec![Key { frame: 0, value: [0.0, 0.0, 0.0, 1.0], tangents: None }] }),
                        NodeTrack::Translation(Track {
                            interpolation: 2,
                            global_sequence: -1,
                            keys: vec![Key { frame: 0, value: [0.0, 0.0, 1.0], tangents: Some(([0.0; 3], [0.0; 3])) }],
                        }),
                    ],
                },
                geoset_id: 0,
                geoset_animation_id: u32::MAX,
            }]),
            Chunk::Other { tag: *b"ATCH", data: vec![1, 2, 3] },
            Chunk::GeosetAnimations(vec![GeosetAnimation { alpha: 1.0, flags: 0, color: [1.0; 3], geoset_id: 0, tracks: alpha_track(&[(0, 0.0), (2000, 1.0)]) }]),
            Chunk::Pivots(vec![[0.0; 3]]),
        ],
    }
}

#[test]
fn writes_and_reads_back_every_version() {
    for version in [800, 900, 1000, 1100] {
        let m = model(version);
        let bytes = m.to_bytes().unwrap();
        let back = parse(&bytes).unwrap();
        assert_eq!(back, m, "version {version}");
        assert_eq!(back.to_bytes().unwrap(), bytes);
    }
}

#[test]
fn what_it_says_of_itself() {
    let m = model(800);
    assert_eq!(m.version(), 800);
    assert_eq!(m.info().unwrap().name.text(), "Cliff");
    assert_eq!(m.textures()[0].replaceable_id, 11);
    assert_eq!(m.geosets()[0].faces, [0, 1, 2]);
    assert_eq!(m.sequences()[0].name.text(), "Stand");
    assert!(m.global_sequences().is_empty());
    let root = &m.bones()[0].node;
    assert_eq!((root.name.text(), root.parent(), root.translation().unwrap().keys[0].value), ("Root".to_string(), None, [0.0, 0.0, 1.0]));
}

#[test]
fn says_where_it_breaks() {
    assert!(parse(b"MDLY").unwrap_err().message.contains("MDLX"));
    let mut bytes = model(800).to_bytes().unwrap();
    // The last chunk (PIVT) one byte short.
    bytes.pop();
    let e = parse(&bytes).unwrap_err();
    assert!(e.message.contains("PIVT"), "{e}");
    // A geoset whose VRTX tag is wrong.
    let at = bytes.windows(4).position(|w| w == b"VRTX").unwrap();
    let mut broken = model(800).to_bytes().unwrap();
    broken[at] = b'X';
    let e = parse(&broken).unwrap_err();
    assert!(e.message.contains("GEOS") && e.message.contains("VRTX expected"), "{e}");
    assert_eq!(e.offset, at);
}

#[test]
fn fixed_strings_keep_their_bytes() {
    let f = Fixed(b"Stand\0junk\0\0".to_vec());
    assert_eq!(f.text(), "Stand");
    assert_eq!(Fixed::new("ab", 4).0, b"ab\0\0");
}

/// Every model in the game's archives reads and writes back as it was:
/// `MDX_GAME` a game folder (War3.mpq, War3x.mpq, War3Patch.mpq).
#[test]
#[ignore]
fn corpus() {
    let Some(game) = std::env::var_os("MDX_GAME") else { return };
    let (mut read, mut failed, mut ribbons, mut lights) = (0, Vec::new(), 0, 0);
    for name in ["War3.mpq", "War3x.mpq", "War3Patch.mpq"] {
        let Ok(archive) = storm_rs::MpqArchive::open(std::path::Path::new(&game).join(name)) else { continue };
        for file in archive.list_files().into_iter().filter(|f| f.to_ascii_lowercase().ends_with(".mdx")) {
            let Ok(bytes) = archive.read_file(&file) else { continue };
            read += 1;
            match parse(&bytes) {
                Ok(m) if m.to_bytes().unwrap() == bytes => {
                    ribbons += m.ribbons().len();
                    lights += m.lights().len();
                }
                Ok(_) => failed.push(format!("{name}/{file}: written back differently")),
                Err(e) => failed.push(format!("{name}/{file}: {e}")),
            }
        }
    }
    eprintln!("{read} models, {} failed; {ribbons} ribbons, {lights} lights read", failed.len());
    for f in failed.iter().take(20) {
        eprintln!("  {f}");
    }
    assert!(read > 0 && failed.is_empty());
}

/// A `KGAO` track of `keys`, no interpolation.
fn alpha_track(keys: &[(i32, f32)]) -> Vec<u8> {
    let mut w = Writer::new();
    w.bytes(b"KGAO");
    w.u32(keys.len() as u32);
    w.u32(0);
    w.i32(-1);
    for (frame, value) in keys {
        w.i32(*frame);
        w.f32(*value);
    }
    w.into_bytes()
}

#[test]
fn a_geoset_hidden_at_the_start_of_stand() {
    let mut m = model(800);
    // Hidden at 0 (Stand's start, 0..1000), shown from 2000 on.
    assert!(!m.shown(0, "Stand"));
    assert!(m.shown(1, "Stand"), "a geoset no animation names is shown");
    // A Stand from 2000: shown there.
    for c in &mut m.chunks {
        if let Chunk::Sequences(s) = c {
            s[0].start = 2000;
            s[0].end = 3000;
        }
    }
    assert!(m.shown(0, "stand"));
    let a = &m.geoset_animations()[0];
    assert_eq!(a.alpha_track().unwrap().keys.len(), 2);
    assert_eq!(a.alpha_at(2500, 2000, 3000), 1.0);
}
