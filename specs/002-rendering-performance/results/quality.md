# Contrôles de qualité du deuxième essai

## Windows Vulkan

Le formatage, Clippy strict et les tests ordinaires du workspace passent.
Le test d’architecture vérifie les frontières des trois crates et
l’héritage des lints. Les deux démonstrations ont rendu 180 trames avec
leurs données locales dans chacun des trois modes. Une collecte Windows
complémentaire a observé douze lancements sur des caches vides puis
alimentés. Elle a détecté les deux témoins IPv4 et IPv6 sans perte ETW
et aucune ouverture de socket IP pour les processus Mercatia suivis.
Les 3 607 empreintes des données sources sont identiques avant et après.
Le suivi de processus confirme les douze fermetures. Les codes de sortie
manquent dans ce relevé et les douze journaux d’erreur sont vides.
[Observation Windows](windows/offline/socket-observation.json) ·
[Empreinte de la trace](windows/offline/trace-sha256.json).

Les deux exécutables finaux ont effectué douze lancements supplémentaires
sur caches vides puis alimentés avec douze codes de sortie à zéro. Les
3 607 empreintes sont restées identiques. Windows a annulé l’élévation
prévue pour répéter la trace ETW sur ces exécutables. La preuve réseau
provient donc de la collecte qualifiée précédente.
[Résultats des douze lancements](windows/offline/local-startup.json) ·
[Empreintes des exécutables](windows/offline/local-startup-configuration.json).

Les contrôles GPU sur la RTX 5060 Ti comparent la projection et le pointage
à des repères indépendants. Les tests de déplacement vérifient l’ancienne
empreinte, la nouvelle, la conservation de la sélection, la zone voisine et
la priorité d’un polygone de premier plan.

| Mode | Erreur raster maximale sur les repères à la verticale | Erreur maximale sur la crête oblique |
| --- | ---: | ---: |
| Géométrie | 0,000 px | 0,471 px |
| Textures | 0,500 px | 0,783 px |
| Hybride | 0,500 px | 0,783 px |

La limite d’un pixel reste inchangée. Aux dix repères à la verticale,
l’erreur horizontale de pointage maximale est de 2,442 cm. Les tuiles
vectorielles peuvent affiner indépendamment du terrain. Le rendu utilise
les tuiles de relief locales seulement quand elles couvrent toute la vue
cible. Sur la crête, des textures plus fines limitent l’erreur à
l’approche du relief. Les mesures d’édition hors écran ne prouvent pas
la présentation de l’image dans les parcours chronométrés.

Les trois modes réussissent également les contrôles de raccord et de
pointage à l’antiméridien et de couverture du pôle. Le test polaire
ne relève aucun pixel manquant dans le rectangle témoin de 260 × 261
pixels. [Crête](windows/controls/ridge-textures.png) ·
[Précision](windows/controls/precision-hybrid.png) ·
[Pôle](windows/controls/capture-pole.png).

Le calcul des allocations inclut la texture d’identifiants utilisée
pour respecter l’ordre des couches au survol. Sur les captures de
précision à 1 280 × 720, les allocations GPU suivies des modes texturés
atteignent environ 201 Mo. Le mode géométrique utilise environ 7,4 Mo
sur cette petite scène. Ces points de contrôle complètent les chiffres
de campagne sur l’ancien exécutable.

## Linux

Formatage, Clippy strict et tests du workspace passent sous Ubuntu WSL2.
Le backend graphique observé est OpenGL sur Mesa D3D12 pour le GPU
NVIDIA. Le rejeu optimisé de B à 7,25 s a rendu la vue mondiale dans les
trois modes. Les traces `strace` ciblées sur ces processus et leurs
descendants ne montrent aucun appel de création de socket IPv4 ou IPv6.
L’empreinte du manifeste local est restée identique. Le rejeu précédent
sur la vue de contrôle à l’antiméridien avait dépassé le délai d’attente
en géométrie sous WSL2. Ces observations ne qualifient ni la présentation
ni le parcours complet sur Linux natif.
[Empreintes du rejeu mondial](wsl2/offline.json).

Le rejeu du correctif final a produit les trois captures avec le même
backend et aucun appel de création de socket IPv4 ou IPv6. Le terrain
restait en cours de chargement au terme des 60 s de chaque contrôle.
Le poste disponible expose Ubuntu dans WSL2. La validation sur une
session Linux native reste suivie dans S5 par les tâches T019 et T038.
[Traces du rejeu final](wsl2/offline-final.json) · [Suivi S5](../../001-technical-feasibility/tasks.md).

## Présentation et traces

Les tests du convertisseur et du rapport couvrent les images abandonnées,
les intervalles non appariés, les pertes et l’incertitude d’horloge.
La [qualification Windows](windows/calibration) associe toutes les trames
du passage court aux données PresentMon avec zéro perte ETW. Les 36
passages mesurés sont corrélés avec zéro perte dans les quatre sessions.
Le premier rendu de la modification est affiché sur les trois passages
des profils A et C pour chaque mode.

| Mode | A, délai d’affichage de la modification | C, délai d’affichage de la modification |
| --- | ---: | ---: |
| S5 | 1,005 à 1,107 s | 2,075 à 2,224 s |
| Géométrie | 0,373 à 0,402 s | 1,085 à 1,153 s |
| Textures | 0,458 à 0,484 s | 0,148 à 0,152 s |
| Hybride | 0,475 à 0,489 s | 0,146 à 0,181 s |

Les contrôles Vulkan hors écran vérifient en complément le retrait de
l’ancienne empreinte, la présence de la nouvelle et la conservation des
voisins. Le [bilan](summary.md) détaille les verdicts par profil.
