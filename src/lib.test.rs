use super::*;

/// A small model: a version, a texture, a material, a triangle.
pub(crate) fn model(version: u32) -> Model {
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

/// Reforged's models (`CASC_GAME`, a Reforged install; ignored): each
/// version's count, read and written back, and what fails, grouped.
#[test]
#[ignore]
fn reforged_corpus() {
    let Some(game) = std::env::var_os("CASC_GAME") else { return };
    let s = casc_rs::Storage::open(std::path::Path::new(&game)).unwrap();
    let mut versions: std::collections::BTreeMap<u32, (usize, usize, usize)> = Default::default();
    let mut errors: std::collections::BTreeMap<String, (usize, String)> = Default::default();
    for e in &s.entries {
        if !e.name.to_ascii_lowercase().ends_with(".mdx") || !s.has(&e.name) {
            continue;
        }
        let Ok(bytes) = s.read(&e.name) else { continue };
        let version = if bytes.len() > 16 && &bytes[4..8] == b"VERS" { u32::from_le_bytes(bytes[12..16].try_into().unwrap()) } else { 0 };
        let v = versions.entry(version).or_default();
        v.0 += 1;
        match parse(&bytes) {
            Ok(m) => {
                v.1 += 1;
                if m.to_bytes().unwrap() == bytes {
                    v.2 += 1;
                }
                // Each layer's textures by slot; each skin a vertex's.
                for l in m.materials().iter().flat_map(|mat| &mat.layers) {
                    if l.textures(version).is_none_or(|t| t.is_empty()) {
                        errors.entry(format!("v{version} a layer's textures not read")).or_insert((0, e.name.clone())).0 += 1;
                    }
                }
                for g in m.geosets() {
                    if g.skin_of(version).is_some_and(|s| s.len() != g.vertices.len()) {
                        errors.entry(format!("v{version} a skin not a vertex's each")).or_insert((0, e.name.clone())).0 += 1;
                    }
                }
            }
            Err(err) => {
                let text = err.to_string();
                let key = text.split(" (at ").next().unwrap_or(&text).chars().filter(|c| !c.is_ascii_digit()).collect::<String>();
                let x = errors.entry(format!("v{version} {key}")).or_insert((0, e.name.clone()));
                x.0 += 1;
            }
        }
    }
    for (v, (n, read, same)) in &versions {
        eprintln!("version {v}: {n} models, {read} read, {same} written back the same");
    }
    for (k, (n, ex)) in &errors {
        eprintln!("{n:6} {k}  e.g. {ex}");
    }
}


#[test]
fn a_reforged_layers_textures_by_slot_and_a_skin() {
    // Emissive gain, fresnel colour, opacity, team colour; shader 1; two
    // textures: 3 in slot 0, 4 in slot 1 (a KMTF of one key: 7).
    let mut rest = Vec::new();
    for v in [1.0f32, 1.0, 1.0, 1.0, 0.0, 0.0] {
        rest.extend(v.to_le_bytes());
    }
    for v in [1u32, 2, 3, 0, 4, 1] {
        rest.extend(v.to_le_bytes());
    }
    rest.extend(b"KMTF");
    for v in [1u32, 0, u32::MAX, 0, 7] {
        rest.extend(v.to_le_bytes());
    }
    let layer = Layer { filter_mode: 0, shading: 0, texture_id: 0, texture_animation_id: u32::MAX, coord_id: 0, alpha: 1.0, rest };
    assert_eq!(layer.textures(1800).unwrap(), [SlotTexture { slot: 0, texture_id: 3 }, SlotTexture { slot: 1, texture_id: 7 }]);
    assert_eq!((layer.diffuse(1800), layer.diffuse(800)), (3, 0));
    assert!(layer.textures(800).is_none());
    // A skin: a byte an entry up to 1300, two from 1400.
    let g = Geoset { skin: Some((0..16u8).collect()), ..Default::default() };
    assert_eq!(g.skin_of(1100).unwrap(), [[0, 1, 2, 3, 4, 5, 6, 7], [8, 9, 10, 11, 12, 13, 14, 15]]);
    assert_eq!(g.skin_of(1800).unwrap(), [[0x0100, 0x0302, 0x0504, 0x0706, 0x0908, 0x0b0a, 0x0d0c, 0x0f0e]]);
}

#[test]
fn attachments_events_collisions_and_cameras_read() {
    let mdl = "Version {\n\tFormatVersion 800,\n}\nModel \"X\" {\n\tBlendTime 150,\n}\nBone \"Root\" {\n\tObjectId 0,\n\tGeosetId None,\n\tGeosetAnimId None,\n}\nAttachment \"Hand Right Ref\" {\n\tObjectId 1,\n\tParent 0,\n\tAttachmentID 0,\n}\nEventObject \"SNDxFOOT\" {\n\tObjectId 2,\n\tEventTrack 2 {\n\t\t100,\n\t\t600,\n\t}\n}\nCollisionShape \"Collision\" {\n\tObjectId 3,\n\tSphere,\n\tVertices 1 {\n\t\t{ 0, 0, 50 },\n\t}\n\tBoundsRadius 40,\n}\nPivotPoints 4 {\n\t{ 0, 0, 0 },\n\t{ 10, 0, 60 },\n\t{ 0, 0, 0 },\n\t{ 0, 0, 0 },\n}\nCamera \"Portrait\" {\n\tPosition { 100, 0, 80 },\n\tFieldOfView 0.7853,\n\tFarClip 1000,\n\tNearClip 8,\n\tTarget {\n\t\tPosition { 0, 0, 60 },\n\t}\n}\n";
    let m = mdl::parse(mdl.as_bytes()).unwrap();
    let extras = m.extras();
    assert_eq!(extras.iter().map(|e| e.node.name.text()).collect::<Vec<_>>(), ["Hand Right Ref", "SNDxFOOT", "Collision"]);
    assert_eq!(extras[0].node.parent_id, 0);
    assert_eq!(extras[1].kind, ExtraKind::Event { frames: vec![100, 600], global_sequence: -1 });
    assert_eq!(extras[2].kind, ExtraKind::Collision { shape: 2, vertices: vec![[0.0, 0.0, 50.0]], radius: 40.0 });
    let c = &m.cameras()[0];
    assert_eq!((c.name.as_str(), c.position, c.target), ("Portrait", [100.0, 0.0, 80.0], [0.0, 0.0, 60.0]));
}

#[test]
#[ignore]
fn the_games_node_chunks_read_as_items() {
    fn walk(p: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(p).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() { walk(&p, out) } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("mdx")) { out.push(p) }
        }
    }
    let mut files = Vec::new();
    walk(std::path::Path::new("/Volumes/TrascendSSD/Work/War3.mpq/extract"), &mut files);
    let (mut chunks, mut bad) = (0, Vec::new());
    for f in files {
        let Ok(mut m) = crate::parse(&std::fs::read(&f).unwrap()) else { continue };
        for c in &m.chunks {
            if let Chunk::Other { tag, data } = c && matches!(tag, b"ATCH" | b"PREM" | b"CORN" | b"EVTS" | b"CLID") {
                chunks += 1;
                if node_items(tag, data).is_none() {
                    bad.push(format!("{} {}", f.display(), String::from_utf8_lossy(tag)));
                }
            }
        }
        // Nothing gone: nothing changed.
        let before = m.to_bytes().unwrap();
        m.renumber_nodes(1_000_000, u32::MAX);
        assert_eq!(m.to_bytes().unwrap(), before, "{}", f.display());
    }
    eprintln!("{chunks} chunks of nodes kept as bytes; unread: {bad:?}");
    assert!(bad.is_empty());
}

