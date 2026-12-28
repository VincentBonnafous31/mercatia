# Outillage Mercatia — bilan du 28 décembre 2026

**Décision recommandée pour S5** — conserver les neuf compétences Spec Kit et les
outils locaux. Utiliser rust-analyzer dans VS Code. Réévaluer les intégrations
externes après la première rétrospective.

## Inventaire et choix

| Moyen | Constat et recommandation |
| --- | --- |
| Serveurs MCP | La commande `codex mcp list --json` n’a recensé aucun serveur configuré dans le profil examiné. Cela ne recense pas tous les outils intégrés de la session. Aucun serveur supplémentaire requis pour S5. |
| Git et GitHub | Git, GitHub CLI et l’extension VS Code GitHub Actions sont présents. Garder ces outils. Réexaminer le plugin GitHub si les revues de PR ou le diagnostic de CI deviennent récurrents. Toute publication exige l’accord du Product Owner. |
| Documentation Rust | Consulter les sources des dépendances résolues et la documentation locale. Une fois le workspace créé et les dépendances disponibles, générer la documentation avec `cargo doc --workspace --offline`. Évaluer Context7 seulement si des recherches répétitives sur les API publiques le justifient. Vérifier les exemples contre la version du projet. |
| Rust | Cargo, rustfmt, Clippy, rust-src et rust-docs sont présents sur le poste Windows. Rust 1.99.1, rustfmt et Clippy ont aussi été vérifiés sous Ubuntu WSL2. |
| Compétences | Les neuf dossiers Spec Kit sont présents sous `.agents/skills/`. Si elles ne sont pas proposées dans une session, vérifier que le dossier Mercatia est ouvert et que le fichier SKILL.md correspondant est accessible. |
| Données | Utiliser pour les démonstrations un jeu synthétique ou redistribuable. Ne pas joindre les tuiles métier, les traces réelles ou les fichiers locaux à un service distant. |

Le mode hors connexion concerne Mercatia à l’exécution. Le scénario hors connexion
doit pouvoir être testé sans connecteur, service distant ni assistant IA.
Une compétence décrit un travail répétable. Un serveur MCP donne accès à des outils
ou à des données. Un plugin peut regrouper des compétences et des connecteurs.

## Extensions VS Code par ordre d’utilité

Installées et vérifiées dans le profil Windows avec `code --list-extensions --show-versions`. Le dépôt les recommande dans [extensions.json](../.vscode/extensions.json).

1. [rust-analyzer](https://marketplace.visualstudio.com/items?itemName=rust-lang.rust-analyzer)
   dès le premier manifeste Cargo pour les diagnostics, la navigation et les types.
2. [wgsl-analyzer](https://marketplace.visualstudio.com/items?itemName=wgsl-analyzer.wgsl-analyzer)
   à l’arrivée des premiers shaders. Confirmer les diagnostics avec le moteur wgpu.
3. [CodeLLDB](https://marketplace.visualstudio.com/items?itemName=vadimcn.vscode-lldb)
   si le débogage pas à pas du code Rust devient nécessaire. Pour les performances
   GPU, préférer des mesures effectuées sur le matériel cible.

## Parcours Spec Kit pour S5

- `$speckit-constitution` pour les amendements approuvés.
- `$speckit-specify`, puis `$speckit-clarify` si nécessaire. Définir les tests
  attendus dans la spécification et faire valider les usages par le Product Owner.
- `$speckit-checklist` pour repérer les exigences manquantes, notamment le matériel
  de référence, la couverture hors connexion et les cas à l’antiméridien.
- `$speckit-plan`, validation du plan puis `$speckit-tasks` et `$speckit-analyze`.
- `$speckit-implement` pour réaliser les tâches. Utiliser `$speckit-converge` si
  nécessaire pour repérer les travaux manquants et compléter la liste des tâches.
- Revue finale et [rétrospective](retrospectives-sdd.md).

## Validation de l’environnement du 28 décembre 2026

Une bibliothèque Cargo temporaire et une sonde wgpu ont permis de vérifier la
chaîne sans ajouter de prototype au dépôt. Rust 1.99.1, egui et eframe 0.37.0,
wgpu 30.0.2. Avec ces versions, eframe et le code de test utilisent la même
instance de dépendance wgpu. Après téléchargement, réutiliser le fichier Cargo.lock
pour reproduire une résolution hors ligne. Celui de la sonde reste temporaire.

| Contrôle | Windows x64 | Ubuntu sous WSL2 |
| --- | --- | --- |
| Formatage, Clippy strict et test unitaire | Réussis | Réussis |
| Création du périphérique et soumission d’une commande wgpu | NVIDIA RTX 5060 Ti et AMD, Vulkan et DirectX 12 | NVIDIA RTX 5060 Ti, OpenGL via Mesa D3D12 avec le réglage ci-dessous |

La sonde ne valide ni une fenêtre egui, ni le débit de rendu, ni un poste Linux natif.
Sur ce poste, WSL propose par défaut llvmpipe (CPU) et signale un accès restreint
aux périphériques DRM. Pour reproduire la détection NVIDIA dans un terminal
Ubuntu WSL, appliquer les variables uniquement à la commande graphique.
Remplacer le chemin indiqué par celui de l’exécutable à tester.

```bash
GALLIUM_DRIVER=d3d12 MESA_D3D12_DEFAULT_ADAPTER_NAME=NVIDIA \
  LD_LIBRARY_PATH="/usr/lib/wsl/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}" ./chemin/vers/executable
```

Vérifier le nom de l’adaptateur réellement retenu avant chaque benchmark. La présence
d’un GPU dans la liste ne garantit pas sa sélection automatique par l’application.
Pour les mesures S5, identifier séparément Windows, WSL et Linux natif.

## Deux contrôles avant la première fonctionnalité

**Branche Git.** Dans l’installation Spec Kit 1.5.1 examinée, la création de branche
par `before_specify` est facultative et aucun hook correspondant n’est configuré.
Vérifier avec `git branch --show-current` que la branche dédiée et le dossier
`specs/` de la fonctionnalité portent le même identifiant. Créer la branche
avec Git si nécessaire. Ne pas commencer l’implémentation sur `main`.

**PowerShell.** Le poste examiné applique la politique Restricted. Le contrôle
suivant, déjà exécuté avec succès depuis la racine du dépôt, résout le modèle
de constitution. RemoteSigned ne s’applique qu’au processus lancé.

```powershell
# Si uv a installé Spec Kit dans son répertoire Windows standard avec PyYAML
$python = Join-Path $env:APPDATA 'uv\tools\specify-cli\Scripts\python.exe'
if (Test-Path -LiteralPath $python) { $env:SPECKIT_PYTHON_EXECUTABLE = $python }
powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File .specify/scripts/powershell/resolve-template.ps1 constitution-template -Json
```

## Quand ajouter un outil

Pour la première rétrospective, relever les tâches répétées et leur coût.
Si le protocole S5 est stable, envisager une compétence locale de collecte des
temps de trame, des latences et de la mémoire, avec comparaison à charge égale.
Conserver les calculs dans des tests ou scripts exécutables indépendamment de Codex.
Une intégration en lecture seule aux catalogues de tuiles ne serait utile que si
une API locale stable existe et que les outils du projet ne suffisent plus.

## Références

- [Compétences et plugins Codex](https://learn.chatgpt.com/docs/build-skills)
- [Serveurs MCP dans Codex](https://learn.chatgpt.com/docs/extend/mcp)
- [GitHub Spec Kit](https://github.com/github/spec-kit)
