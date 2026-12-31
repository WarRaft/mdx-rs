use super::*;

/// The model of `mdl` text.
fn model(text: &str) -> Model {
    crate::mdl::parse(text.as_bytes()).unwrap()
}

const BOX: &str = "Version {\n\tFormatVersion 800,\n}\nModel \"Box\" {\n\tBlendTime 150,\n}\nSequences 1 {\n\tAnim \"Stand\" {\n\t\tInterval { 0, 1000 },\n\t}\n}\nTextures 2 {\n\tBitmap {\n\t\tImage \"Units\\Orc\\Box.blp\",\n\t}\n\tBitmap {\n\t\tImage \"\",\n\t\tReplaceableId 1,\n\t}\n}\nMaterials 1 {\n\tMaterial {\n\t\tLayer {\n\t\t\tFilterMode None,\n\t\t\tstatic TextureID 0,\n\t\t}\n\t}\n}\n";

/// The same model from MDL and from its MDX: the same parts; a texture's
/// path in another case and with `/`: the same part.
#[test]
fn parts_of_text_and_binary() {
    let m = model(BOX);
    let again = crate::parse(&m.to_bytes().unwrap()).unwrap();
    assert_eq!(parts(&m), parts(&again));
    let other = model(&BOX.replace("Units\\\\Orc\\\\Box.blp", "units/orc/BOX.blp"));
    assert_eq!(parts(&m), parts(&other));
    assert!(parts(&m).iter().any(|p| p.kind == "sequence_shape"));
}

/// Its texture renamed: one part changed of the rest kept, the
/// replaceable one left.
#[test]
fn rewritten_texture() {
    let m = model(BOX);
    assert_eq!(files(&m), vec![(Named::Texture(0), "Units\\Orc\\Box.blp".to_string())]);
    let mut r = m.clone();
    let n = rewrite(&mut r, |_, p| Some(format!("{}.blp", p.len())));
    assert_eq!(n, 1);
    assert_eq!(files(&r), vec![(Named::Texture(0), "17.blp".to_string())]);
    let (a, b) = (parts(&m), parts(&r));
    let changed = a.iter().zip(&b).filter(|(x, y)| x != y).count();
    assert_eq!(changed, 1);
    assert!(alike(&a, &b) > 0.5 && alike(&a, &b) < 1.0);
    let back = crate::parse(&r.to_bytes().unwrap()).unwrap();
    assert_eq!(files(&back), files(&r));
}

/// Every 1.26a model (`MDX_GAME`): its parts made, every file it names
/// renamed and read back so, the rest of its parts the same.
#[test]
#[ignore]
fn corpus() {
    let Some(game) = std::env::var_os("MDX_GAME") else { return };
    let (mut models, mut named, mut emitters) = (0, 0, 0);
    for name in ["War3.mpq", "War3x.mpq", "War3Patch.mpq"] {
        let Ok(archive) = storm_rs::MpqArchive::open(std::path::Path::new(&game).join(name)) else { continue };
        for file in archive.list_files().into_iter().filter(|f| f.to_ascii_lowercase().ends_with(".mdx")) {
            let Ok(bytes) = archive.read_file(&file) else { continue };
            let m = crate::parse(&bytes).unwrap();
            models += 1;
            let before = parts(&m);
            let mut r = m.clone();
            let n = rewrite(&mut r, |_, p| Some(format!("{:064x}.{}", p.len(), if p.to_ascii_lowercase().ends_with(".mdl") || p.to_ascii_lowercase().ends_with(".mdx") { "mdx" } else { "blp" })));
            named += n;
            emitters += files(&m).iter().filter(|(k, _)| matches!(k, Named::EmitterModel(_))).count();
            assert_eq!(n, files(&m).len(), "{file}");
            let back = crate::parse(&r.to_bytes().unwrap()).unwrap();
            assert_eq!(files(&back), files(&r), "{file}");
            let after = parts(&back);
            let renamed_kinds = ["texture", "prem"];
            assert!(before.iter().zip(&after).all(|(a, b)| a == b || renamed_kinds.contains(&a.kind.as_str())), "{file}");
            assert_eq!(before.len(), after.len(), "{file}");
            // Undressed and dressed again: as it was (what's after a name's end aside).
            let mut u = m.clone();
            let had = undress(&mut u);
            assert_eq!(had, files(&m), "{file}");
            assert!(files(&u).is_empty(), "{file}");
            dress(&mut u, |at| had.iter().find(|(h, _)| *h == at).map(|(_, p)| p.clone()));
            assert_eq!(files(&u), files(&m), "{file}");
        }
    }
    eprintln!("{models} models, {named} files named ({emitters} emitters' models)");
    assert!(models > 3000);
}

/// Two skins of one model: the same once undressed, each dressed back.
#[test]
fn undressed_the_same() {
    let model = |a: &str| crate::mdl::parse(format!("Version {{\n\tFormatVersion 800,\n}}\nModel \"Box\" {{\n\tBlendTime 150,\n}}\nTextures 3 {{\n\tBitmap {{\n\t\tImage \"{a}\",\n\t}}\n\tBitmap {{\n\t\tImage \"\",\n\t\tReplaceableId 1,\n\t}}\n\tBitmap {{\n\t\tImage \"b.blp\",\n\t}}\n}}\n").as_bytes()).unwrap();
    let (mut x, mut y) = (model("one.blp"), model("a\\longer\\name.blp"));
    let had = undress(&mut x);
    assert_eq!(had, [(Named::Texture(0), "one.blp".to_string()), (Named::Texture(2), "b.blp".to_string())]);
    undress(&mut y);
    assert_eq!(x.to_bytes().unwrap(), y.to_bytes().unwrap());
    assert_eq!(dress(&mut x, |at| had.iter().find(|(h, _)| *h == at).map(|(_, p)| p.clone())), 2);
    assert_eq!(x.to_bytes().unwrap(), model("one.blp").to_bytes().unwrap());
}

/// A sequence renamed and moved along the timeline: the same `motion`;
/// its keys changed: another; nothing moving: none.
#[test]
fn motion_is_not_the_name() {
    let motions = |name: &str, from: u32, turn: f32, still: &str| -> Vec<String> {
        let to = from + 1000;
        let text = format!(
            "Version {{\n\tFormatVersion 800,\n}}\nModel \"Box\" {{\n\tBlendTime 150,\n}}\nSequences 1 {{\n\tAnim \"{name}\" {{\n\t\tInterval {{ {from}, {to} }},\n\t}}\n}}\nBone \"{still}\" {{\n\tObjectId 0,\n\tGeosetId Multiple,\n\tGeosetAnimId None,\n\tTranslation 2 {{\n\t\tLinear,\n\t\t{from}: {{ 0, 0, 0 }},\n\t\t{to}: {{ 0, 0, {turn} }},\n\t}}\n}}\nPivotPoints 1 {{\n\t{{ 0, 0, 0 }},\n}}\n"
        );
        parts(&model(&text)).iter().filter(|p| p.kind == "motion").map(Part::hex).collect()
    };
    let a = motions("Stand", 0, 5.0, "Bone_A");
    assert_eq!(a.len(), 1);
    assert_eq!(a, motions("Walk", 3333, 5.0, "Bone_B"));
    assert_ne!(a, motions("Stand", 0, 6.0, "Bone_A"));
    assert!(motions("Stand", 0, 0.0, "Bone_A").is_empty());
}
