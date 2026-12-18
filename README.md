# Lglass

A from-scratch, physically based **liquid glass** toolkit in Rust. It renders through [miniquad](https://github.com/not-fl3/miniquad)
(OpenGL, GLES and WebGL), so one codebase targets Windows, macOS, Linux, Android, iOS and the web.

![Liquid Glass material over busy content](docs/demo_apple.png)

Apple has not published how Liquid Glass is implemented, so this is a **re-creation**, not a copy. It follows the
publicly documented physics of other open recreations ([kube.io's write-up](https://kube.io/blog/liquid-glass-css-svg/),
[`@ybouane/liquidglass`](https://github.com/ybouane/liquidglass) and others) and was tuned by eye against Apple's published imagery:

* an SDF **bezel** with a *convex-squircle* height profile (`y = (1 - (1 - x)^4)^(1/4)`): flat in the middle, a near-vertical wall at the rim;
* **Snell's law** at the top face, with the ray travelling through (surface height + glass thickness) to the backdrop, so content bends *inward* at the edge;
* a quiet **rim light** that follows `|n·L|` against a fixed light angle (about -60°), with the highlight picking up the backdrop colour;
* light blur, saturation lift, optional dispersion and a loupe-style `magnify` for thumbs and lenses.

## What is in the box

| module | what it is |
|---|---|
| `renderer` | multi-layer compositor: 3-level gaussian mip chain, SDF shapes (squircle, pill, **Bézier tube**), smooth-union merging, refraction, magnification, dispersion, rim light, shadow, grain, border, opacity |
| `spring` | Apple-style `response`/`damping` springs, `SpringRect`, and `Interactive` (press-grow, hover, velocity "jelly" stretch, pointer glow) |
| `material` | materials per design language: **Liquid Glass**, **Fluent** (acrylic), **GTK/libadwaita**, **Material 3**, plus `Platform::detect()` / `from_user_agent()` |
| `motion` | gyro / accelerometer gravity and shake detection, with a virtual device for desktops |
| `canvas` | batched SDF 2D drawing and anti-aliased text drawn into the same targets |
| `shaders` | GLSL ES 1.00, so it runs on desktop GL, GLES2/3 and WebGL1/2 |

The four materials (Liquid Glass, Fluent acrylic, GTK flat, Material 3 tonal) over the same content:

| Liquid Glass | Fluent |
|---|---|
| ![](docs/demo_apple.png) | ![](docs/demo_fluent.png) |
| **GTK / libadwaita** | **Material 3** |
| ![](docs/demo_gnome.png) | ![](docs/demo_m3.png) |

## Using it

```rust
let mut r = GlassRenderer::new(ctx);
r.resize(ctx, w, h);

r.begin_scene(ctx, [0.0; 3]);                       // draw the content glass should bend…
r.end_pass(ctx);

let pill = Glass::new(Shape::pill(x, y, 220.0, 60.0), Material::liquid(true)).press(spring.x);
r.glass(ctx, &[pill], dpi);                          // blur + blit + glass

r.overlay(ctx);                                      // text / icons on top of that layer
r.end_pass(ctx);
r.glass(ctx, &[more_glass], dpi);                    // glass over glass: refracts the layer below
r.present(ctx);
```

`cargo run --example demo` is an interactive showcase (drag the lens). Headless capture works anywhere with software GL:

```
xvfb-run cargo run --release --example demo -- --shot out.png apple   # apple | fluent | gnome | m3
```

`examples/compare.rs` renders smoky widgets over a dark striped wall, the setup used to check the material against Apple's published
Liquid Glass imagery.

## Tests and CI

`cargo test` covers the springs (critical damping never overshoots, bouncy springs settle, huge time steps stay stable), the jelly model,
the motion fusion (gravity direction, shake detection and cool-down), shape bounds and material sanity. GitHub Actions builds
everything, runs clippy with warnings denied, compiles the library and examples for `wasm32`, and renders the demo headlessly on
software GL, keeping the screenshots as an artifact.

## Honest limits

* It is an approximation of Apple's material, not a pixel match: the specular model is a simple rim light and there is no second refracting surface.
* The glass samples a snapshot of the layer beneath it, so overlapping glass in the *same* layer does not refract itself (use layers).
* Tested on Linux (software GL), headless Chromium (WebGL1) and an Android emulator; macOS, Windows and iOS compile in CI but have not been run on hardware.

The game built on it: <https://github.com/Ezmanw/LBoxes>. Licensed MIT or Apache-2.0.
