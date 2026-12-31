# Tâches — Deuxième essai de faisabilité du rendu

Plan validé. Voir la [spécification](spec.md), le [plan](plan.md) et le
[contrat des mesures](contracts/campaign.md).

## Phase 1 — Préparation

- [x] T001 Vérifier la branche et les recettes S5, puis figer les vues témoins, leur référence stabilisée et les contrôles d’occultation et de couverture dans `fixtures/s5/`.

## Phase 2 — Référence et mesures communes

- [x] T002 Tester puis ajouter le mode témoin explicite et sa provenance dans la CLI, le manifeste et le rapport de `examples/integrated/src/`, avec lecture des archives S5 sans mode. Valider l’identité du passage et empêcher tout repli silencieux vers S5.
- [x] T003 Mesurer la préparation, les travaux périmés et les transferts dans `crates/mercatia-core/src/`, `crates/mercatia-wgpu/src/` et `examples/integrated/src/measurement/`.
- [x] T004 Vérifier la corrélation à la première présentation et la prise en compte de l’incertitude par geste et par arrêt dans `examples/integrated/src/report.rs`. Conserver numéro, type, instant, identifiant exact et révision de l’interaction.
- [x] T005 Qualifier la présentation et rejouer le témoin S5 sous Windows. Conserver les preuves, la configuration, les empreintes des recettes et les limites dans `specs/002-rendering-performance/results/`.

## Phase 3 — US1, globe entier et retour au détail

Le parcours B doit vérifier la couverture, les 90 pointages, la
réactivité pendant les transitions et le détail à l’arrêt.

- [x] T006 [US1] Ajouter les tests géométriques de conservation du drapage, puis expérimenter le seuil d’erreur projetée, la réutilisation et l’interruption par unités bornées dans `crates/mercatia-core/src/`.
- [x] T007 [P] [US1] Tester puis implémenter les clés géographiques, les fragments WGS84 préparés, les marges, la révision locale et l’état vide validé dans `crates/mercatia-core/src/`. Couvrir les entités Secteur de rendu et Contenu dérivé du [modèle](data-model.md).
- [x] T008 [US1] Ajouter les tests GPU de composition, de raccord et d’occultation, puis rasteriser et composer les tuiles avec repli couvrant, limites et éviction dans `crates/mercatia-wgpu/src/`. Couvrir les entités Contenu dérivé et État de vue du [modèle](data-model.md).
- [x] T009 [US1] Implémenter le retour tuilé et la passe prioritaire hybride avec des contrôles de profondeur, de priorité et d’identité dans `crates/mercatia-wgpu/src/` et `examples/integrated/src/`.
- [x] T010 [US1] Relier les trois variantes au même parcours et activer les modes validés dans les exemples. Consigner la couverture par secteur et par mode, le retour effectivement soumis et le détail cible dans `examples/integrated/src/`.

## Phase 4 — US2, région dense et corridors

Les parcours A et C sont rejouables séparément et vérifient également la
modification d’une zone. A conserve les seuils de visibilité de S5.

- [x] T011 [US2] Tester puis appliquer l’invalidation après édition dans `crates/mercatia-core/src/` et `crates/mercatia-wgpu/src/`. Couvrir l’ancienne et la nouvelle emprise, l’identité et les révisions d’Objet source et Contenu dérivé du [modèle](data-model.md).
- [x] T012 [US2] Rejouer les tests de précision, de relief, de couches, de pôles et d’antiméridien par mode dans `crates/mercatia-core/tests/` et `examples/integrated/tests/`.
- [x] T013 [US2] Vérifier la modification témoin, sa présentation et la conservation des voisins dans les parcours A et C de `examples/integrated/src/`.

## Phase finale — Validation et décision

- [x] T014 Exécuter les campagnes complètes B, A et C sur Windows, produire les verdicts indépendants et comparer couverture, latence, mémoire et complexité dans `specs/002-rendering-performance/results/`.
- [x] T015 [P] Vérifier formatage, Clippy, tests, frontières de crates et rendu hors connexion Windows et Linux dans `specs/002-rendering-performance/results/`. Séparer WSL2 et Linux natif et suivre les lacunes existantes dans S5.
- [x] T016 Reproduire les commandes du guide, publier le bilan local et soumettre le choix technique au Product Owner. Rédiger l’ADR du choix durable validé dans `docs/adr/`.

## Dépendances et exécution

- T002 peut avancer pendant la fixation des témoins de T001. T005 dépend
  de T001 à T004 et de la disponibilité de l’instrument qualifié.
- T006 et T007 peuvent avancer indépendamment après la mesure commune, sur
  des fichiers distincts. T008 dépend de T007, puis T009 et T010 vérifient
  l’intégration. Les tests de scène US2 peuvent être préparés pendant
  l’invalidation T011.
- T014 dépend du témoin qualifié et de T010 à T013. T015 peut se dérouler
  en parallèle de T014 sur les ressources disponibles. T016 consolide les
  deux résultats.

## Couverture de la spécification

| Exigences | Tâches |
| --- | --- |
| FR-001, FR-003 | T001, T004, T006 à T010, T014 |
| FR-002 | T004, T009, T010, T012 à T014 |
| FR-004 | T007, T008, T011, T013, T014 |
| FR-005 | T001, T006, T008, T012, T015 |
| FR-006 | T001 à T005, T010, T014 à T016 |
| SC-001, SC-002 | T002 à T005, T009, T010, T014 |
| SC-003, SC-004 | T001, T004, T011 à T015 |
| SC-005 | T001 à T005, T010, T014 à T016 |

## État des validations

Le [bilan](results/summary.md) rassemble les contrôles du moteur, la
[qualification courte de PresentMon](results/windows/calibration) et les
36 passages de la campagne Windows de référence et le
[rejeu à 165 Hz](results/windows/refresh-165hz/README.md). Les contrôles
Windows et WSL2 sont consignés avec leurs limites. La validation sur
Linux natif reste suivie par [T019 et T038 de S5](../001-technical-feasibility/tasks.md).
Le Product Owner a validé
les textures comme voie principale et le maintien de l’hybride.
[ADR 0003](../../docs/adr/0003-rendu-geographique.md).
