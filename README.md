# Mercatia

Mercatia is a Rust library in early design for displaying a 3D globe and a 2D
map with a shared rendering engine. The project takes its name from cartographer
Gerardus Mercator.

The planned architecture separates geodesy, camera controls and scene preparation
from the wgpu renderer and the egui widget. Applications such as
[Ortelia](https://github.com/VincentBonnafous31/ortelia) will be able to use
Mercatia as a standalone dependency.

The first prototype will measure frame rate and memory use while rendering
and selecting polygons draped over terrain. No Rust crate is available yet.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you,
as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
