use mercatia_core::tiles::{Kind, LocalSource};
use std::{collections::HashSet, path::PathBuf};
struct Fixture(PathBuf);
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
#[test]
fn regional_tiles_are_generated_in_complete_sibling_groups() {
    let path = std::env::temp_dir().join(format!(
        "mercatia-generator-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let fixture = Fixture(path);
    mercatia_demo::generate::generate(&fixture.0, 1).unwrap();
    let source = LocalSource::open(&fixture.0).unwrap();
    let keys: HashSet<_> = source
        .manifest()
        .tiles
        .iter()
        .filter(|t| t.kind == Kind::Height)
        .map(|t| (t.level, t.x, t.y))
        .collect();
    for &(level, x, y) in &keys {
        if level <= 3 {
            continue;
        }
        for dy in 0..2 {
            for dx in 0..2 {
                assert!(
                    keys.contains(&(level, x / 2 * 2 + dx, y / 2 * 2 + dy)),
                    "incomplete siblings for {level}/{x}/{y}"
                );
            }
        }
    }
}
