use super::*;
use crate::Chunk;

/// A layer's filter mode without a name is drawn as none (the game's
/// 0x6F5103F0); the named ones as they are.
#[test]
fn a_filter_mode_without_a_name_draws_as_none() {
    let mut m = crate::tests::model(800);
    // Its geoset hidden at the start of Stand: shown here.
    m.chunks.retain(|c| !matches!(c, Chunk::GeosetAnimations(_)));
    for (mode, drawn) in [(3, 3), (4, 4), (6, 6), (7, 0), (12257548, 0)] {
        for c in m.chunks.iter_mut() {
            if let Chunk::Materials(ms) = c {
                ms[0].layers[0].filter_mode = mode;
            }
        }
        let v = draw("x.mdx", &m, &[], &mut |_| 0, anim::WORLD_EDITOR, &[]);
        assert_eq!(v.geosets[0].layers[0].filter_mode, drawn, "{mode}");
    }
}
