use super::*;

/// Every Reforged model of a storage (CASC_GAME) saved as classic: writes,
/// reads back, its MDL too.
#[test]
#[ignore]
fn reforged_models_as_classic() {
    let Some(game) = std::env::var_os("CASC_GAME") else { return };
    let s = casc_rs::Storage::open(std::path::Path::new(&game)).unwrap();
    let (mut done, mut failed) = (0, Vec::new());
    for e in &s.entries {
        let lower = e.name.to_ascii_lowercase();
        if !lower.ends_with(".mdx") || !lower.contains("_hd.w3mod") || !s.has(&e.name) {
            continue;
        }
        let Ok(bytes) = s.read(&e.name) else { continue };
        let Ok(m) = crate::parse(&bytes) else { continue };
        match to_classic(&m).and_then(|(c, _)| crate::mdl::to_mdl(&c).map(|_| c)) {
            Ok(c) => {
                assert_eq!(c.version(), 800);
                done += 1;
            }
            Err(err) => failed.push(format!("{}: {err}", e.name)),
        }
        if done + failed.len() >= 400 {
            break;
        }
    }
    eprintln!("{done} as classic, {} failed: {:?}", failed.len(), &failed[..failed.len().min(10)]);
    assert!(failed.is_empty());
}

/// Every classic model of the game's 1.26 files (WAR3_EXTRACT, a folder)
/// in Reforged's format: writes, reads back (its MDL too), each layer's
/// texture the same, and back to classic the same as it was.
#[test]
#[ignore]
fn classic_models_as_reforged() {
    let Some(dir) = std::env::var_os("WAR3_EXTRACT") else { return };
    let mut files = Vec::new();
    let mut stack = vec![std::path::PathBuf::from(dir)];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("mdx")) {
                files.push(p);
            }
        }
    }
    let (mut done, mut failed) = (0, Vec::new());
    for f in &files {
        let Ok(m) = crate::parse(&std::fs::read(f).unwrap()) else { continue };
        let r = to_reforged(&m).and_then(|(r, _)| {
            crate::mdl::to_mdl(&r)?;
            for (a, b) in m.materials().iter().flat_map(|x| &x.layers).zip(r.materials().iter().flat_map(|x| &x.layers)) {
                // (A texture track's first key is what `diffuse` says.)
                if !a.rest.windows(4).any(|w| w == b"KMTF") && a.texture_id != b.diffuse(REFORGED) {
                    return Err(format!("a layer's texture {} became {}", a.texture_id, b.diffuse(REFORGED)));
                }
            }
            let (back, _) = to_classic(&r)?;
            // The same but for their tracks' order.
            let tracks = |l: &crate::Layer| {
                let mut v = Vec::new();
                let mut at = 0;
                while at < l.rest.len() {
                    let end = track_end(&l.rest, at).unwrap();
                    v.push(l.rest[at..end].to_vec());
                    at = end;
                }
                v.sort();
                crate::Layer { rest: v.concat(), ..l.clone() }
            };
            let norm = |mm: &Model| mm.materials().iter().map(|x| x.layers.iter().map(tracks).collect::<Vec<_>>()).collect::<Vec<_>>();
            if norm(&back) != norm(&m) {
                return Err("back to classic, its materials aren't the same".into());
            }
            Ok(())
        });
        match r {
            Ok(()) => done += 1,
            Err(e) => failed.push(format!("{}: {e}", f.display())),
        }
    }
    eprintln!("{done} as Reforged's, {} failed: {:?}", failed.len(), &failed[..failed.len().min(10)]);
    assert!(failed.is_empty());
}

#[test]
fn a_classic_model_as_reforged_and_back() {
    let mdl = "Version {\n\tFormatVersion 800,\n}\nModel \"X\" {\n\tBlendTime 150,\n}\nTextures 2 {\n\tBitmap {\n\t\tImage \"\",\n\t\tReplaceableId 1,\n\t}\n\tBitmap {\n\t\tImage \"Textures\\\\Footman.blp\",\n\t}\n}\nMaterials 1 {\n\tMaterial {\n\t\tLayer {\n\t\t\tFilterMode None,\n\t\t\tUnshaded,\n\t\t\tstatic TextureID 0,\n\t\t}\n\t\tLayer {\n\t\t\tFilterMode Blend,\n\t\t\tstatic TextureID 1,\n\t\t\tAlpha 2 {\n\t\t\t\tLinear,\n\t\t\t\t0: 1,\n\t\t\t\t100: 0,\n\t\t\t}\n\t\t}\n\t}\n}\n";
    let m = crate::mdl::parse(mdl.as_bytes()).unwrap();
    let (r, notes) = to_reforged(&m).unwrap();
    assert_eq!(r.version(), REFORGED, "{notes:?}");
    let text = crate::mdl::to_mdl(&r).unwrap();
    assert!(text.contains("Shader \"Shader_SD_Legacy\"") && text.contains("static TextureID 1 <= 0,") && text.contains("Alpha 2 {"), "{text}");
    let (back, _) = to_classic(&r).unwrap();
    assert_eq!(back.materials(), m.materials());
    assert_eq!(to_reforged(&r).unwrap().1, ["already Reforged's (1100)"]);
}
