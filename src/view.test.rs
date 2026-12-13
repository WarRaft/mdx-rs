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

#[test]
fn a_layers_alpha_that_changes_is_baked() {
    let mdl = "Version {\n\tFormatVersion 800,\n}\nModel \"M\" {\n\tBlendTime 150,\n}\nSequences 1 {\n\tAnim \"Stand\" {\n\t\tInterval { 0, 1000 },\n\t}\n}\nTextures 1 {\n\tBitmap {\n\t\tImage \"a.blp\",\n\t}\n}\nMaterials 1 {\n\tMaterial {\n\t\tLayer {\n\t\t\tFilterMode Additive,\n\t\t\tstatic TextureID 0,\n\t\t\tAlpha 2 {\n\t\t\t\tLinear,\n\t\t\t\t0: 0,\n\t\t\t\t1000: 1,\n\t\t\t}\n\t\t}\n\t}\n}\n";
    let m = crate::mdl::parse(mdl.as_bytes()).unwrap();
    let f = anim::fading_layers(&m);
    assert_eq!((f.len(), f[0].material, f[0].layer, f[0].alpha.keys.len()), (1, 0, 0, 2));
    let a = anim::bake_rate(&m, anim::Rate::At(250)).unwrap();
    assert_eq!((a.frames, a.texanims), (1, 1));
    // Its transform none, 1 less its alpha after it.
    assert_eq!(a.matrices[a.matrices.len() - 8..], [0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 0.75, 0.0]);
}

#[test]
fn a_colour_with_no_key_in_the_animation_is_black() {
    let mdl = "Version {\n\tFormatVersion 800,\n}\nModel \"M\" {\n\tBlendTime 150,\n}\nSequences 1 {\n\tAnim \"Stand\" {\n\t\tInterval { 0, 1000 },\n\t}\n}\nGeosetAnim {\n\tAlpha 1 {\n\t\tDontInterp,\n\t\t5000: 0,\n\t}\n\tColor 1 {\n\t\tLinear,\n\t\t5000: { 1, 1, 1 },\n\t}\n\tGeosetId 0,\n}\n";
    let mut m = crate::mdl::parse(mdl.as_bytes()).unwrap();
    m.chunks.push(crate::Chunk::Geosets(vec![crate::Geoset::default()]));
    let tl = anim::Timeline::of(&m);
    assert_eq!(anim::geoset_colors(&m, &tl, 0), [0.0, 0.0, 0.0, 1.0]);
}
