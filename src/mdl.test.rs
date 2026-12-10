use super::*;
use crate::Chunk;

const BOX: &str = r#"// A box, as the game's tools write one.
Version {
	FormatVersion 800,
}
Model "Box" {
	NumGeosets 1,
	BlendTime 150,
	MinimumExtent { -64, -64, 0 },
	MaximumExtent { 64, 64, 128 },
}
Sequences 2 {
	Anim "Stand" {
		Interval { 0, 1000 },
		MinimumExtent { -64, -64, 0 },
		MaximumExtent { 64, 64, 128 },
		BoundsRadius 90.5,
	}
	Anim "Death" {
		Interval { 1000, 2000 },
		NonLooping,
		Rarity 2,
	}
}
GlobalSequences 1 {
	Duration 3000,
}
Textures 2 {
	Bitmap {
		Image "Textures\Box.blp",
		WrapWidth,
	}
	Bitmap {
		Image "",
		ReplaceableId 1,
	}
}
Materials 1 {
	Material {
		PriorityPlane -1,
		Layer {
			FilterMode Additive,
			Unshaded,
			TwoSided,
			static TextureID 0,
			Alpha 2 {
				Linear,
				0: 1,
				1000: 0.5,
			}
		}
	}
}
Geoset {
	Vertices 3 {
		{ -64, -64, 0 },
		{ 64, 64, 128 },
		{ 64, -64, 0 },
	}
	Normals 3 {
		{ 0, 0, 1 },
		{ 0, 0, 1 },
		{ 0, 0, 1 },
	}
	TVertices 3 {
		{ 0, 0 },
		{ 1, 1 },
		{ 1, 0 },
	}
	VertexGroup {
		0,
		0,
		0,
	}
	Faces 1 3 {
		Triangles {
			{ 0, 1, 2 },
		}
	}
	Groups 1 1 {
		Matrices { 0 },
	}
	MinimumExtent { -64, -64, 0 },
	MaximumExtent { 64, 64, 128 },
	BoundsRadius 90.5,
	Anim {
		BoundsRadius 90.5,
	}
	MaterialID 0,
	SelectionGroup 0,
}
GeosetAnim {
	static Alpha 1,
	static Color { 0.25, 0.5, 1 },
	GeosetId 0,
}
Bone "Root" {
	ObjectId 0,
	GeosetId 0,
	GeosetAnimId None,
	Rotation 2 {
		Hermite,
		GlobalSeqId 0,
		0: { 0, 0, 0, 1 },
			InTan { 0, 0, 0, 1 },
			OutTan { 0, 0, 0, 1 },
		1500: { 0, 0, 1, 0 },
			InTan { 0, 0, 1, 0 },
			OutTan { 0, 0, 1, 0 },
	}
}
Helper "Spin" {
	ObjectId 1,
	Parent 0,
	Billboarded,
	DontInherit { Rotation },
}
ParticleEmitter2 "Sparks" {
	ObjectId 2,
	Parent 1,
	static Speed 100,
	static Variation 0.1,
	static Latitude 0.5,
	static Gravity 10,
	Visibility 1 {
		DontInterp,
		0: 1,
	}
	EmissionRate 1 {
		DontInterp,
		0: 25,
	}
	static Width 8,
	static Length 8,
	Additive,
	Rows 2,
	Columns 4,
	Head,
	TailLength 0,
	Time 0.3,
	SegmentColor {
		Color { 0, 0, 1 },
		Color { 0, 1, 0 },
		Color { 1, 0, 0 },
	},
	Alpha { 255, 128, 0 },
	ParticleScaling { 1, 2, 3 },
	LifeSpanUVAnim { 0, 7, 1 },
	DecayUVAnim { 0, 0, 1 },
	TailUVAnim { 0, 0, 1 },
	TailDecayUVAnim { 0, 0, 1 },
	TextureID 0,
	LifeSpan 1.5,
	ModelSpace,
}
RibbonEmitter "Trail" {
	ObjectId 3,
	static HeightAbove 10,
	static HeightBelow 5,
	static Alpha 0.8,
	static Color { 0.1, 0.2, 0.3 },
	static TextureSlot 0,
	LifeSpan 0.5,
	EmissionRate 30,
	Rows 1,
	Columns 1,
	MaterialID 0,
	Gravity 0,
}
EventObject "SNDxDEAT" {
	ObjectId 4,
	EventTrack 1 {
		1200,
	}
}
Attachment "Origin Ref" {
	ObjectId 5,
	AttachmentID 0,
}
PivotPoints 6 {
	{ 0, 0, 0 },
	{ 0, 0, 64 },
	{ 0, 0, 64 },
	{ 0, 0, 0 },
	{ 0, 0, 0 },
	{ 0, 0, 0 },
}
"#;

