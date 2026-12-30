# Étude préalable S5 — décisions proposées

Date 2026-12-28. Cette recherche nourrit le plan et ses arbitrages. Elle ne
constitue ni un benchmark ni une validation des dépendances candidates.

## Cartographie existante

**Décision proposée.** Construire le globe de S5 dans Mercatia et utiliser Walkers
et Galileo comme références de conception.

[Walkers](https://github.com/podusowski/walkers) documente une carte plane egui et
des sources locales PMTiles. Son périmètre examiné ne démontre pas le globe en
relief demandé. Sa compatibilité exacte avec egui 0.37 reste à vérifier si une
réutilisation devient utile.

[Galileo](https://github.com/galileo-map/galileo) fournit couches, projections et
intégration graphique séparée. Son [manifeste main](https://raw.githubusercontent.com/galileo-map/galileo/main/Cargo.toml)
vise wgpu 30 et egui 0.37. La [roadmap](https://raw.githubusercontent.com/galileo-map/galileo/main/README.md)
présente encore globe et terrain comme évolutions à venir. Une compatibilité de
manifeste ne prouve pas une intégration compilée ni la performance de S5.

**Alternatives.** Adopter un moteur existant réduirait le travail de carte plane.
Le globe avec relief, drapage et sélection de S5 demanderait encore une adaptation
dont le coût n’est pas établi. Aucun de ces projets n’est une dépendance retenue
dans le premier plan.

## Intégration du rendu

**Décision proposée.** Rendre le globe dans une texture avec profondeur propre et
la présenter dans egui, en utilisant le même device et la même queue.
Le mécanisme de préparation de
[CallbackTrait](https://docs.rs/egui-wgpu/0.37.0/egui_wgpu/trait.CallbackTrait.html)
permet de soumettre les commandes du globe. La durée de vie des ressources doit
couvrir la préparation et la présentation. Le cœur ne connaît aucun de ces handles.

**Alternative.** Dessiner directement dans la passe principale de l’hôte
couplerait davantage les formats et la profondeur du globe à l’intégration.
La texture intermédiaire a un coût à mesurer, notamment lors du redimensionnement.

## Précision et sélection

**Décision proposée.** f64 pour les positions globales, coordonnées locales f32
sur le GPU et soustraction de caméra en f64 avant conversion. Tester sur surface
analytique et repères indépendants avant optimisation.

**Alternatives.** Les positions globales f32 risquent de dépasser la tolérance
décimétrique. Imposer f64 dans les shaders limiterait la portabilité. Aucun gain
de précision n’est présumé sans contrôle sur les pixels et coordonnées sélectionnés.

Utiliser un index spatial pour filtrer les candidats et un test géométrique CPU
précis, plutôt qu’une lecture de pixel GPU seule. Le rayon, les altitudes, les
occultations et la priorité de couche doivent correspondre à la vue affichée.
[rstar](https://docs.rs/rstar/latest/rstar/) est une dépendance candidate pour
l’index. [earcutr](https://docs.rs/earcutr/latest/earcutr/) est candidate pour les
polygones locaux avec trous. Ni l’une ni l’autre ne résout automatiquement le
drapage sur relief ou les discontinuités géographiques.

## Données locales

**Décision proposée.** Pour les seuls jeux synthétiques de S5, manifeste JSON,
PNG et grilles de hauteur binaires versionnées. Cela permet d’introduire des
lacunes contrôlées et de comparer directement les résultats aux surfaces de référence.

**Alternatives.** PMTiles, MBTiles et GeoPackage restent des possibilités pour
des usages ultérieurs. Leur support complet d’importation et de validation ajoute
du travail sans besoin de données existantes fourni pour S5. Le format de test
ne devient pas une obligation publique de stockage pour toutes les applications.

Aucune clé d’accès ni donnée métier requise. Répéter tous les parcours avec sources
préparées en lecture seule et cache purgeable distinct.

## Fluidité et observation

**Décision proposée.** Tampons persistants, lots par tuile/couche et détails
adaptatifs. Conserver un lien vers l’objet source à tous les détails.
Les erreurs de sélection et les trous ne sont pas des degrés de qualité autorisés.

Mesurer les présentations effectives avec un outil système et les corréler aux
entrées. [PresentMon](https://github.com/GameTechDev/PresentMon) capture des
caractéristiques de présentation sous Windows. Vérifier son fonctionnement sur
le backend et le poste choisis avant d’utiliser ses valeurs pour SC-005 et SC-006.

**Alternative.** Une durée de boucle et un temps de soumission seuls décrivent
l’activité CPU, sans prouver le moment où l’image devient visible.
Les latences de présentation non observables restent non mesurées.

## Conditions d’exécution

Les sondes de préparation du poste, consignées dans le
[bilan](../../docs/bilan-outillage.md), ont compilé egui/eframe 0.37.0 avec wgpu
30.0.2 sous Windows et WSL. Elles ne démontrent pas le drapage ni les performances.
Le dépôt ne contient pas encore le workspace Rust. Les versions des dépendances
candidates seront résolues et contrôlées contre leurs licences pendant la
réalisation, avant leur adoption dans le code.
