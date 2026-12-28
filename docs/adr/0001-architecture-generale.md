# ADR 0001 — Séparer le cœur, le rendu et l’intégration graphique

**Statut** Accepté le 2026-12-28 par le Product Owner.

## Contexte et problème

Mercatia doit afficher une même scène sur une carte 2D et un globe 3D.
Une application doit pouvoir utiliser les calculs sans fenêtre ou intégrer
le rendu sans adopter egui. Le scénario S5 vise un million de sommets à 60 images/s.

## Options examinées

- Intégrer le rendu au widget egui. L’hôte devrait adopter egui pour afficher une scène.
- Isoler le cœur et le rendu wgpu puis fournir un adaptateur egui facultatif.
- Ajouter dès maintenant une interface pour plusieurs moteurs de rendu.
  Aucun deuxième moteur n’est demandé.

## Décision et motifs

Retenir la deuxième option. Le cœur calcule et prépare les scènes sans GPU.
Le moteur wgpu dépend du cœur et gère les ressources graphiques. L’adaptateur egui
utilise leur API publique. L’application hôte conserve son modèle métier.
Une application peut ainsi intégrer le rendu directement ou employer le widget.

## Conséquences

- Vérifier la compilation du cœur sans wgpu ni egui, puis du rendu sans egui.
- Démontrer le rendu dans un exemple autonome et dans une intégration egui.
- Le plan technique justifiera le découpage physique en crates. Les trois
  responsabilités ne fixent pas le nombre de paquets.
- L’essai S5 doit encore mesurer les performances. L’architecture seule ne les garantit pas.

Référence interne aux [principes I et II](../../.specify/memory/constitution.md).