#[test]
fn a_box_with_its_animations_emitters_and_nodes() {
    let m = parse(BOX.as_bytes()).unwrap();
    assert_eq!(m.version(), 800);
    let info = m.info().unwrap();
    assert_eq!(info.name.text(), "Box");
    assert_eq!((info.extent.min, info.blend_time), ([-64.0, -64.0, 0.0], 150));
    let s = m.sequences();
    assert_eq!((s[0].name.text(), s[0].start, s[0].end, s[0].extent.radius), ("Stand".into(), 0, 1000, 90.5));
    assert_eq!((s[1].flags, s[1].rarity), (1, 2.0));
    assert_eq!(m.global_sequences(), [3000]);
    let t = m.textures();
    assert_eq!((t[0].path.text(), t[0].flags), ("Textures\\Box.blp".into(), 1));
    assert_eq!((t[1].path.text(), t[1].replaceable_id), (String::new(), 1));
    let mat = &m.materials()[0];
    assert_eq!((mat.priority_plane, mat.shader.is_none()), (-1, true));
    let l = &mat.layers[0];
    assert_eq!((l.filter_mode, l.shading, l.texture_id, l.texture_animation_id, l.alpha), (3, 1 | 16, 0, u32::MAX, 1.0));
    assert!(l.rest.starts_with(b"KMTA"));
    let g = &m.geosets()[0];
    assert_eq!((g.vertices.len(), g.faces.as_slice(), g.face_types.as_slice(), g.face_groups.as_slice()), (3, [0, 1, 2].as_slice(), [4].as_slice(), [3].as_slice()));
    assert_eq!((g.matrix_groups.as_slice(), g.matrix_indices.as_slice(), g.uv_sets[0][1]), ([1].as_slice(), [0].as_slice(), [1.0, 1.0]));
    assert_eq!((g.extent.radius, g.sequence_extents.len(), g.lod.is_none()), (90.5, 1, true));
    // The static colour the other way round; the flag that it applies.
    let a = &m.geoset_animations()[0];
    assert_eq!((a.color, a.flags, a.geoset_id), ([1.0, 0.5, 0.25], 2, 0));
    let bone = &m.bones()[0];
    assert_eq!((bone.node.name.text(), bone.node.object_id, bone.node.flags, bone.geoset_id), ("Root".into(), 0, 0x100, 0));
    let r = bone.node.rotation().unwrap();
    assert_eq!((r.interpolation, r.global_sequence, r.keys.len(), r.keys[1].frame), (2, 0, 2, 1500));
    assert_eq!(r.keys[1].tangents, Some(([0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 1.0, 0.0])));
    let h = &m.helpers()[0];
    assert_eq!((h.object_id, h.parent(), h.flags), (1, Some(0), 0x8 | 0x2));
    let e = &m.emitters2()[0];
    assert_eq!((e.node.flags, e.speed, e.latitude, e.filter_mode, e.rows, e.columns), (0x1000 | 0x80000, 100.0, 0.5, 1, 2, 4));
    assert_eq!((e.segment_colors[0], e.segment_alphas, e.segment_scaling, e.head_intervals), ([1.0, 0.0, 0.0], [255, 128, 0], [1.0, 2.0, 3.0], [0, 7, 1]));
    assert_eq!((e.life_span, e.time_middle), (1.5, 0.3));
    let rb = &m.ribbons()[0];
    assert_eq!((rb.height_above, rb.alpha, rb.color, rb.emission_rate), (10.0, 0.8, [0.3, 0.2, 0.1], 30));
    assert_eq!(m.pivots().len(), 6);
    // The events and the attachment as their chunks' bytes.
    let other = |tag: &[u8; 4]| m.chunks.iter().find_map(|c| if let Chunk::Other { tag: t, data } = c { (t == tag).then_some(data.len()) } else { None });
    assert_eq!(other(b"EVTS"), Some(96 + 16));
    assert_eq!(other(b"ATCH"), Some(4 + 96 + 256 + 8));
    // Written as a binary file and read back the same.
    assert_eq!(crate::parse(&m.to_bytes().unwrap()).unwrap(), m);
}

