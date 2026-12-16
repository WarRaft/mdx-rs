//! What a model's lights (`LITE`) give what's around it, baked through
//! its `Stand`, as the game takes them (Game.dll 1.26a 0x6F50DBD0): the
//! light's place, its colour and the ambient one's, each with its
//! strength. Its attenuation's start and end aren't read: every light
//! weakens alike, by `1 / (1 + FADE * d * d)`.

use crate::Model;

use super::anim::{Skeleton, Timeline};

/// Floats a light's frame has: its place (the model's units), its colour
/// times its strength, the ambient colour times its, both strengths (by
/// which the game picks the strongest at a place); none when hidden.
pub const LIGHT_FRAME: usize = 11;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Light {
    pub fps: f32,
    /// [`LIGHT_FRAME`] floats a frame; one frame when nothing changes.
    pub frames: Vec<f32>,
}

/// The model's lights that shine from a place: omnidirectional ones (a
/// directional one is a day and night model's).
pub fn lights(m: &Model) -> Vec<Light> {
    if !m.lights().iter().any(|l| l.kind == 0) {
        return Vec::new();
    }
    let sk = Skeleton::of(m);
    let tl = Timeline::of(m);
    let worlds: Vec<_> = (0..tl.frames.max(1)).map(|f| sk.world(m, &tl, f)).collect();
    let pivots = m.pivots();
    m.lights()
        .iter()
        .filter(|l| l.kind == 0)
        .map(|l| {
            let pivot = pivots.get(l.node.object_id as usize).copied().unwrap_or_default();
            let mut frames = Vec::with_capacity(worlds.len() * LIGHT_FRAME);
            for (f, world) in worlds.iter().enumerate() {
                let node = world.get(&l.node.object_id).copied().unwrap_or_else(super::anim::identity);
                let mut at = super::anim::identity();
                at[12..15].copy_from_slice(&pivot);
                let place = super::anim::mul(&node, &at);
                let number = |tag, v| super::anim::track_at(m, &tl, f, l.number(tag), v);
                let (frame, since) = tl.at(f);
                let color = |tag, v| super::anim::color_at(l.color(tag), v, frame, tl.start, tl.end, since, m.global_sequences());
                let shown = if number(b"KLAV", 1.0) > 0.0 { 1.0 } else { 0.0 };
                let (own, ambient) = (number(b"KLAI", l.intensity).max(0.0) * shown, number(b"KLBI", l.ambient_intensity).max(0.0) * shown);
                frames.extend(&place[12..15]);
                frames.extend(color(b"KLAC", l.color).map(|v| v * own));
                frames.extend(color(b"KLBC", l.ambient_color).map(|v| v * ambient));
                frames.extend([own, ambient]);
            }
            if frames.chunks(LIGHT_FRAME).all(|f| f == &frames[..LIGHT_FRAME]) {
                frames.truncate(LIGHT_FRAME);
            }
            Light { fps: tl.fps(), frames }
        })
        .collect()
}

#[cfg(test)]
#[path = "view.lights.test.rs"]
mod tests;
