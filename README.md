# Lglass

A from-scratch, physically based **liquid glass** toolkit in Rust — OpenGL / GLES / WebGL through
[miniquad](https://github.com/not-fl3/miniquad), so one codebase targets Windows, macOS, Linux, Android, iOS and the web.

Apple has not published how Liquid Glass is implemented, so this is a *re-creation*, built from the publicly
documented physics of other open recreations (SDF bezel + convex-squircle height profile + Snell's-law refraction +
rim specular) and tuned by eye against the real material: nearly clear body, the bezel pulling the surroundings
inward, a hairline directional rim light, light chromatic dispersion, a loupe-style magnifier for thumbs.

| module | what it is |
|---|---|
| `renderer` | multi-layer compositor: 3-level gaussian mip chain, SDF shapes (squircle, pill, **Bézier tube**), smooth-union merging, refraction, magnification, dispersion, rim/fresnel, shadow, grain, border |
| `spring` | Apple-style `response`/`damping` springs; `Interactive` = press-grow + hover + velocity "jelly" stretch + pointer glow |
| `material` | materials per design language: **Liquid Glass**, **Fluent** (acrylic), **GTK/libadwaita**, **Material 3**; `Platform::detect()` |
| `motion` | gyro/accelerometer gravity + shake/launch detection (desktop gets a virtual device) |
| `canvas` | batched SDF 2D + fontdue text, drawn into the same targets |
| `shaders` | GLSL ES 1.00 (runs on desktop GL, GLES2/3, WebGL1/2) |

```rust
r.begin_scene(ctx, bg);  r.backdrop(ctx, &wallpaper);  r.end_pass(ctx);
r.glass(ctx, &[Glass::new(Shape::pill(x, y, w, h), Material::liquid(true)).press(spring.x)], dpi);
r.overlay(ctx); /* text … */ r.end_pass(ctx);
r.glass(ctx, &layer2, dpi);      // glass over glass: refracts the layer below
r.present(ctx);
```

`cargo run --example demo` — interactive showcase (drag the lens). Headless capture:
`xvfb-run cargo run --example demo -- --shot out.png apple|fluent|gnome|m3`.

The game that uses it: <https://github.com/Ezmanw/LBoxes>.