#[test]
fn reforged_layers_by_slot_and_skins() {
    let text = r#"Version { FormatVersion 1100, }
Textures 2 { Bitmap { Image "a_diffuse.dds", } Bitmap { Image "a_normal.dds", } }
Materials 1 { Material { Shader "Shader_HD_DefaultUnit", Layer { FilterMode None, static TextureID 0, static TextureID 1, } } }
Geoset {
	Vertices 1 { { 1, 2, 3 }, }
	Normals 1 { { 0, 0, 1 }, }
	TVertices 1 { { 0, 0 }, }
	Tangents 1 { { 1, 0, 0, 1 }, }
	SkinWeights 8 { 0, 1, 0, 0, 200, 55, 0, 0, }
	VertexGroup { 0, }
	Faces 1 0 { Triangles { } }
	Groups 1 1 { Matrices { 0 }, }
	MaterialID 0,
	SelectionGroup 0,
	LevelOfDetail 0,
	Name "Mesh",
}
"#;
    let m = parse(text.as_bytes()).unwrap();
    let l = &m.materials()[0].layers[0];
    assert_eq!(l.textures(1100).unwrap(), [crate::SlotTexture { slot: 0, texture_id: 0 }, crate::SlotTexture { slot: 1, texture_id: 1 }]);
    let g = &m.geosets()[0];
    assert_eq!(g.lod.as_ref().map(|(n, name)| (*n, name.text())), Some((0, "Mesh".into())));
    assert_eq!(g.tangents.as_deref(), Some([[1.0, 0.0, 0.0, 1.0]].as_slice()));
    assert_eq!(g.skin_of(1100), Some(vec![[0, 1, 0, 0, 200, 55, 0, 0]]));
}

#[test]
fn errors_at_their_lines() {
    let e = |text: &str| parse(text.as_bytes()).unwrap_err().to_string();
    assert_eq!(e("Model \"x\" {}"), "line 1: `Version` expected, `Model` found");
    assert_eq!(e("Version {\n FormatVersion 700,\n}"), "line 3: version 700: 800, 900, 1000, 1100, 1200, 1300, 1400, 1500, 1600, 1700, 1800 are known");
    assert_eq!(e("Version { FormatVersion 800, }\nModel \"x\" {\n Colour 1,\n}"), "line 3: Model: no field `Colour`");
    assert_eq!(e("Version { FormatVersion 800, }\nWhatever {}"), "line 2: no section `Whatever`");
    assert_eq!(e("Version { FormatVersion 800, }\nModel \"x {"), "line 2: a string that doesn't end");
    assert_eq!(e("Version { FormatVersion 800, }\nModel \"x\" {\n BlendTime"), "line 3: the file ends early");
    assert_eq!(e("Version { FormatVersion 800, }\nModel \"x\" {\n BlendTime soon,\n}"), "line 3: a whole number expected, `soon` found");
}

