# Spécification 001 — Faisabilité du globe interactif Mercatia (S5)

**Branche** `001-technical-feasibility` · **Création** 2026-12-28

**Statut** Validée par le Product Owner le 2026-12-28

**Besoin** Un analyste doit pouvoir explorer hors connexion un globe en relief,
survoler et sélectionner des objets parmi un million de sommets, à 60 images/s.

**Décision attendue.** Le scénario mondial B est la référence métier. Le
Product Owner doit pouvoir juger la fluidité et la fiabilité du pointage à
l’échelle du globe et lors du passage à une vue locale. Deux essais complémentaires
mesurent l’effet de la concentration régionale (A) et des corridors (C).

## Scénarios utilisateurs et tests

### US1 — Explorer un globe hors connexion (P1)

Un analyste ouvre la démonstration autonome sur un poste déconnecté. Il part de la
vue globale, rejoint une zone montagneuse, zoome et incline la vue pour examiner
l’imagerie et le relief. Il peut revenir à la vue initiale.

**Priorité.** L’accès au terrain sans service distant conditionne tous les usages.

**Test indépendant.** Utiliser uniquement le jeu local de référence, sans objets
métier. Répéter sur Windows et Linux, à cache vide puis après redémarrage.

**Scénarios d’acceptation**

1. Étant donné un jeu préparé à l’avance et un cache vide, au premier lancement
   l’analyste voit le globe et retrouve les repères de la zone sans connexion.
2. En passant de la vue verticale à la vue oblique, il distingue la crête et la
   vallée de référence. L’imagerie reste alignée sur ces deux repères.
3. Après avoir visité la zone, il redémarre avec le cache alimenté. Les tuiles
   disponibles uniquement dans ce cache restent consultables. Une purge du cache
   laisse le jeu préparé intact.
4. Si une tuile manque ou est illisible, la meilleure couverture locale plus
   grossière est utilisée. En l’absence de couverture, la zone est signalée comme
   indisponible. L’analyste peut continuer à naviguer.

### US2 — Identifier un objet sur le relief (P1)

L’analyste examine une scène restreinte contenant un repère ponctuel, une ligne,
un polygone troué, une zone circulaire et des mailles à quatre sommets. Il doit
pouvoir distinguer l’objet survolé de l’objet sélectionné.

**Priorité.** Une sélection erronée invalide l’usage, même à cadence élevée.

**Test indépendant.** Rejouer des positions de caméra et de pointeur associées à
des résultats connus, sans le jeu de charge.

**Scénarios d’acceptation**

1. Une ligne et une zone franchissent une crête. En vue oblique, les parties
   visibles épousent le terrain et les parties occultées ne sont pas sélectionnables.
2. L’analyste sélectionne une maille puis en survole une autre. Il retrouve
   simultanément les deux identifiants. Le zoom conserve la sélection et un clic
   dans une zone vide l’efface.
3. Une ligne suit le court trajet de 179,9° E à 179,9° O à l’équateur. Un polygone
   troué franchit aussi l’antiméridien. Chacun est continu sur le globe et conserve
   son identifiant sur les deux côtés. Le trou reste vide et non sélectionnable.
4. Si deux zones visibles se recouvrent, l’objet de la couche visible au premier
   plan est désigné. Un objet situé sur la face opposée du globe ne répond pas.

### US3 — Évaluer la fluidité en charge (P1)

Le responsable de la validation rejoue d’abord la navigation mondiale B, puis
les parcours A et C. Il repère les changements de vue qui provoquent une chute
de fluidité ou une erreur de sélection.

**Priorité.** B reproduit l’usage principal. A et C éprouvent les limites de la
même charge répartie différemment.

**Test indépendant.** Chaque scénario peut être lancé seul avec son jeu local,
ses mouvements de caméra, ses interactions et ses identifiants attendus.

**Scénarios d’acceptation**

1. Au lancement du parcours, le responsable vérifie les effectifs chargés et
   la répartition propre au scénario. Dans B, il passe d’une vue d’ensemble à
   une région, revient au globe et rejoint une autre région. Les objets témoins
   redeviennent identifiables aux mêmes positions lors du retour sur la première.
2. Pendant le déplacement, le survol et les clics restent actifs. Toute baisse
   temporaire du détail préserve l’identité des objets. À l’arrêt, le détail
   maximal disponible revient sans action de l’analyste.
3. Après modification d’une zone témoin, son ancien emplacement ne la désigne plus et le
   nouveau répond avec le même identifiant. Le rapport distingue cette opération
   du chargement et de la navigation.
4. Le rapport présente d’abord B, puis A et C séparément. Il permet de retrouver
   chaque écart par passage et par phase, y compris les essais échoués.

### Cas limites

- Tester les deux sens de franchissement de l’antiméridien, un sommet à ±180°,
  une ligne qui longe cette limite et plusieurs franchissements successifs.
- Approcher les deux pôles sans perdre de repère ni sélectionner la face cachée.
- Pour un clic sur une frontière commune, appliquer la priorité des couches puis,
  à priorité égale, le plus petit identifiant numérique. Tester ce cas séparément
  des clics à l’intérieur des surfaces.
