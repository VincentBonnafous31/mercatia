# Revue de la spécification — Faisabilité du globe interactif (S5)

**Objet** Vérifier que le besoin peut être arbitré avant la planification.

**Date** 2026-12-28 · **Document** [Spécification 001](../spec.md)

Les coches portent sur la qualité de la rédaction. La validation du Product Owner
et les résultats du prototype seront consignés séparément.

## Qualité du contenu

- [x] CHK001 Aucun choix de langage, bibliothèque ou algorithme imposé.
- [x] CHK002 La décision attendue et les usages de l’analyste sont explicites.
- [x] CHK003 Les scénarios décrivent des actions et des résultats observables.
- [x] CHK004 Scénarios, exigences, critères et hypothèses sont renseignés.

## Complétude des exigences

- [x] CHK005 Aucune question bloquante laissée sans hypothèse.
- [x] CHK006 Les huit exigences sont vérifiables sur des jeux identifiés par usage.
- [x] CHK007 Les critères SC-001 à SC-007 ont des conditions de réussite observables.
- [x] CHK008 Les critères restent indépendants des choix d’implémentation.
- [x] CHK009 Chaque parcours comporte des scénarios d’acceptation.
- [x] CHK010 Les cas limites couvrent cache, occultation, frontières, pôles et antiméridien.
- [x] CHK011 Les limites du prototype et les exclusions sont explicites.
- [x] CHK012 Les données, le poste de référence et le protocole proposé sont identifiés.

## Préparation de la suite

- [x] CHK013 Chaque exigence FR figure dans la table des critères de réussite.
- [x] CHK014 US1, US2 et US3 couvrent les parcours principaux avec des tests indépendants.
- [x] CHK015 Le protocole permet de distinguer succès, échec mesuré et résultat incomplet.
- [x] CHK016 Les décisions techniques restent à instruire dans le plan après validation.

## Notes de revue

- US3 et FR-007 à FR-008 distinguent le cas mondial B, la concentration régionale A
  et les corridors C. Le minimum de 80 % des objets de chaque catégorie dans le
  champ s’applique uniquement à A.
- SC-005 à SC-007 exigent trois passages par scénario et des résultats distincts.
  Vérifier la priorité métier de B sans masquer les limites observées sur A et C.
- SC-004 porte sur des repères synthétiques. Il ne valide pas l’exactitude
  absolue d’une image satellite.
- Spécification validée par le Product Owner le 2026-12-28. Le plan technique
  est également validé. Les tâches sont rédigées et la revue de cohérence a été effectuée.
