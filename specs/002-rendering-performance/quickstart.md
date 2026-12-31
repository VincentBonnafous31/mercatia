# Guide de validation

La préparation suivante réutilise les commandes présentes dans S5.

## Préparer le contrôle

Depuis la racine, suivre la [préparation S5](../001-technical-feasibility/quickstart.md)
pour charger les dépendances, générer les données locales et contrôler le
GPU. Réutiliser les recettes A, B et C à graine 1. Comparer les empreintes
et figer les vues témoins ainsi que leurs états de détail.

```text
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test -p mercatia-core --test architecture --locked
cargo check -p mercatia-core
cargo check -p mercatia-wgpu
cargo build --release --workspace
```

Rejouer les [tests US2](../001-technical-feasibility/results/us2.md) avec
chaque mode. Vérifier aussi un secteur parent visible pendant l’attente
d’un enfant, un enfant vide, une édition traversant une limite de tuile
et une préparation obsolète. Faire un essai du rendu hors connexion dans
les deux présentations sous Windows et Linux et documenter les preuves
manquantes en référence à T019 et T038.

## Qualifier la présentation et mesurer

Vérifier sur la machine Windows la taille physique, la fréquence active
et le GPU, puis exécuter le [parcours court de qualification](../001-technical-feasibility/results/presentation.md)
avec un collecteur ciblé sur Mercatia. Confirmer l’absence de pertes et
la corrélation des images avant de lancer les parcours complets.

Exécuter en version optimisée les commandes suivantes pour la campagne
géométrique du [contrat](contracts/campaign.md).
Utiliser ensuite `s5`, `textures` et `hybrid` avec leurs répertoires
respectifs. Préparer un état de cache équivalent pour chaque campagne.

```text
cargo run --release -p mercatia-demo -- run --data ./local-s5 --cache ./local-cache --output ./target/002-geometry --render-mode geometry
cargo run --release -p mercatia-demo -- report --input ./target/002-geometry
```

Corréler les captures à chacun des neuf passages mesurés avant de
produire le rapport définitif. Vérifier trois répétitions valides par
profil, sans compter l’échauffement. Conserver journaux, manifestes,
preuves de représentation, rapport mémoire et incidents. Une campagne
distincte peut mesurer l’effet d’un écran configuré au-dessus de 60 Hz.

## Comparaison automatisée sous Windows

Créer un dossier de résultats vide. La commande enchaîne les modes S5,
géométrique, textures et hybride sur un seul bureau. Elle ouvre une
demande d’élévation pour le collecteur ciblé sur Mercatia et garde les
journaux et le rapport de chaque mode. `-QualifyFirst` vérifie d’abord
la corrélation des images effectivement affichées sur un passage court.
La campagne démarre si cette vérification réussit. Le protocole complet
demande environ une heure, selon les temps de chargement.

```powershell
New-Item -ItemType Directory -Path target/002-comparison
powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File fixtures/s5/compare-rendering.ps1 -Directory target/002-comparison -Data local-s5 -Executable target/release/mercatia-demo.exe -Python $python -PresentMon target/s5-tools/PresentMon-2.6.1-x64.exe -QualifyFirst
& $python fixtures/s5/compare_rendering_results.py target/002-comparison
```

`-ApplicationOnly` lance les mêmes parcours sans collecteur. Le rapport
laisse alors les cadences et délais présentés sans mesure. Pour les
captures hors chronométrage, `snapshot --render-mode textures --scenario B
--at-ms 29250` choisit une pose des recettes S5. L’option `--reference`
lit le fichier `replay.json` des scènes analytiques de précision et de
crête. Les vues et gestes à contrôler figurent dans
[les repères fixés avant la campagne](../../fixtures/s5/rendering-witnesses.md).