/// Every `.mdl` under `MDL_CORPUS` reads, and its binary form writes back
/// the same.
#[test]
#[ignore]
fn corpus() {
    fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("mdl")) {
                out.push(p);
            }
        }
    }
    let mut files = Vec::new();
    walk(std::path::Path::new(&std::env::var("MDL_CORPUS").expect("MDL_CORPUS")), &mut files);
    let mut bad = Vec::new();
    for f in &files {
        match parse(&std::fs::read(f).unwrap()) {
            Ok(m) => {
                if crate::parse(&m.to_bytes().unwrap()).as_ref() != Ok(&m) {
                    bad.push(format!("{}: differs written back", f.display()));
                }
            }
            Err(e) => bad.push(format!("{}: {e}", f.display())),
        }
    }
    eprintln!("{} .mdl read", files.len() - bad.len());
    assert!(bad.is_empty(), "{} of {}:\n{}", bad.len(), files.len(), bad.join("\n"));
}

#[test]
fn a_file_binary_or_text() {
    let m = crate::parse_file(BOX.as_bytes()).unwrap();
    assert_eq!(crate::parse_file(&m.to_bytes().unwrap()).unwrap(), m);
    assert_eq!(crate::parse_file(b"Version { FormatVersion 1, }").unwrap_err(), "MDL: line 1: version 1: 800, 900, 1000, 1100, 1200, 1300, 1400, 1500, 1600, 1700, 1800 are known");
}

#[test]
fn written_as_text_and_read_back_the_same() {
    let bytes = to_mdx(BOX.as_bytes()).unwrap();
    let m = crate::parse(&bytes).unwrap();
    let text = to_mdl(&m).unwrap();
    assert_eq!(to_mdx(text.as_bytes()).unwrap(), bytes, "{text}");
    // A static colour the other way round from the file's.
    assert!(text.contains("static Color { 0.25, 0.5, 1 },"), "{text}");
}

/// Every model of the game's archives (`MDX_GAME`, 1.26a) and of a
/// Reforged install (`CASC_GAME`) written as text and read back: the
/// file's bytes again. What fails, grouped by why.
#[test]
#[ignore]
fn every_game_model_through_text() {
    let mut models: Vec<(String, Vec<u8>)> = Vec::new();
    if let Some(game) = std::env::var_os("MDX_GAME") {
        for name in ["War3.mpq", "War3x.mpq", "War3Patch.mpq"] {
            let Ok(archive) = storm_rs::MpqArchive::open(std::path::Path::new(&game).join(name)) else { continue };
            for file in archive.list_files().into_iter().filter(|f| f.to_ascii_lowercase().ends_with(".mdx")) {
                if let Ok(bytes) = archive.read_file(&file) {
                    models.push((format!("{name}/{file}"), bytes));
                }
            }
        }
    }
    if let Some(game) = std::env::var_os("CASC_GAME") {
        let s = casc_rs::Storage::open(std::path::Path::new(&game)).unwrap();
        let limit: usize = std::env::var("CASC_LIMIT").ok().and_then(|v| v.parse().ok()).unwrap_or(usize::MAX);
        for e in s.entries.iter().filter(|e| e.name.to_ascii_lowercase().ends_with(".mdx") && s.has(&e.name)).take(limit) {
            if let Ok(bytes) = s.read(&e.name) {
                models.push((e.name.clone(), bytes));
            }
        }
    }
    let mut why: std::collections::BTreeMap<String, (usize, String)> = Default::default();
    let mut same = 0;
    for (name, bytes) in &models {
        let Ok(m) = crate::parse(bytes) else { continue };
        let Ok(original) = m.to_bytes() else { continue };
        let result = to_mdl(&m).and_then(|t| to_mdx(t.as_bytes()).map_err(|e| format!("read back: {e}")));
        let key = match result {
            Ok(b) if b == original => {
                same += 1;
                continue;
            }
            Ok(b) => {
                // Where it differs: the first chunk.
                let (a, c) = (crate::parse(&original).unwrap(), crate::parse(&b));
                match c {
                    Ok(c) => a.chunks.iter().zip(&c.chunks).find(|(x, y)| x != y).map_or("chunks' order or count".to_string(), |(x, _)| format!("differs in {}", chunk_tag(x))),
                    Err(e) => format!("its bytes don't read: {e}"),
                }
            }
            // Grouped without numbers and names.
            Err(e) => e.split('"').enumerate().filter(|(i, _)| i % 2 == 0).map(|(_, p)| p).collect::<String>().chars().filter(|c| !c.is_ascii_digit()).collect(),
        };
        let x = why.entry(key).or_insert((0, name.clone()));
        x.0 += 1;
    }
    eprintln!("{} models, {same} the same through text", models.len());
    for (k, (n, ex)) in &why {
        eprintln!("{n:6} {k}  e.g. {ex}");
    }
    assert!(why.is_empty());
}

