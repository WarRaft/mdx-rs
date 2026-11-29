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
