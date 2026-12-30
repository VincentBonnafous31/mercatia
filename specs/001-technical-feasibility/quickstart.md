# Validation de S5

Les exemples Mercatia génèrent les données locales et affichent les scènes de
contrôle. La commande `run` lance les parcours US3 dans la présentation intégrée.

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
cargo run --release -p mercatia-demo -- generate-profile --scenario B --seed 1 --output ./target/profile-B.json
```

Répéter `generate-profile` pour A et C avec des noms de fichiers distincts.
Chaque fichier fixe la recette de la scène, le parcours et les pointages attendus.

Exécuter hors connexion les contrôles de US1 et US2. Observer la navigation,
l’occultation, le trou du polygone et les repères à l’antiméridien. Contrôler les
tentatives réseau avec l’instrument du système. Tester cache vide et cache alimenté,
puis purge avec comparaison du manifeste des sources et de leurs empreintes.

## Mesurer

La commande sans option `--scenario` exécute B, A et C dans cet ordre. Chaque
profil comporte un échauffement numéroté 0, puis trois passages mesurés. Utiliser
un répertoire de résultats vide et réserver une surface visible d’au moins
1 920 × 1 080 pixels physiques. L’option `--scenario B` exécute B seul.

```text
cargo run --release -p mercatia-demo -- run --data ./local-s5 --cache ./local-cache --output ./target/s5-campaign
cargo run --release -p mercatia-demo -- report --input ./target/s5-campaign
```

Chaque passage remet la scène à son état initial et consigne les soumissions,
les identifiants de pointage et les relevés mémoire dans un journal JSONL. La
règle des 80 % s’applique à A. Le rapport sépare les soumissions applicatives
et les images effectivement présentées. La procédure de qualification et les
limites constatées figurent dans [le bilan de présentation](results/presentation.md).

Pour l’exécution entièrement hors ligne des outils de compilation, ajouter
--offline et --locked après préchargement. Conserver le manifeste du poste et
les fichiers Cargo.lock utilisés. Terminer par la rétrospective de la fonctionnalité.

## Contrôle architectural disponible

cargo test -p mercatia-core --test architecture --locked --offline vérifie les dépendances transitives et les lints hérités des cinq paquets. Précharger auparavant avec cargo fetch --locked.