fn chunk_tag(c: &Chunk) -> String {
    match c {
        Chunk::Other { tag, .. } => String::from_utf8_lossy(tag).into_owned(),
        other => format!("{other:?}").split(['(', ' ', '{']).next().unwrap_or("").to_string(),
    }
}

#[test]
#[ignore]
fn probe_one() {
    let one = std::env::var("ONE").unwrap();
    let bytes = if let Some(game) = std::env::var_os("CASC_GAME") {
        casc_rs::Storage::open(std::path::Path::new(&game)).unwrap().read(&one).unwrap()
    } else {
        let game = std::env::var_os("MDX_GAME").unwrap();
        let (arch, file) = one.split_once('/').unwrap();
        storm_rs::MpqArchive::open(std::path::Path::new(&game).join(arch)).unwrap().read_file(file).unwrap()
    };
    let m = crate::parse(&bytes).unwrap();
    let text = match to_mdl(&m) {
        Ok(t) => t,
        Err(e) => {
            for c in &m.chunks {
                if let Chunk::Other { tag: t, data } = c && (t == b"CORN" || t == b"CAMS") {
                    eprintln!("{}: {:02x?}", String::from_utf8_lossy(t), &data[..data.len().min(120)]);
                }
            }
            panic!("{e}");
        }
    };
    let back = crate::parse(&to_mdx(text.as_bytes()).unwrap()).unwrap();
    for (a, b) in m.chunks.iter().zip(&back.chunks) {
        if a != b {
            let (sa, sb) = (format!("{a:?}"), format!("{b:?}"));
            let at = sa.bytes().zip(sb.bytes()).position(|(x, y)| x != y).unwrap_or(0);
            eprintln!("A: …{}…\nB: …{}…", &sa[at.saturating_sub(300)..(at + 200).min(sa.len())], &sb[at.saturating_sub(300)..(at + 200).min(sb.len())]);
            break;
        }
    }
}

#[test]
fn highlighted() {
    use parser_rs::semantic::SemanticType as T;
    let src = "Geoset { // one\n\tFilterMode Blend,\n\tUnshaded,\n\tstatic Alpha 0.5,\n\tTranslation 1 {\n\t\tHermite,\n\t\t100: { 1, 2, 3 },\n\t}\n\tImage \"Textures\\\\A.blp\",\n}\n";
    let got: Vec<(usize, usize, T)> = semantic_tokens(src).iter().map(|t| (t.line, t.start_col, t.ty)).collect();
    assert_eq!(got, [
        (1, 1, T::Keyword), (1, 10, T::Comment),
        (2, 2, T::Property), (2, 13, T::EnumMember),
        (3, 2, T::EnumMember),
        (4, 2, T::Keyword), (4, 9, T::Property), (4, 15, T::Number),
        (5, 2, T::Keyword), (5, 14, T::Number),
        (6, 3, T::EnumMember),
        (7, 3, T::Number), (7, 10, T::Number), (7, 13, T::Number), (7, 16, T::Number),
        (9, 2, T::Property), (9, 8, T::String),
    ]);
}

#[test]
fn node_flags_no_word_says_go_through_the_text() {
    // A helper flagged a bone (0x100, as some maps' models are), and a bit
    // nothing names (0x200000).
    let text = BOX.replacen("Helper \"", "Helper \"", 1);
    let at = text.find("Helper \"").expect("BOX has a helper");
    let open = at + text[at..].find('{').unwrap() + 1;
    let with = format!("{}\n\tNodeFlags 2097408,{}", &text[..open], &text[open..]);
    let bytes = to_mdx(with.as_bytes()).unwrap();
    let m = crate::parse(&bytes).unwrap();
    assert_eq!(m.helpers()[0].flags & 0x200100, 0x200100);
    let back = to_mdl(&m).unwrap();
    assert!(back.contains("NodeFlags 2097408,"), "{back}");
    assert_eq!(to_mdx(back.as_bytes()).unwrap(), bytes);
}

