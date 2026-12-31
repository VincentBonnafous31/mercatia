# ADR 0003 — Rendu des objets géographiques sur le globe

**Date** 2026-12-31 · **Statut** Accepté par le Product Owner

## Contexte et problème

Mercatia doit préserver l’identité et la précision des objets en maintenant la cadence et la réactivité d’un globe chargé. Les essais Windows ont comparé quatre modes avec 55 000 objets et un million de sommets sources à 1 920 × 1 080. Cet ADR complète la [décision S5](0002-s5-design.md).

## Options examinées

- Géométrie S5 avec simplification pendant le mouvement.
- Géométrie optimisée avec seuil d’erreur projetée et préparation interruptible.
- Textures géographiques par secteur, drapées sur le terrain avec repli vers une tuile parente.
- Rendu hybride avec les mêmes textures de fond et une passe géométrique bornée pour les objets interactifs.

## Décision

Les textures géographiques constituent la voie principale pour les objets surfaciques. Le mode hybride reste implémenté et sélectionnable. Il partage la préparation et le cache des textures et conserve sa passe géométrique prioritaire pour les interactions. La géométrie source WGS84 en double précision reste la référence commune du pointage et de la sélection côté CPU. Les modes géométriques restent disponibles pour le rejeu des comparaisons.

## Motifs et conséquences

À 165 Hz, les textures atteignent 162,5 à 163,0 images/s affichées et rétablissent le détail en 15 à 18 ms sur le parcours mondial B. L’hybride atteint 163,3 à 164,3 images/s et retrouve le détail en 20 à 24 ms. Les deux modes satisfont les seuils de cadence et de réactivité sur A, B et C. Les allocations GPU suivies sur B culminent à 213 Mo pour les deux modes, contre 51 Mo en géométrie optimisée. Le moteur doit donc maintenir ses limites de cache et conserver le repli de couverture pendant la préparation.

Le choix s’appuie sur la précision mesurée dans les scènes témoins et sur la réactivité des passages Windows. Le rejeu à 165 Hz contient des écarts de pointage sur C avec les quatre modes. La validation sur Linux natif demeure ouverte. [Bilan Windows à 165 Hz](../../specs/002-rendering-performance/results/windows/refresh-165hz/README.md) · [Contrôles de qualité](../../specs/002-rendering-performance/results/quality.md).
