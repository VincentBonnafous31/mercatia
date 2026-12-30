# Mercatia — consignes de travail

Lire la [constitution](.specify/memory/constitution.md) avant de travailler sur une
fonctionnalité. Échanger en français, écrire le code, la rustdoc et les commits en anglais.

## Spec Kit

- Utiliser les compétences de `.agents/skills/` et le [parcours de validation](docs/bilan-outillage.md).
  Vérifier la branche courante avant toute modification. À la création de la spécification,
  créer avec Git la branche dédiée portant le même identifiant que le dossier dans
  `specs/` si elle n’existe pas. Le script Spec Kit seul ne change pas de branche.
- Faire valider la spécification avant le plan, puis le plan avant les tâches et le code.
  Rendre les tests requis explicites dans la spécification. Après validation du plan,
  les commits locaux sont autorisés sur la branche dédiée. Toute publication sur GitHub
  exige l’accord du Product Owner, qui conserve la décision de fusion dans `main`.
- Sous Windows, exécuter les scripts PowerShell du dépôt depuis sa racine avec
  `powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File` suivi du chemin et des
  paramètres du script. Le bilan décrit la sélection de Python et le test du résolveur.
- Avant intégration de changements Rust, lancer `cargo fmt --all -- --check`,
  `cargo clippy --workspace --all-targets -- -D warnings` et `cargo test --workspace`.
  Consigner les résultats et les limites de validation des deux plateformes.

## Choix du modèle dans Codex

Avant de commencer chaque nouvelle tâche, annoncer au Product Owner le modèle et
le niveau de raisonnement conseillés, avec une justification brève. Le faire aussi
lorsque le réglage recommandé reste le même. Une annonce suffit pour les étapes
internes de la même tâche. Par défaut, recommander GPT-6.2 Sol avec un effort Medium.
Poursuivre avec le modèle actif sans attendre de confirmation, sauf demande contraire.
Ne jamais annoncer un changement de modèle sans pouvoir le vérifier.

### Repères pour Spec Kit

| Activité | Modèle | Effort |
| --- | --- | --- |
| Échanges produit, specify, checklist, tasks, implement courant | GPT-6.2 Sol | Medium |
| Clarify avec ambiguïtés structurantes | GPT-6.3 Astra | Medium |
| Constitution, plan, analyze et revue approfondie | GPT-6.3 Astra | High |

### Adaptation au travail technique

La difficulté réelle prime sur la commande Spec Kit.

| Activité | Modèle | Effort |
| --- | --- | --- |
| Messages de commit et opérations répétitives simples | GPT-6 Luna | Low |
| Documentation courante, correction locale évidente | GPT-6.2 Sol | Low |
| Tests unitaires, intégration egui, développement courant | GPT-6.2 Sol | Medium |
| Architecture Rust, API publique, géodésie, wgpu, WGSL complexe et niveaux de détail | GPT-6.3 Astra | High |
| Précision à l’échelle terrestre, optimisation complexe du scénario S5 | GPT-6.3 Astra | XHigh |

Réserver Max aux difficultés exceptionnelles qui persistent après analyse.
Adapter ces repères aux modèles et niveaux disponibles. Ils ne configurent pas
le sélecteur de Codex et ne valent pas autorisation de déléguer des tâches.