/// A fixed name written over a longer one keeps the rest: in the text
/// after `+`, and back in the bytes.
#[test]
fn what_a_name_field_holds_after_its_end_is_kept() {
    let u32 = |n: u32| n.to_le_bytes().to_vec();
    let mut name = vec![0u8; 80];
    name[..5].copy_from_slice(b"Ghost");
    let mut file = vec![0u8; 260];
    file[252..255].copy_from_slice(b"PDR");
    file[256] = b'"';
    file[257] = 0xC8;
    let modl: Vec<u8> = [name, file, vec![0; 28], u32(0)].concat();
    let bytes: Vec<u8> = [b"MDLX".to_vec(), b"VERS".to_vec(), u32(4), u32(800), b"MODL".to_vec(), u32(modl.len() as u32), modl].concat();
    let model = crate::parse(&bytes).unwrap();
    let text = to_mdl(&model).unwrap();
    assert!(text.contains(r#"AnimationFile "" + "\0{252}PDR\0\x22\xC8","#), "{text}");
    assert_eq!(to_mdx(text.as_bytes()).unwrap(), bytes);
    assert_eq!(tail_text(b"\0a\0\0b"), r"\0a\0{2}b");
}

/// What the text once couldn't say, kept: a shader's name with a rest
/// (900, 1000), faces in several groups of other kinds, a geoset
/// animation's flags no word says, an empty chunk.
#[test]
fn what_the_text_once_lost_is_kept() {
    // A shader's name with a rest (900, 1000: a fixed field).
    for version in ["900", "1000"] {
        let text = BOX.replace("FormatVersion 800,", &format!("FormatVersion {version},")).replace("\tMaterial {\n", "\tMaterial {\n\t\tShader \"Shader_HD_DefaultUnit\" + \"\\0X\",\n");
        let bytes = to_mdx(text.as_bytes()).unwrap();
        let again = to_mdl(&crate::parse(&bytes).unwrap()).unwrap();
        assert!(again.contains(r#"Shader "Shader_HD_DefaultUnit" + "\0X","#), "{again}");
        assert_eq!(to_mdx(again.as_bytes()).unwrap(), bytes);
    }
    // (The tests' model is one 800 has as text.)
    for version in [800] {
        let mut m = crate::tests::model(version);
        // (Its ATCH is three bytes of nothing: no text has it.)
        m.chunks.retain(|c| !matches!(c, Chunk::Other { tag, .. } if tag == b"ATCH"));
        for c in &mut m.chunks {
            match c {
                Chunk::Materials(ms) => {
                    if let Some(s) = &mut ms[0].shader {
                        s.0[20] = b'Z';
                    }
                }
                Chunk::Geosets(gs) => {
                    let g = &mut gs[0];
                    g.faces = vec![0, 1, 2, 0, 1, 2];
                    g.face_types = vec![4, 5];
                    g.face_groups = vec![3, 3];
                }
                Chunk::GeosetAnimations(a) => {
                    a[0].flags = 26;
                    a[0].color = [0.5, 1.0, 1.0];
                }
                _ => {}
            }
        }
        m.chunks.push(Chunk::Other { tag: *b"PREM", data: vec![] });
        // (In the game's order, which the text's reader writes.)
        let written = m.to_bytes().unwrap();
        let mut chunks = Vec::new();
        let mut i = 4;
        while i < written.len() {
            let n = u32::from_le_bytes(written[i + 4..i + 8].try_into().unwrap()) as usize;
            chunks.push(&written[i..i + 8 + n]);
            i += 8 + n;
        }
        chunks.sort_by_key(|c| ORDER.iter().position(|o| o[..] == c[..4]).unwrap_or(ORDER.len()));
        let bytes: Vec<u8> = [&written[..4]].into_iter().chain(chunks).flatten().copied().collect();
        let text = to_mdl(&crate::parse(&bytes).unwrap()).unwrap();
        assert!(text.contains("TriangleStrip {") && text.contains("GeosetAnimFlags 26,") && text.contains("EmptyChunk \"PREM\","), "{text}");
        assert_eq!(to_mdx(text.as_bytes()).unwrap(), bytes, "version {version}: {text}");
    }
}

/// A layer's filter mode without a name (a tool's leavings: Edemium's
/// BlackHole.mdx has 12257548; the game reads any, 0x6F7A85C0): its
/// number in the text, the same bytes back.
#[test]
fn a_filter_mode_without_a_name_is_its_number() {
    let text = BOX.replacen("FilterMode Additive,", "FilterMode 12257548,", 1);
    assert_ne!(text, BOX, "BOX has a layer");
    let bytes = to_mdx(text.as_bytes()).unwrap();
    let m = crate::parse(&bytes).unwrap();
    let back = to_mdl(&m).unwrap();
    assert!(back.contains("FilterMode 12257548,"), "{back}");
    assert_eq!(to_mdx(back.as_bytes()).unwrap(), bytes);
    assert!(to_mdx(BOX.replacen("FilterMode Additive,", "FilterMode Glow,", 1).as_bytes()).is_err());
}

/// A chunk no section is for: its bytes in hex, back in its place (in
/// the middle here, after `MODL`).
#[test]
fn a_chunk_no_section_is_for_keeps_its_bytes_and_place() {
    let bytes = to_mdx(BOX.as_bytes()).unwrap();
    // After MAGIC, VERS (4 + 4 + 4) and MODL (its size at 16).
    let modl_end = 16 + 8 + u32::from_le_bytes(bytes[20..24].try_into().unwrap()) as usize;
    assert_eq!(&bytes[16..20], b"MODL");
    let mut with = bytes[..modl_end].to_vec();
    with.extend(b"MDVI");
    with.extend(40u32.to_le_bytes());
    with.extend((0..40u8).collect::<Vec<_>>());
    with.extend(&bytes[modl_end..]);
    let text = to_mdl(&crate::parse(&with).unwrap()).unwrap();
    assert!(text.contains("Chunk \"MDVI\" {\n\t\"000102030405060708090A0B0C0D0E0F101112131415161718191A1B1C1D1E1F\","), "{text}");
    assert_eq!(to_mdx(text.as_bytes()).unwrap(), with);
}

/// A light's kind and a collision shape as the game reads them: a kind
/// without a name its number; the game's 3 two numbers (Edemium's
/// Glow.mdx), a vertex of x and y.
#[test]
fn a_light_kind_without_a_name_and_the_game_s_collision_shapes() {
    let extra = "Light \"L\" {\n\tObjectId 9,\n\tLightType 512,\n}\nCollisionShape \"C\" {\n\tObjectId 10,\n\tCylinder,\n\tVertices 1 {\n\t\t{ 100, 50 },\n\t}\n}\nCollisionShape \"P\" {\n\tObjectId 11,\n\tPlane,\n\tVertices 2 {\n\t\t{ 1, 2, 3 },\n\t\t{ 4, 5 },\n\t}\n}\n";
    let bytes = to_mdx(format!("{BOX}{extra}").as_bytes()).unwrap();
    let m = crate::parse(&bytes).unwrap();
    let shapes: Vec<_> = m.extras().into_iter().filter_map(|e| match e.kind {
        crate::ExtraKind::Collision { shape, vertices, .. } => Some((shape, vertices)),
        _ => None,
    }).collect();
    assert_eq!(shapes, vec![(3, vec![[100.0, 50.0, 0.0]]), (1, vec![[1.0, 2.0, 3.0], [4.0, 5.0, 0.0]])]);
    let back = to_mdl(&m).unwrap();
    assert!(back.contains("LightType 512,") && back.contains("{ 100, 50 },"), "{back}");
    assert_eq!(to_mdx(back.as_bytes()).unwrap(), bytes);
}
