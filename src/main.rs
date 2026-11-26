//! `mdx-rs`: checks models and says what's in them. See `usage`.

use std::process::ExitCode;

fn usage() {
    eprintln!("usage: mdx-rs <model.mdx>...   read each, write it back, compare; say what's in it");
    eprintln!("       mdx-rs --mdl <model.mdx>   its text form, MDL");
}

fn check(path: &str) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    let m = mdx_rs::parse_file(&bytes).map_err(|e| format!("{path}: {e}"))?;
    let back = m.to_bytes().map_err(|e| format!("{path}: {e}"))?;
    // A text model: its binary form against itself.
    let bytes = if bytes.starts_with(&mdx_rs::MAGIC) { bytes } else { mdx_rs::parse(&back).and_then(|b| b.to_bytes()).map_err(|e| format!("{path}: {e}"))? };
    if back != bytes {
        return Err(format!("{path}: read, but written back differently"));
    }
    let name = m.info().map(|i| i.name.text()).unwrap_or_default();
    let vertices: usize = m.geosets().iter().map(|g| g.vertices.len()).sum();
    let triangles: usize = m.geosets().iter().map(|g| g.faces.len() / 3).sum();
    let textures: Vec<String> = m
        .textures()
        .iter()
        .map(|t| if t.replaceable_id != 0 { format!("replaceable {}", t.replaceable_id) } else { t.path.text() })
        .collect();
    let lights: Vec<String> = m
        .lights()
        .iter()
        .map(|l| format!("{} (node tracks {}) kind {} colour {:?} x{} ambient {:?} x{} tracks {:?}", l.node.name.text(), l.node.tracks.len(), l.kind, l.color, l.intensity, l.ambient_color, l.ambient_intensity, l.tracks.iter().map(|(t, _)| String::from_utf8_lossy(t).into_owned()).collect::<Vec<_>>()))
        .collect();
    Ok(format!(
        "{path}: \"{name}\", version {}, {} geosets ({vertices} vertices, {triangles} triangles), {} materials, textures: {}, sequences: {}{}",
        m.version(),
        m.geosets().len(),
        m.materials().len(),
        textures.join(", "),
        m.sequences().iter().map(|s| format!("{} {}..{}", s.name.text(), s.start, s.end)).collect::<Vec<_>>().join(", "),
        if lights.is_empty() { String::new() } else { format!(", lights: {}", lights.join("; ")) }
    ))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        usage();
        return ExitCode::from(2);
    }
    if let [flag, path] = args.as_slice()
        && flag == "--mdl"
    {
        let text = std::fs::read(path).map_err(|e| e.to_string()).and_then(|b| mdx_rs::parse_file(&b)).and_then(|m| mdx_rs::mdl::to_mdl(&m));
        return match text {
            Ok(t) => {
                print!("{t}");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{path}: {e}");
                ExitCode::FAILURE
            }
        };
    }
    let mut ok = true;
    for path in &args {
        match check(path) {
            Ok(line) => println!("{line}"),
            Err(e) => {
                eprintln!("{e}");
                ok = false;
            }
        }
    }
    if ok { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
