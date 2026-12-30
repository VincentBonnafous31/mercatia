# Contrôles de qualité S5

Branche `001-technical-feasibility`. Rust 1.99.1 et Cargo hors ligne.
Les cinq paquets héritent des règles du workspace, dont `unsafe_code = "deny"`.
Le test `architecture` vérifie les dépendances transitives et cet héritage.

| Contrôle | Windows | Ubuntu 26.04.1 sous WSL2 |
| --- | --- | --- |
| `cargo fmt --all -- --check` | Réussi | Réussi |
| `cargo clippy --workspace --all-targets --locked --offline -- -D warnings` | Réussi | Réussi |
| `cargo test --workspace --locked --offline` | Réussi | Réussi |
| `cargo check --locked --offline -p mercatia-core` | Réussi | Réussi |
| `cargo check --locked --offline -p mercatia-wgpu` | Réussi | Réussi |
| `cargo build --release --locked --offline -p mercatia-demo` | Réussi | Réussi |
| `python -B fixtures/s5/test_correlate_presentmon.py` | Réussi | Réussi |

Sous Windows, les quatre tests GPU de régression de la présentation intégrée
ont été relancés explicitement sur RTX 5060 Ti, Vulkan, NVIDIA 610.88.
Les captures de crête, de superposition, de précision et les trois vues
témoins conservent leurs résultats. Le test GPU des limites de ressources
et le nouveau test des transferts sur plusieurs trames passent.

Sous WSL2, les deux tests GPU de `mercatia-wgpu --test validation -- --ignored`
ont également réussi avec Mesa D3D12, le backend GL et le préchargement de
`libd3d12core.so`. Les avertissements d’accès à `/dev/dri` persistent.
Le Linux natif reste à vérifier.
