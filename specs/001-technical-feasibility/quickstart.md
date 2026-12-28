# Validation prévue de S5

Ces commandes décrivent l’interface à implémenter après validation du plan.
Le dépôt ne contient pas encore d’exécutable Mercatia.

## Préparer le poste

Rust 1.99.1, dépendances de fenêtre et pilote graphique compatibles. Préparer les
dépendances pendant la compilation initiale, puis vérifier que l’exécutable peut
démarrer sur un poste déconnecté. Ne pas confondre compilation hors ligne et
fonctionnement hors connexion.

Contrôler le GPU réellement utilisé sous Windows et Linux. Les réglages WSL sont
dans le [bilan d’outillage](../../docs/bilan-outillage.md).
Installer ou sélectionner l’instrument de présentation système pour le poste et
vérifier la corrélation avant de commencer les neuf passages.

## Compiler et contrôler

```text
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo check -p mercatia-core
cargo check -p mercatia-wgpu
cargo build --release --workspace
```

Vérifier dans l’arbre de dépendances que les deux dernières crates ne tirent pas
egui et que le cœur ne tire pas wgpu. Une seule version partagée de wgpu est attendue.

## Préparer les données et les démonstrations

```text
cargo run --release -p mercatia-demo -- generate --output ./local-s5 --seed 1
cargo run --release -p mercatia-standalone -- --data ./local-s5 --cache ./local-cache
cargo run --release -p mercatia-demo -- run --data ./local-s5 --cache ./local-cache --scenario B --output ./results/B
```

Exécuter hors connexion les contrôles de US1 et US2. Observer la navigation,
l’occultation, le trou du polygone et les repères à l’antiméridien. Contrôler les
tentatives réseau avec l’instrument du système. Tester cache vide et cache alimenté,
puis purge avec comparaison du manifeste des sources et de leurs empreintes.

## Mesurer

Répéter la commande run avec A puis C et des sorties distinctes. Le profil de
référence utilise 1 920 × 1 080 pixels physiques pour le globe. Associer aux
résultats la trace système des présentations et les relevés mémoire.

```text
cargo run --release -p mercatia-demo -- report --input ./results/B
```

Attendre les neuf passages par configuration avec contrôles des effectifs source.
La règle des 80 % ne s’applique qu’à A. Comparer les tableaux SC-001 à SC-007
avec la spécification. Une trace manquante reste non concluante.

Pour l’exécution entièrement hors ligne des outils de compilation, ajouter
--offline et --locked après préchargement. Conserver le manifeste du poste et
les fichiers Cargo.lock utilisés. Terminer par la rétrospective de la fonctionnalité.