- Hors couverture du relief, signaler que le drapage ne peut pas être vérifié.
  Une donnée absente ne vaut pas une altitude mesurée de zéro.
- Une mesure manquante ou un essai interrompu doit apparaître dans le bilan.

## Exigences

### Exigences fonctionnelles

- **FR-001** Afficher la même scène dans la démonstration autonome et intégrée
  à une interface hôte. Vérifier les mêmes repères, commandes de navigation et
  identifiants sélectionnés dans les deux présentations.
- **FR-002** Permettre la rotation, le zoom, l’inclinaison et le retour à la vue
  initiale avec l’imagerie et le relief locaux, sans tentative de communication
  réseau, même en cas d’erreur.
- **FR-003** Accepter les jeux préparés et le cache persistant, restituer les
  données disponibles après redémarrage et préserver les jeux préparés lors de
  la purge. Signaler à l’hôte les lacunes et le niveau de repli utilisé.
- **FR-004** Afficher les objets de US2 drapés sur le terrain et préserver leur
  géométrie, leurs trous et leur identité aux limites géographiques.
- **FR-005** Rendre le survol et la sélection observables par l’analyste et
  l’hôte. Respecter les occultations, les priorités, la désélection et les
  changements de détail décrits en US2.
- **FR-006** Distinguer une modification de données d’un déplacement de caméra.
  Préserver la sélection de l’objet modifié et les autres objets inchangés.
- **FR-007** Rejouer chacun des trois parcours avec sa charge et ses entrées fixes.
  Indiquer séparément la charge source, la charge dans le champ et le détail
  effectivement représenté. Conserver un relevé de chaque passage.
- **FR-008** Produire, pour chaque scénario, plateforme et phase, un bilan indiquant
  le résultat, la cible et les écarts. Distinguer les limites des données
  des erreurs introduites par Mercatia.

### Entités principales

- **Scène de référence** — jeu local identifié et reproductible, emprise, niveaux
  de détail, imagerie, relief, couches ordonnées et objets de contrôle.
- **Objet géographique** — identifiant stable, couche, géométrie et position.
  Les fragments d’un objet partagé entre tuiles conservent cet identifiant.
- **Parcours** — vues horodatées, actions de navigation, positions du pointeur,
  sélections attendues et modification témoin.
- **Compte rendu d’essai** — versions de la scène et du parcours, configuration,
  mesures, captures de contrôle, écarts et verdict.

## Critères de réussite

### Résultats mesurables

| Critère | Condition de réussite | Exigences |
| --- | --- | --- |
| SC-001 | Sur Windows et Linux, les deux présentations passent tous les cas de US1. Zéro tentative réseau et aucun fichier du jeu préparé modifié après purge. | FR-001 à FR-003 |
| SC-002 | Sur les vues de contrôle, aucun raccord parasite, trou comblé ou segment visible à travers le relief. Écart de drapage maximal de 1 pixel sur les repères projetés de référence. | FR-001, FR-004 |
| SC-003 | Les deux présentations passent tous les pointages de US2. Dans chacun des trois parcours intégrés, 100 % des interactions donnent l’identité attendue, y compris pendant les changements de détail. La zone déplacée conserve son identifiant et sa sélection, sans affecter ses voisines. | FR-005, FR-006 |
| SC-004 | Dans la scène locale de précision, erreur horizontale maximale de 10 cm pour chacun des contrôles de calcul et de sélection au sol, mesurés séparément. | FR-004, FR-005 |
| SC-005 | Sur la configuration de référence, chaque passage mesuré atteint 60 images/s ou plus en moyenne pendant les 60 s de navigation. Au moins 95 % des intervalles entre images y sont inférieurs ou égaux à 20 ms. | FR-007 |
| SC-006 | Pour chaque répétition, au moins 95 % des survols et 95 % des clics donnent un retour visible en 100 ms ou moins. Après chaque arrêt prévu, retour au meilleur détail local en 1 s ou moins. | FR-005, FR-007 |
| SC-007 | Le bilan distingue B, A et C et contient les trois passages mesurés de chacun, le détail des phases, les relevés de mémoire et les incidents. Toute mesure indisponible est explicitée et aucun seuil non mesuré n’est déclaré atteint. | FR-007, FR-008 |

**Décision.** Rendre un verdict pour l’usage principal B et un verdict distinct
pour chacun des essais A et C. Les trois essais sont requis. Appliquer les mêmes
seuils à chaque scénario, sans moyenner les résultats entre scénarios ou passages.
Une réussite sur A ou C ne compense jamais un échec sur B. La validation complète
de S5 exige que les critères communs et les trois scénarios soient satisfaits.
Un seuil manqué donne un résultat négatif sur la configuration concernée.
Un essai incomplet reste non concluant pour les critères non mesurés. Un rapport
d’échec exploitable reste un résultat de l’expérimentation.

## Hypothèses et dépendances

### Périmètre

S5 évalue le globe 3D. La carte 2D complète, la propagation orbitale, les modèles
3D de satellites, les fournisseurs distants et l’intégration métier sont hors
périmètre. Avant le prototype, comparer les solutions cartographiques existantes
pour la navigation, le relief, les données locales et la sélection en charge.
Consigner les possibilités de réutilisation et leurs limites dans l’étude du plan.

