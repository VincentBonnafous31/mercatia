# Mercatia

Mercatia is a Rust prototype for displaying an interactive 3D globe with local
imagery and terrain. A 2D map sharing the rendering engine is planned. The
project takes its name from cartographer Gerardus Mercator.

The geodesy, camera and scene preparation crate builds independently of the wgpu
renderer. The standalone example uses wgpu directly. The integrated example
uses the optional egui widget.

## Run the prototype

From the repository root, build the release examples and generate a local scene.

```text
cargo build --locked --release -p mercatia-demo -p mercatia-standalone
cargo run --locked --release -p mercatia-demo -- generate --seed 1 --output target/local-scene
cargo run --locked --release -p mercatia-standalone -- --data target/local-scene --cache target/local-cache
```

The scene generator and both examples work offline once the Rust dependencies
are available. Drag to rotate, use the scroll wheel to zoom, drag with the
secondary button to tilt, and press R to reset the view.

The integrated benchmark includes three reproducible workloads of one million
source vertices each. The presentation metrics require an independently
correlated display trace. See the [S5 validation instructions](specs/001-technical-feasibility/quickstart.md)
and [presentation evidence requirements](specs/001-technical-feasibility/results/presentation.md).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you,
as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
