# US1 — état des essais

Essais des 2026-12-28 et 2026-12-29. Prototype encore en développement.
Les démarrages observés ne constituent pas une validation complète de US1.

## Windows

Les deux exécutables démarrent et effectuent 120 trames avant fermeture.
La fenêtre autonome utilise NVIDIA GeForce RTX 5060 Ti, Vulkan, pilote 610.88.
La capture hors écran utilise le même adaptateur. Après correction du repli
prématuré vers le cache parent, elle contient 86 tuiles visibles, contre 2 avant.
Ces compteurs ne mesurent pas la fréquence de présentation effective.

Les tests vérifient fichier tronqué, PNG incohérent, clé et chemin invalides,
lacune NaN, repli et absence de couverture, cache persistant, purge et budgets.
Le test GPU exécuté explicitement vérifie format, tailles, budget et device
incorrects ainsi que le redimensionnement atomique.

L’observation système des tentatives réseau Windows reste non réalisée :
session non administrateur. Aucun résultat positif n’est déduit de l’absence
de client HTTP dans le code. Navigation manuelle complète non consignée.

## Ubuntu WSL

Compilation et tests du workspace réussis. Une capture hors écran utilise
D3D12 (NVIDIA GeForce RTX 5060 Ti), backend GL, Mesa 26.0.8.
La fenêtre autonome avec surface Wayland sélectionne en revanche llvmpipe
(LLVM 21.1.8), backend Vulkan, malgré les variables de sélection D3D12.
Ce rendu logiciel ne constitue pas un essai de performances GPU.

Les présentations autonome et intégrée se terminent normalement après
120 trames, avec cache initialement vide puis alimenté.
strace 6.19 observe leurs appels réseau et leurs descendants.
Aucun AF_INET ou AF_INET6 dans les quatre traces ; communications locales
AF_UNIX avec Wayland, X11 et D-Bus. Cela couvre les parcours exécutés seulement.
Le programme n’a pas été placé dans un espace réseau isolé.
Avertissements /dev/dri constatés ; aucune permission système modifiée.

### Relance du 30 décembre

Les deux présentations optimisées ont de nouveau terminé 120 trames à
l’antiméridien, une fois avec un cache vide puis avec le même cache alimenté.
Les quatre traces strace 6.19 comptent zéro opération AF_INET ou AF_INET6.
Le cache autonome passe de 164 fichiers après le premier démarrage à 229
après le second. Le cache intégré passe de 190 à 229 fichiers.
Les 3 607 empreintes du jeu `3-seed-1` concordent avant et après les essais.
Les preuves sont archivées sous [Linux hors connexion](linux/offline).

La campagne Windows du même jour conserve aussi les 3 607 empreintes du jeu
préparé entre les deux relevés. Ce contrôle couvre l’intégrité des sources.
Les parcours Windows avec observation réseau système restent à exécuter.

## Sources et preuves

Les empreintes SHA-256 des 1 182 fichiers du jeu local ont été comparées :
aucun changement après les premiers essais.
Les sources restent distinctes des caches ; les tests de purge conservent
le fichier témoin de la source.

Captures, traces brutes et données générées sont dans target/ et donc non
versionnées : globe.png, globe-linux.png, linux-integrated-network.log,
linux-integrated-warm-network.log, linux-standalone-network.log,
linux-standalone-warm-network.log, source-hashes-before.json.
Les preuves pertinentes seront figées pour le bilan final.

## Verdict provisoire

US1 partiellement vérifié. SC-001 reste non concluant tant que les essais
de navigation complets et l’observation réseau Windows ne sont pas établis.
Linux natif reste à tester.
