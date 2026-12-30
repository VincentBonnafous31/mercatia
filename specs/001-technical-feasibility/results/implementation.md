# Journal d’implémentation S5

2026-12-28. Branche 001-technical-feasibility, préparation validée.
T001 : ADR 0002 consigné.
T002 : cinq paquets, Rust 1.99.1, lints hérités, Cargo.lock et licences examinées.
T003 : test de métadonnées passé après préchargement cargo fetch --locked.
Premier essai bloqué par ab_glyph non présent dans le cache ; aucun défaut
architectural observé après préchargement.
T004 : schéma typé et protocole de preuve définis avant les essais du rendu.
Aucune mesure de fluidité ou de précision écran encore réalisée.

Référence géodésique indépendante : EPSG 9602, exemple mer du Nord,
[EPSG](https://epsg.io/9602-method) et valeurs arrondies au millimètre
[Apache SIS](https://apache.googlesource.com/sis/+/2b1ed5b6c5a55cd03dababda10a9ce49eb75106f/endorsed/src/org.apache/sis/referencing/test/org/apache/sis/referencing/operation/provider/GeocentricTranslationTest.java).
Tolérance 1 mm sur ce triplet et les axes analytiques.

T005-T010 : tests initialement en échec (API absentes), puis 12 tests du workspace réussis sous Windows. Référence EPSG, axes et déplacements de 2 cm contrôlés. Aucune conclusion de précision écran.


## Reprise du 2026-12-29 — corrections et captures US2

Choix utilisateur : Astra, effort moyen.
Les deux tests de régression ont été observés en échec puis réussis :
- résidus submicrométriques aux pôles et borne de pente ;
- génération régionale en groupes complets de quatre tuiles sœurs.
Le jeu généré porte désormais la version 3-seed-1 (target/local-s5-v3).
La préparation des objets attend aussi une étape sans chargement ni nouveau
maillage terrain, afin de ne pas subdiviser un champ transitoire incomplet.

La capture régionale réussit sur RTX 5060 Ti/Vulkan : 428 tuiles visibles,
41 729 344 octets GPU suivis. Point, ligne, polygone troué, cercle et quadrilatère
sont visibles dans target/us2-region.png. La capture antiméridien réussit aussi :
410 tuiles, 40 108 056 octets suivis, target/us2-dateline.png.
Ces captures ne prouvent ni SC-002/004 ni la fluidité de présentation.

Contrôles Windows : cargo fmt --all, Clippy workspace/all-targets avec -D warnings
et cargo test --workspace --locked --offline réussis. Le test GPU explicite est
ignoré dans la suite générale ; les captures exécutent effectivement les shaders.
Les changements de cette reprise ne sont pas encore revérifiés sous Linux.

### Prochaine reprise

- Compléter le branchement des objets et événements dans standalone (egui et
  snapshot sont branchés, standalone affiche encore uniquement le terrain).
- Ajouter les contrôles indépendants de précision et les preuves US2, puis le
  rendu au pôle. Ne pas déclarer US2 validé sur la seule inspection des captures.
- La préparation des objets est encore synchrone et doit être bornée/déplacée
  sur un travailleur pour la charge S5 ; étudier les transitions de détail et
  l’accord terrain de calcul/rendu.
- Continuer ensuite les profils B/A/C et l’instrumentation selon tasks.md.
- tasks.md coche T001-T018 ; les travaux US2 existent mais leurs jalons restent
  à revoir avant de cocher. Aucune publication GitHub effectuée.

Inspection de la capture antiméridien : le terrain est visible, mais les objets témoins ne le sont pas. Le succès de la commande snapshot vérifie seulement la présence de terrain ; il faut ajouter une condition de fin liée aux objets préparés et diagnostiquer ce cas avant toute validation US2.

## Correction ciblée du 2026-12-29 — objets à l’antiméridien

Périmètre demandé : uniquement cette capture, test de régression et vérification
GPU, puis arrêt. Branche vérifiée : `001-technical-feasibility`.

Deux causes distinguées :
- La sortie après huit secondes ne garantissait pas la préparation des objets.
  L’ancienne capture comptait 410 tuiles ; le nouvel essai du code initial en
  comptait 446 et montrait déjà le polygone. Le résultat dépendait donc du
  chargement. `snapshot --focus dateline` attend désormais les lots non vides
  des objets 6 et 7, les synchronise et les dessine avant la lecture GPU.
  Une attente de 60 secondes sans résultat produit une erreur explicite.
- La ligne de 20 m de largeur représentait environ 0,22 pixel à 80 km de
  distance, en 1280 × 720. Le test GPU initial échouait sur `missing line half`.
  Le globe choisit maintenant une largeur de ruban comprise entre un et deux
  pixels à la distance cible, par paliers, avec un minimum de 20 m.
  `PreparedScene::update_with_line_width` invalide les lots lorsque cette largeur
  change ; `update` conserve sa largeur par défaut de 20 m. Les coordonnées
  source et le calcul de sélection restent inchangés. Cette correction commune
  au rendu des lignes ne modifie ni les données témoins ni le cadrage.

### Preuves et commandes

Test GPU ajouté : `examples/integrated/tests/snapshot.rs`. Échec observé avant
correction, puis réussite après correction, avec cache initialement vide puis
alimenté. Le test génère le jeu synthétique dans `target/dateline-regression/data`.
Il exige des pixels de chaque objet dans les deux moitiés de l’image et vérifie
que le centre du trou ne contient pas la couleur du polygone.

```text
cargo test --locked --offline -p mercatia-demo --test snapshot -- --ignored --nocapture
```

Windows, profil debug, NVIDIA GeForce RTX 5060 Ti, Vulkan, pilote 610.88,
wgpu 30.0.2, 1280 × 720, source `3-seed-1`. Dernier résultat :
446 tuiles visibles, objets préparés `[6, 7]`, 48 061 360 octets GPU suivis.
Dans les colonnes 400..640 : 12 550 pixels jaunes et 398 pixels de ligne verte ;
dans les colonnes 640..880 : 12 544 et 431. Aucune erreur de validation wgpu.
Capture inspectée : `target/dateline-regression/capture.png` (non versionnée).

Tests CPU ajoutés : refus de terminer avec une scène préparée vide ; largeur
de ligne supérieure à un pixel dans la vue témoin, invalidation lors du changement
de largeur, stabilité sans changement, rejet des largeurs invalides et conservation
de la géométrie source.

Contrôles Windows réussis :

```text
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo test --workspace --locked --offline
```

Le test GPU de capture est ignoré dans la suite générale et a été exécuté
explicitement avec la commande ci-dessus. L’autre test GPU existant de validation
des ressources n’a pas été relancé dans cette reprise.

Limites : WSL inaccessible dans cette session (`Wsl/E_ACCESSDENIED` lors de
`wsl --list --quiet`), donc aucune nouvelle validation Linux/WSL ; Linux natif
non testé. Le délai de capture est vérifié entre les opérations synchrones et
ne constitue pas une interruption d’un calcul de drapage en cours. La largeur
visuelle est une convention de rendu, pas une preuve de précision métrique.
La capture ne valide ni US2 dans son ensemble, ni SC-002/004, ni la fluidité.
Les jalons de `tasks.md` restent inchangés. Arrêt après cette correction,
sans poursuite des autres travaux ni publication GitHub.

### Relance des contrôles sous Windows et Ubuntu WSL2

L’exécution de `wsl.exe` hors du bac à sable Codex a permis d’accéder au dépôt.
Le formatage, Clippy strict et les tests du workspace sont passés sur Windows
et Ubuntu WSL2. La capture de régression a de nouveau réussi sous Windows,
sur la RTX 5060 Ti avec Vulkan, avec les mêmes comptages de pixels.

Sous WSL2, les deux tests GPU ignorés dans la suite générale ont été lancés
explicitement avec les réglages suivants :

```bash
export GALLIUM_DRIVER=d3d12 MESA_D3D12_DEFAULT_ADAPTER_NAME=NVIDIA WGPU_BACKEND=gl
export LD_LIBRARY_PATH="/usr/lib/wsl/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
cargo test --locked --offline -p mercatia-demo --test snapshot -- --ignored --nocapture
cargo test --locked --offline -p mercatia-wgpu --test validation -- --ignored --nocapture
```

La capture a sélectionné `D3D12 (NVIDIA GeForce RTX 5060 Ti)`, backend GL,
Mesa 26.0.8-1ubuntu0.3. Elle a dépassé le délai de 60 s en attendant les lots
des objets 6 et 7, puis le processus a terminé avec `SIGSEGV`. Le test de
validation des ressources a également terminé avec `SIGSEGV`. Les deux essais
ont émis des avertissements d’accès à `/dev/dri` et la cause des arrêts n’est
pas établie. La vérification GPU sous WSL2 reste en échec. Linux natif reste
à tester.

### Diagnostic du SIGSEGV sous Ubuntu WSL2

Le test de validation des ressources reproduit le crash hors de la capture.
Sur le même exécutable, le rendu logiciel llvmpipe passe. Avec Mesa D3D12,
la trace du chargeur (`LD_DEBUG=files`) montre le déchargement de
`libd3d12core.so` après sa mise en mémoire à l’adresse `0x743866753000`.
Le noyau relève ensuite un défaut d’exécution à `0x743866a41b10`, soit
`libd3d12core.so+0x2eeb10` dans la zone qui vient d’être libérée.

Ce décalage et les empreintes SHA-256 des deux bibliothèques D3D12 de WSL
correspondent au [signalement WSLg 1497](https://github.com/microsoft/wslg/issues/1497).
La fonction de nettoyage enregistrée par la bibliothèque reste associée au
thread. À sa sortie, la glibc tente de l’appeler après le déchargement.
Le [signalement WSLg 1533](https://github.com/microsoft/wslg/issues/1533)
décrit également ce mécanisme. Le diagnostic local repose sur le chargeur,
le journal du noyau et les essais comparatifs, sans pile GDB locale.

Contournement vérifié sur les deux exécutables de test Linux, avec les variables
graphiques de la relance ci-dessus. Pour le reproduire avec Cargo, limiter le
préchargement au processus de test via le lanceur de la cible Linux x86_64.

```bash
CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER="env LD_PRELOAD=/usr/lib/wsl/lib/libd3d12core.so" \
  cargo test --locked --offline -p mercatia-wgpu --test validation -- --ignored --nocapture
```

Le test de validation passe en 1,32 s malgré les avertissements EGL sur
`/dev/dri`. La capture sur RTX 5060 Ti se termine sans SIGSEGV mais échoue
en 61,59 s après expiration du délai d’attente du terrain et des objets 6 et 7.
La cause de ce dépassement de délai reste à déterminer séparément.

### Diagnostic des 60 secondes sous Ubuntu WSL2

Le délai expire pendant le chargement du terrain. Le test place le cache sous
`target/dateline-regression/cache`, sur le montage Windows `/mnt/c`. Pour chaque
clé absente de la RAM, `TileCache::get` appelle `files()` avant de filtrer par
préfixe. Cette fonction lit les métadonnées des 1 188 fichiers à chaque recherche.
Le travailleur traite les demandes en série. Tant qu’il en reste en attente,
`Globe::prepare_objects` diffère la préparation des objets 6 et 7.

Mesure avec une sonde temporaire, retirée après l’essai. Même exécutable debug,
source 3-seed-1 sur `/mnt/c`, même contenu de cache déjà alimenté (5 319 134
octets), RTX 5060 Ti via Mesa GL/D3D12 et contournement du SIGSEGV actif.
Seul l’emplacement du cache change.

| Mesure | Cache sur /mnt/c | Copie dans /home/dev |
| --- | ---: | ---: |
| Énumération simple, moyenne de 5 passages | 3,68 ms | 0,36 ms |
| Inventaire avec métadonnées via disk_bytes, moyenne de 5 passages | 605,31 ms | 2,47 ms |
| Première lecture par clé via get, moyenne de 8 clés distinctes présentes | 613,22 ms | 2,71 ms |
| Durée de la boucle de capture | 60,00 s, délai expiré | 9,11 s, succès |
| Maillages transférés / tuiles visibles | 47 / 32 | 594 / 446 |

Sur `/mnt/c`, les 8 587 tours cumulent 43,66 s de pause, 12,86 s dans les
appels de rendu, 3,35 s de mise à jour, 81 ms de transfert et 5 ms dans les
appels de préparation et de synchronisation des objets. Ces durées mesurent
le thread appelant. Le chargeur travaille en parallèle. Le coût mesuré hors
rendu explique la progression observée, avec deux lectures par maillage.

Sur le disque Linux, les assertions existantes appliquées au PNG ont réussi
(12 552 pixels jaunes par moitié, 398 et 431 pixels de ligne, trou préservé).
La commande `snapshot` d’origine a également réussi avec un cache Linux vide.
Son PNG `target/dateline-regression/dateline-wsl.png` a la même empreinte SHA-256
que celui de la sonde. Pour reproduire depuis la racine sous Ubuntu WSL2 avec
le binaire Linux debug et le jeu déjà généré, choisir un cache sur le disque Linux.

```bash
GALLIUM_DRIVER=d3d12 MESA_D3D12_DEFAULT_ADAPTER_NAME=NVIDIA WGPU_BACKEND=gl \
  LD_LIBRARY_PATH=/usr/lib/wsl/lib LD_PRELOAD=/usr/lib/wsl/lib/libd3d12core.so \
  target/debug/mercatia-demo snapshot --focus dateline \
  --data target/dateline-regression/data --cache "$HOME/mercatia-cache-dateline" \
  --output target/dateline-regression/dateline-wsl.png
```

Le test automatisé conserve son chemin sur `/mnt/c` dans cette installation.
Une correction durable consisterait à indexer les fichiers à l’ouverture du
cache et à maintenir cet index lors des écritures, évictions et purges. Les
mesures portent sur WSL2 uniquement.

## Reprise US2 — fenêtre autonome et preuves de contrôle

La fenêtre autonome utilise le pipeline d’objets et expose le survol et la
sélection. Les tests de géométrie, de déplacement et de pointage couvrent
les cas limites supplémentaires. Dix repères analytiques sont consignés dans
`fixtures/s5/precision.json`, avec des mesures distinctes du calcul,
du pointage et de la projection CPU.

Le formatage, Clippy strict et les tests du workspace sont passés sous
Windows et Ubuntu WSL2. Le test GPU explicite des trois vues est passé
sur RTX 5060 Ti sous Windows/Vulkan et WSL2/Mesa GL sur D3D12. La vue
régionale attend maintenant ses objets témoins avant la capture, comme
la vue à l’antiméridien et celle du pôle. Le test WSL2 utilise un cache
sur le disque Linux, conformément à la décision de reporter l’optimisation
du cache.

Les résultats, les preuves disponibles et les critères encore ouverts
sont consignés dans [us2.md](us2.md).

## Reprise US2 — drapage polaire

La limite d’arête de 1 024 m supprime les 147 pixels manquants de la zone
intérieure contrôlée du polygone polaire sur Windows. Le test GPU passe
également sous WSL2. La régression est désormais vérifiée avec les
captures régionale et antiméridien. Formatage, Clippy strict et tests du
workspace réussissent sur les deux plateformes.

Le test de pointage dans les deux fenêtres sous Windows a reproduit la
sélection du polygone, le survol indépendant de la ligne et la désélection
dans le trou. Les preuves, les mesures et le coût mémoire sont consignés dans
[us2.md](us2.md).

## Reprise US2 — crête, précision raster et zoom

Un dégagement radial de 1 cm pour les sommets rendus ferme les trous
observés sur le versant visible de la crête synthétique. Le test oblique
mesure au plus 0,471 pixel d’écart horizontal sur 18 contrôles et vérifie
que les fragments derrière la crête sont masqués et non sélectionnables.
Les dix repères analytiques sont également vérifiés par lecture GPU à
3,45 cm/pixel. Les résultats GPU et les contrôles du workspace passent
sous Windows et WSL2. Sous Windows, le zoom conserve la sélection 6
dans les deux fenêtres. [Détail des mesures et limites](us2.md).

## Reprise US2 — priorité entre objets superposés

Une scène dédiée a reproduit la réapparition du polygone de fond à travers
la couche supérieure. Le test GPU Windows comptait 399 pixels de la
mauvaise couleur dans la zone contrôlée, puis zéro après avoir réservé
l’écriture du tampon de profondeur au terrain. Les objets drapés
en lisent la profondeur pour l’occultation et respectent l’ordre
des couches. Le test de crête confirme que le relief masque toujours
les fragments arrière. Voir [le protocole et les preuves](us2.md).

## Reprise US2 — préparation en arrière-plan

T023 est réalisé. Le travailleur de géométrie réutilise ses lots et ne
traite qu’une demande à la fois. Le contrôleur publie les résultats
correspondant à la scène, à la caméra et au terrain courants, avec les
clés des lots modifiés et supprimés. Les fragments portent la profondeur
maximale de subdivision réellement atteinte.

Pour la scène de contrôle polaire, la préparation directe a pris 3,43 s.
En arrière-plan, le plus long appel de programmation ou de relève mesuré
sur le fil d’affichage a pris 95 µs. Les transferts GPU ne sont pas inclus
dans la mesure. Voir [le bilan US2](us2.md).

## Clôture d’US2 — T028

Les fenêtres autonome et intégrée passent les rejeux GPU Windows. Chacune
retrouve les dix identifiants de précision avec une erreur horizontale
maximale de 2,442 cm et respecte le seuil de drapage de 1 pixel sur la
crête, avec un écart maximal de 0,471 pixel. Les deux témoins masqués
par le relief ne répondent pas à la sélection. Les captures annotées,
les pointages et la procédure figurent dans [le bilan US2](us2.md).

Le formatage, Clippy strict et les tests du workspace sont passés sous
Windows et Ubuntu WSL2. Les quatre contrôles GPU hors écran de crête,
superposition, précision et captures témoins ont été relancés avec succès
sous Windows/Vulkan. Les mesures en fenêtre concernent Windows. Linux
natif reste à tester. Le verdict complet de SC-003 dépend des trois
parcours de charge prévus dans US3.

## Reprise US3 — profils de charge T029

Les scènes B, A et C ont été générées séparément à la graine 1. Les tests
comptent 5 000 zones, 50 000 mailles et 1 000 000 de sommets source dans
chacune. Leurs trois recettes JSON ont aussi été produites par la CLI.
Les 60 survols et 30 clics par profil retrouvent les témoins attendus
sur le relief analytique, et le déplacement conserve la sélection et
libère la position d’origine. Pour A, les proportions de centres dans
le champ satisfont le minimum de 80 % aux instants contrôlés toutes les
500 ms. Le parcours mesuré devra encore vérifier cette proportion sur
ses trames effectives.

Formatage, Clippy strict et tests du workspace réussis sous Windows et
Ubuntu WSL2, avec `--locked --offline` pour Clippy et les tests. Les
contrôles concernent les recettes, les scènes et le pointage CPU des
témoins sur la surface analytique. Le rendu des parcours en charge, les
mesures de présentation et Linux natif restent à valider.

## Reprise US3 — exécution et rapport

T030 à T033, T035 et T036 sont implémentées. Le sélecteur conserve une
hystérésis pendant les mouvements, réserve le détail local aux objets
pointés et applique un plafond distinct à l’arrêt. Les lots GPU mis à jour
gardent les identifiants et passent par une file bornée. Les tests de
budget vérifient la priorité de sélection, le retour des voisins à
l’arrêt et l’envoi des lots sur plusieurs trames.

La première campagne Windows menait les trois profils à terme. Les
neuf journaux mesurés et les trois échauffements sont archivés avec
leurs manifestes. Deux survols divergent lors du deuxième passage de C.
La réception du résultat CPU et l’existence d’un retour visible sont
relevées séparément. [Bilan Windows](windows/README.md).

L’accès ETW a été débloqué par une autorisation du Product Owner.
Les essais directs PresentMon ont séparé présentations effectives et
abandons. Les formats testés ne fournissent pas les valeurs de pertes.
Le collecteur de validation a été complété par un relevé de session
Win32 et des repères QPC dans l’application. [Bilan de présentation](presentation.md).

## Campagne de référence Windows

T034 et T037 sont terminées. La calibration s’est faite à zéro perte
ETW et les neuf passages sont corrélés à PresentMon. Le débit présenté
est compris entre 59,92 et 59,95 images/s. Le seuil de présentation
de 60 images/s est donc manqué. Pour B, aucun passage ne présente le
meilleur détail dans les 5 s d’arrêt. Les 810 pointages de cette campagne
retrouvent les identifiants attendus. Les journaux, les correspondances
et le CSV système sont classés dans [le dossier de mesure Windows](windows/qualified/README.md).

## Reprises Ubuntu WSL2

L’attente de négociation du viewport a permis trois passages valides
pour B et A sous XWayland. C avait déjà terminé ses trois répétitions
dans la même configuration graphique. Les bilans CPU de B, A et C
donnent respectivement 268, 270 et 250 pointages conformes sur 270.
Wayland annonce `wp_presentation`, mais cette session WSLg passe par RDP
et l’interface de rendu ne journalise pas ces retours. La présentation
effective sur Linux natif demeure à qualifier. [Bilan WSL2](linux/README.md).
