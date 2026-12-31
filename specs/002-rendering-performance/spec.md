# Spécification — Deuxième essai de faisabilité du rendu

**Branche** `002-rendering-performance`  
**Date** 2026-12-30  
**Statut** Validée par le Product Owner

Le promeneur qui passe du globe entier à une région doit garder ses repères,
voir le résultat de ses gestes et retrouver rapidement une vue détaillée
lorsqu'il s'arrête. Le [premier essai S5](../001-technical-feasibility/results/summary.md)
a confirmé l'identité des objets pointés sur Windows. Le parcours mondial
n'a atteint ni le seuil de retour visible ni celui de restauration du détail.

## Scénarios utilisateurs et tests

### US1 — Naviguer du globe entier à une région (P1)

L'utilisateur explore le globe, survole une zone, sélectionne une maille
et retrouve sa sélection en changeant d'échelle.

**Test indépendant.** Rejouer B avec les 60 survols et 30 clics prescrits.
Comparer chaque identifiant au résultat attendu, chronométrer le premier
retour effectivement présenté et contrôler la représentation des objets
aux étapes de rotation et de zoom.

1. Une fois sur le globe entier, un survol ou un clic donne un retour
   visible qui identifie l'objet attendu.
2. Pendant le zoom ou la rotation, les secteurs déjà disponibles restent
   représentés lorsque leur détail plus fin est en préparation.
3. Après l'arrêt, le meilleur détail de la vue stabilisée est présenté dans
   le délai prévu et la sélection conserve son identité.

### US2 — Explorer une région dense et suivre un corridor (P2)

L'utilisateur inspecte un ensemble dense ou suit un corridor de part et
d'autre de l'antiméridien. Il déplace ensuite une zone et retrouve la
sélection à son nouvel emplacement.

**Test indépendant.** Rejouer séparément A et C avec les mêmes gestes,
positions, conditions de visibilité et modifications témoins que dans S5.
Vérifier aussi les scènes témoins de drapage et de précision.

1. Dans la région dense, le retour visuel et le retour au détail respectent
   les mêmes seuils que pour le globe entier.
2. Au franchissement de l'antiméridien, le corridor reste continu et chaque
   fragment désigne le même objet.
3. Après le déplacement d'une zone, le nouveau tracé apparaît, l'ancien
   disparaît et la sélection et les zones voisines sont préservées.

### Cas limites

- À la limite d'un secteur, à l'antiméridien et au voisinage d'un pôle,
  vérifier les raccords, les trous et la continuité de la sélection.
- En vue oblique, le relief masque les objets situés derrière lui.
- Lors d'une succession de zooms puis d'un arrêt, une représentation
  devenue obsolète ne remplace jamais la vue détaillée courante.

## Exigences

### Exigences fonctionnelles

- **FR-001** — Conserver un affichage des zones et mailles au sol pendant
  les transitions de niveau de détail, dans les secteurs déjà disponibles.
- **FR-002** — Donner un retour visible associé à l'objet survolé ou
  sélectionné et conserver son identité indépendamment du détail affiché.
- **FR-003** — Rétablir après chaque arrêt le détail de référence défini
  pour cette vue stabilisée. Fixer cette référence avant les mesures.
- **FR-004** — Répercuter la modification témoin sur le tracé affiché et
  le pointage, en préservant l'identité, la sélection et les voisines.
- **FR-005** — Conserver les contrôles de drapage, d'occultation et de
  précision de S5.
- **FR-006** — Comparer les approches sous la même charge et le même
  protocole. Rapporter cadence présentée, latence, détail, mémoire et
  couverture visuelle. Distinguer centres dans le champ, objets soumis
  et objets dont la représentation est vérifiée à l'écran. Utiliser des
  captures de vues témoins pour vérifier la couverture, y compris les
  transitions du parcours B. Documenter les limites des mesures.

### Entités principales

- **Objet au sol** — Zone, maille ou corridor porteur d'une géométrie
  source et d'une identité stable.
- **Vue de référence** — État visuel attendu pour une caméra à l'arrêt,
  avec une liste de repères à contrôler.
- **Passage mesuré** — Rejeu d'un profil, avec ses images présentées, ses
  gestes, ses contrôles et les limites de ses mesures.

## Critères de réussite

### Résultats mesurables

| Critère | Condition vérifiée |
| --- | --- |
| SC-001 | Pour chaque passage B, A et C, au moins 60 images/s effectivement présentées sur 60 s de navigation, avec au moins 95 % des intervalles entre images à 20 ms ou moins. |
| SC-002 | Pour chaque passage, au moins 95 % des survols et 95 % des clics donnent un retour visible en 100 ms ou moins. Chaque arrêt donne le meilleur détail local défini pour cette vue en 1 s ou moins. |
| SC-003 | Les 90 pointages de chaque passage correspondent aux identités attendues. La zone déplacée conserve son identité et sa sélection, et les zones voisines restent inchangées. |
| SC-004 | Les scènes témoins conservent les raccords, les trous et l'occultation attendus. L'écart maximal de drapage reste de 1 pixel. Les erreurs horizontales de calcul et de pointage au sol restent chacune inférieures ou égales à 10 cm sur les repères indépendants. |
| SC-005 | La comparaison fournit une décision motivée pour B et des verdicts distincts pour A et C. Elle indique les objets dans le champ et les preuves de représentation sur les vues témoins, en plus des mesures de cadence, d'interaction et de mémoire. Une mesure indisponible est signalée. |

Un échec de B ne peut être compensé par un résultat sur A ou C. Chaque
passage est évalué séparément, sans moyenne entre répétitions.

## Hypothèses et périmètre

- Reprendre les trois profils, les données synthétiques et la charge du
  [protocole S5](../001-technical-feasibility/spec.md), soit 5 000 zones
  et 50 000 mailles, pour environ un million de sommets sources. Conserver
  un échauffement et trois passages mesurés par profil et configuration.
- Comparer les trois approches convenues pour la prochaine étude. Il s'agit
  du rendu géométrique optimisé, des textures géographiques inspirées de
  World Wind 1.4 et de leur combinaison avec des éléments dynamiques.
  Les choix de réalisation et d'instrumentation relèvent du plan.
  [Référence World Wind 1.4](https://github.com/hujiulin/WorldWind/blob/d2cbe8a57553ad410d7f480dba34b0be3082ad96/PluginSDK/ProjectedVectorTile.cs#L1027).
- La référence Windows reprend la RTX 5060 Ti et la zone de globe de
  1 920 × 1 080. Consigner le mode de présentation et la fréquence active
  avant la campagne. Si un mode supérieur à 60 Hz est disponible, contrôler
  l'effet de la fréquence sur la cadence dans un essai séparé.
- Les objets en altitude et la carte 2D sont hors du périmètre de cet
  essai. Les validations ouvertes de S5 sur le hors connexion et Linux
  natif restent suivies dans le premier essai.
