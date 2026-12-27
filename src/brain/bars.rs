//! The bars for each layer, below the brain.

use super::canvas::Surface;
use super::color::{place_color, NOT_RECORDED, RESTING};
use super::{BrainState, Place};

/// One bar per layer for the last step: experts already on the GPU, copied in, on the CPU.
pub(super) fn draw_layers(surface: &mut Surface, state: &BrainState) {
    let margin = surface.width as f32 * 0.04;
    let step = (surface.width as f32 - 2.0 * margin) / state.layers.len().max(1) as f32;
    let tallest = state.layers.iter().map(|layer| layer.total).max().unwrap_or(0).max(1);
    let room = (surface.height as f32 * 0.06).clamp(14.0, 40.0);
    let floor = surface.height as f32 - 3.0;
    for (index, layer) in state.layers.iter().enumerate() {
        let left = margin + step * index as f32;
        let right = left + (step * 0.68).max(1.0);
        let covered = state.covers(index);
        let base = if covered { RESTING } else { NOT_RECORDED };
        surface.fill(left, floor - 1.0, right, floor, base);
        let mut bottom = floor - 1.0;
        let on_gpu = layer.total - layer.copied - layer.cpu;
        for (count, place) in
            [(on_gpu, Place::Gpu), (layer.copied, Place::Copied), (layer.cpu, Place::Cpu)]
        {
            let height = room * f32::from(count) / f32::from(tallest);
            surface.fill(left, bottom - height, right, bottom, place_color(place).scale(0.8));
            bottom -= height;
        }
    }
}