### Protocole validé par le Product Owner

La cible de 60 images/s et l’ordre de grandeur d’un million de sommets proviennent
du besoin initial. Le Product Owner a validé le 2026-12-28 les trois scénarios,
la priorité métier de B, les effectifs, les parcours et les seuils ci-dessous.

- **Données.** Utiliser des données synthétiques ou redistribuables. Fixer leur
  version, leur provenance et leurs droits. Documenter les contrôles en latitude
  et longitude WGS84 (degrés), avec hauteur au-dessus de l’ellipsoïde (mètres).
  Pour SC-004, employer une surface synthétique connue et au moins dix repères
  indépendants, vus à la verticale à 5 cm/pixel ou plus fin. Consigner séparément
  les écarts de calcul, de rendu et de sélection. Cette mesure exclut les
  incertitudes du géoréférencement de l’imagerie réelle.
- **Charge par scénario.** 5 000 zones de 160 sommets, dont des polygones et des cercles
  représentés par leur contour, et 50 000 mailles de quatre sommets donnent
  1 000 000 de sommets source. Ne pas recompter la fermeture des contours ni
  les sommets ajoutés pour épouser le terrain. Les objets de US2 font partie
  d’une scène de contrôle distincte.
- **Référence.** Mesurer SC-005 et SC-006 dans la présentation intégrée sous
  Windows sur la RTX 5060 Ti, avec une surface de globe de 1 920 × 1 080 pixels.
  Consigner processeur, mémoire, système, pilote, carte réellement utilisée,
  mode de rendu, version optimisée, fréquence et synchronisation de l’affichage.
  Rejouer sous Linux et consigner les mesures séparément. Distinguer Linux natif,
  WSL et rendu logiciel. Un essai WSL seul ne valide pas Linux natif.
- **Répétitions.** Pour chaque scénario, mesurer le démarrage à froid, effectuer
  un passage d’échauffement puis trois passages mesurés identiques, soit neuf
  passages mesurés par configuration. Réinitialiser la scène avant chaque passage.
  Prévoir 10 s de mise en position, 60 s de navigation, 5 s à l’arrêt puis la
  modification témoin. Pendant la navigation, répartir 60 survols et 30 clics sur
  des cibles identifiables. Figer les positions, les instants et les résultats
  attendus avant le premier essai. Si la charge ou le parcours prescrit n’est
  pas respecté, signaler le passage invalide et le rejouer.
- **Visibilité.** Pour les trois scénarios, compter les zones et les mailles dont
  le centre de référence est dans le champ sur la face visible du globe. Comparer
  ces effectifs aux objets effectivement affichés à chaque changement d’échelle.
  Seul le scénario A impose une proportion minimale dans le champ.
- **Mesures.** Compter les images effectivement présentées pendant les 60 s.
  Relever les intervalles médian, P95 et P99, la latence entre entrée et premier
  retour visible et le délai de retour au détail de référence. Pour chaque arrêt,
  comparer aux tuiles et aux objets attendus dans la même vue stabilisée avec le
  meilleur détail disponible. Consigner les limites configurées et les consommations
  mémoire centrale et graphique au début, au pic et à la fin de chaque phase.
  La mémoire fait l’objet d’un relevé sans plafond éliminatoire pour ce premier essai.
- **Preuves.** Avant réalisation, préparer les résultats attendus indépendamment
  de la démonstration. Tester d’abord les règles déterministes en échec.
  Conserver les captures annotées de US1 et US2, les résultats des contrôles
  hors connexion et les relevés de US3 avec les versions de leurs jeux d’essai.

### Trois répartitions de la charge

| Scénario | Répartition proposée | Parcours mesuré de 60 s |
| --- | --- | --- |
| **B — Mondial, référence métier** | Répartir les objets sur les deux hémisphères et toutes les plages de longitude. Prévoir des repères identifiés dans deux régions de continents différents. | 0–15 s, rotation du globe entier. 15–30 s, zoom sur la première région. 30–45 s, recul puis rotation vers la seconde région et rapprochement. 45–60 s, retour à la première région en repassant par la vue globale. |
| **A — Régional** | Concentrer la charge dans une région. Garder au moins 4 000 zones et 40 000 mailles dans le champ pendant toute la phase mesurée, soit 80 % de chaque catégorie. | Déplacer, incliner et faire pivoter la vue au-dessus de la région dense en variant le zoom dans les limites de visibilité fixées. |
| **C — Corridors** | Disposer les objets en bandes le long de traces au sol synthétiques, dont une franchit l’antiméridien. | Suivre une bande, franchir l’antiméridien, changer d’échelle et retraverser en sens inverse. Contrôler la continuité et l’identité des zones au franchissement. |

Pour B, consigner aussi les mesures par tranche de 15 s afin de distinguer les
ralentissements en vue globale de ceux dus aux transitions. Vérifier les repères
à chaque arrivée dans une région. Pour C, utiliser des géométries préparées sans
calcul orbital.
