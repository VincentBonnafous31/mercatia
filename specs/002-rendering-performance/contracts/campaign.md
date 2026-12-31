# Contrat de la campagne comparative

## Interface proposée

La commande `mercatia-demo run` conserve ses options S5 et reçoit
`--render-mode s5|geometry|textures|hybrid`. Chaque campagne écrit dans un
répertoire vide et indique son mode dans le manifeste. Sans cette option,
le comportement de référence S5 est conservé pendant l’essai. Aucun mode
ne peut changer silencieusement pendant un passage. La commande
`report --input` conserve ses lecteurs historiques. Une synthèse compare
les campagnes dont les empreintes des recettes et le protocole concordent.

## Preuves attendues

| Preuve | Contenu et règle de comparaison |
| --- | --- |
| Manifeste | Révision du code, mode, empreintes des profils et des témoins, température ou état thermique si disponible, matériel, système, backend, pilote, version optimisée, rectangle physique, rafraîchissement et mode de présentation, budgets et état initial des caches. |
| Trame | Identifiant stable de soumission, phase et horodatage monotone, statistiques de préparation et de transfert, allocations disponibles, niveau demandé et représentations soumises. |
| Interaction | Numéro et type de geste, instant de réception, identifiants attendu et obtenu. Même témoin numéroté dans tous les modes, dessiné si le mode soumet le retour prévu pour cet objet. Un témoin textuel seul ne suffit pas à qualifier la représentation. |
| Présentation | Corrélation univoque, horloges qualifiées, incertitude et compteurs de perte. Distinguer une soumission écartée, une image affichée et une mesure indisponible. Retenir la première image présentée qui porte le témoin. En cas d’incertitude au voisinage d’un seuil, ne compter le succès que si toute la plage est dans le délai. |
| Détail local | Début d’arrêt, état cible fixé avant l’essai avec des vues stabilisées et preuve de la première présentation compatible. La complétude inclut les secteurs attendus, la révision, le niveau et la disponibilité GPU. Une file vide ne suffit pas. |
| Couverture | Sur les mêmes vues, compter les centres dans le champ et les objets effectivement soumis par lot, avec déduplication des fragments. Pour les textures, relever les secteurs, niveaux et objets ayant contribué, avec ce sens explicite. Contrôler à l’écran une liste figée de repères et signaler les ambiguïtés de couverture ou d’occlusion. |
| Édition | Ancien et nouveau pointages, sélection et révision, ainsi que l’image ou capture qui montre la nouvelle empreinte et la disparition de l’ancienne. |

Les contrôles pixels détaillés sont exécutés dans un rejeu hors
chronométrage, avec le même mode, les mêmes repères et les mêmes états de
caméra. Inclure les deux arrivées régionales et la rotation mondiale de
B, ainsi que la transition parent/enfant et les cas US2. Les preuves hors
chronométrage ne remplacent pas la capture de présentation de la campagne.

## Verdict

Rapporter chaque répétition séparément. La latence est calculée par type
de geste sur le nombre total prescrit, avec au moins 57 survols sur 60 et
29 clics sur 30 dans le délai. Une campagne dont la présentation n’est
pas qualifiée ne peut valider ni la cadence ni la réactivité visuelle.
Ne pas comparer comme équivalentes des campagnes dont le poste,
l’affichage, la charge ou la procédure de mesure diffèrent. Signaler les
diagnostics sur un autre système ou à une autre fréquence séparément.
