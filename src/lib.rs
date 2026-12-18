//! # Lglass
//! A from-scratch, physically based **liquid glass** toolkit:
//!
//! * [`GlassRenderer`] – multi-layer compositor: separable-gaussian mip chain, SDF shapes
//!   (squircles, pills, Bézier tubes) with smooth-union merging, Snell's-law refraction through a
//!   convex-squircle bezel, magnification, chromatic dispersion, rim specular, fresnel, grain.
//! * [`spring`] – Apple-style `response/damping` springs and the [`spring::Interactive`] jelly model.
//! * [`material`] – materials per platform design language (Liquid Glass, Fluent, Adwaita, Material 3).
//! * [`motion`] – gyro/accelerometer gravity + shake/launch detection (with desktop fallback).
//! * [`canvas`] – batched 2D shapes + text drawn into the same targets.
#![allow(clippy::too_many_arguments)]

pub mod material;
pub mod motion;
pub mod spring;

#[cfg(feature = "gpu")]
pub mod canvas;
#[cfg(feature = "gpu")]
pub mod renderer;
#[cfg(feature = "gpu")]
pub mod shaders;
#[cfg(feature = "gpu")]
pub use miniquad;

pub use material::{Glass, Material, Platform, Shape};
#[cfg(feature = "gpu")]
pub use renderer::{BackdropParams, GlassRenderer};

/// Save top-down RGBA8 pixels as PNG (native only).
#[cfg(not(target_arch = "wasm32"))]
pub fn save_png(path: &str, w: u32, h: u32, rgba: &[u8]) -> std::io::Result<()> {
    let f = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut enc = png::Encoder::new(f, w, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut wr = enc.write_header().map_err(std::io::Error::other)?;
    wr.write_image_data(rgba).map_err(std::io::Error::other)
}
