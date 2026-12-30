# ADR 0002 — Réalisation de S5

Date : 2026-12-28. Statut : accepté par validation du plan technique.

## Contexte et problème

Le globe doit conserver une précision décimétrique, fonctionner hors connexion
et partager son rendu entre une fenêtre autonome et une intégration egui.
Les mesures doivent prouver les présentations effectives.

## Options examinées

Coordonnées globales f32 ou f64 ; rendu direct dans la passe hôte ou texture
intermédiaire ; format de tuiles existant ou jeu synthétique local versionné.
Les sources et limites de ces options figurent dans research.md de S5.

## Décision

Calculs WGS84/ECEF f64, positions GPU locales f32 et soustraction de caméra
en f64. Trois bibliothèques dirigées core → wgpu → egui et deux exécutables.
Rendu vers texture couleur avec profondeur propre, device et queue de l’hôte.
Sources locales immuables, manifeste versionné 1, PNG et grilles f32 LE avec
lacunes NaN explicites, distinctes du cache purgeable.
Tests indépendants, puis trace système de présentation corrélée aux événements.

## Motifs et conséquences

Ces choix préservent les frontières et rendent les erreurs quantifiables.
La texture intermédiaire, le drapage et les origines locales doivent être mesurés.
Le format S5 ne revendique aucune compatibilité XYZ et ne fixe pas les futurs
formats d’import. Une trace absente ou non corrélée interdit un verdict positif.
Linux natif reste distinct de WSL. Aucun moteur de propagation orbitale ajouté.
