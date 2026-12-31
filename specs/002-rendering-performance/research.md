# Arbitrages techniques

## Comparaison dans un même exécutable

**Décision proposée.** Garder le parcours intégré et choisir le mode au
démarrage. Conserver un mode témoin qui rejoue S5 avec le nouvel
instrument, en plus des trois variantes.

**Motif.** Les rapports historiques restent utiles, mais le témoin
actuel de survol dépend de `contains_object`, une vérification de
résidence d’un lot géométrique. Elle ne s’applique pas à une texture et
ne prouve pas l’apparition du contour sur l’écran. Un témoin commun par
geste, des règles de préparation propres aux modes et des captures
indépendantes donnent une comparaison plus juste.

**Options examinées.** Réutiliser directement les chiffres S5 évite un
rejeu mais mélange deux définitions de la preuve. Des exécutables séparés
risquent de faire varier la fenêtre et le traitement des entrées.

## Représentation du fond vectoriel

**Décision proposée.** Garder le quadrillage géographique S5 à deux
racines, avec une clé dérivée distincte des ressources d’imagerie et de
relief. Préparer les contours en double précision dans le cœur et les
rasteriser hors écran avec wgpu. Commencer à 512 × 512 texels intérieurs
par tuile, avec bordure d’échantillonnage et alpha prémultiplié. Figer les
paramètres de l’expérience avant les passages. Tester si cette résolution
suffit aux vues de référence.

**Motif.** World Wind 1.4 rasterise lignes et polygones par secteur et
affiche le parent par quadrant lorsque l’enfant correspondant est
indisponible. Dans Mercatia, le maillage impose actuellement des UV
locaux et le shader terrain lit l’imagerie. La composition devra
transformer les UV vers la sous-fenêtre de l’ancêtre et exclure les jupes
du relief. Le terrain peut ainsi garder son propre détail et assurer
l’occultation de la couche au sol.
[Source World Wind 1.4](https://github.com/hujiulin/WorldWind/blob/d2cbe8a57553ad410d7f480dba34b0be3082ad96/PluginSDK/ProjectedVectorTile.cs#L1027).

**Options examinées.** La rasterisation CPU exigerait un rendu logiciel
nouveau ou une dépendance supplémentaire et des transferts d’images.
La géométrie seule reste une variante importante, avec réutilisation des
fragments et mesure du coût de la subdivision. Une autre projection ne
sera étudiée que si les tests de raccord, de précision ou des pôles
révèlent une limite du quadrillage actuel.

## Travail périmé et mises à jour

**Décision proposée.** Distinguer une nouvelle vue, qui change la priorité
des travaux, d’une édition, qui invalide le contenu des secteurs affectés.
Conserver un secteur prêt et compatible quand la caméra bouge. Rejeter
une publication liée à une ancienne révision de contenu. Garder les
parents nécessaires au repli dans les limites configurées.

**Motif.** Une position de caméra différente ne rend pas à elle seule une
tuile géographique invalide. Les images d’une ancienne édition ne
doivent pas être réintroduites par un repli. La préparation par unités
bornées permet de céder la priorité sans attendre un recalcul complet.

**Options examinées.** Invalider tout à chaque geste simplifierait le
suivi des révisions mais détruirait la réutilisation. Préparer ou stocker
tout le globe d’avance déplacerait le coût et fausserait l’évaluation
d’une modification à chaud.

## Mesure de la cadence présentée

**Décision proposée.** Réutiliser les captures et la corrélation
PresentMon de S5. Fixer la référence de rafraîchissement et consigner le
mode actif avec le pilote et le mode de présentation. Tester séparément
un affichage au-dessus de 60 Hz lorsqu’il est disponible.

**Motif.** Les mesures S5 proches de 59,94 images/s sont compatibles
avec une limite d’affichage, ce qui reste à vérifier. Les soumissions
applicatives et la fréquence du moniteur ne suffisent pas à établir la
cadence effectivement présentée.

**Options examinées.** Un compteur interne reste utile au diagnostic.
Une campagne WSL2 renseigne sur ce backend et doit être publiée
séparément des preuves Linux natives.