/// Reforged's skin (`SKIN`) read as node ids or as indices into the
/// geoset's matrices (`MATS`): which agrees with each vertex's matrix
/// group (its bones by node id), on the storage's HD models (CASC_GAME).
#[test]
#[ignore]
fn reforged_skin_names_nodes() {
    let Some(game) = std::env::var_os("CASC_GAME") else { return };
    let s = casc_rs::Storage::open(std::path::Path::new(&game)).unwrap();
    let (mut models, mut vertices, mut as_ids, mut as_indices, mut both, mut out_of_mats) = (0, 0u64, 0u64, 0u64, 0u64, 0u64);
    let (mut geosets, mut not_same) = (0, 0);
    let mut differ = Vec::new();
    for entry in &s.entries {
        let lower = entry.name.to_ascii_lowercase();
        if !lower.ends_with(".mdx") || !lower.contains("_hd.w3mod") || !s.has(&entry.name) {
            continue;
        }
        let Ok(bytes) = s.read(&entry.name) else { continue };
        let Ok(m) = crate::parse(&bytes) else { continue };
        let version = m.version();
        let mut counted = false;
        for g in m.geosets() {
            let Some(skin) = g.skin_raw(version) else { continue };
            if skin.len() != g.vertices.len() || g.matrix_groups.is_empty() {
                continue;
            }
            counted = true;
            geosets += 1;
            // Read as node ids, some bone not the one it is.
            not_same += skin.iter().any(|e| (0..4).any(|k| e[4 + k] > 0 && g.matrix_indices.get(e[k] as usize) != Some(&(e[k] as u32)))) as usize;
            let mut starts = Vec::new();
            let mut at = 0usize;
            for size in &g.matrix_groups {
                starts.push((at, *size as usize));
                at += *size as usize;
            }
            for (v, e) in skin.iter().enumerate() {
                let (from, size) = starts.get(g.vertex_groups.get(v).copied().unwrap_or(0) as usize).copied().unwrap_or((0, 0));
                let mut group: Vec<u32> = g.matrix_indices.get(from..from + size).unwrap_or(&[]).to_vec();
                group.sort_unstable();
                let used: Vec<u32> = (0..4).filter(|k| e[4 + k] > 0).map(|k| e[k] as u32).collect();
                let mut ids = used.clone();
                ids.sort_unstable();
                ids.dedup();
                let mut idx: Vec<u32> = used.iter().filter_map(|i| g.matrix_indices.get(*i as usize).copied()).collect();
                if idx.len() < used.len() {
                    out_of_mats += 1;
                }
                idx.sort_unstable();
                idx.dedup();
                let mut grp = group.clone();
                grp.dedup();
                vertices += 1;
                let (a, b) = (ids == grp, idx == grp);
                as_ids += a as u64;
                as_indices += b as u64;
                both += (a && b) as u64;
                if a != b && differ.len() < 5 {
                    differ.push(format!("{} v{v}: skin {used:?}, group {grp:?}, through MATS {idx:?}", entry.name));
                }
            }
        }
        models += counted as usize;
    }
    eprintln!("{geosets} skinned geosets, {not_same} of them with a bone read wrongly as a node id");
    eprintln!("{models} models, {vertices} vertices: the skin's bones as node ids agree with the matrix group {as_ids}, as indices into MATS {as_indices}, both {both}; indices past MATS {out_of_mats}");
    for d in &differ {
        eprintln!("  {d}");
    }
}
