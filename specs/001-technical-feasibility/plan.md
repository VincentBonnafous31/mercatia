# Plan technique — Faisabilité S5

**Branche** `001-technical-feasibility` · **Date** 2026-12-28
**Spécification** [Validée](spec.md) · **Plan** Validé par le Product Owner le 2026-12-28.

## Résumé

Proposer trois bibliothèques et deux applications de démonstration utilisant la
même scène. Livrer d’abord les contrôles du globe hors connexion, puis les mesures
mondiales B, régionales A et en corridors C. La priorité métier reste B.

## Contexte technique

- Rust stable 1.99.1, édition 2024. Ce choix fixe la chaîne de S5, sans engagement
  de version minimale durable de la bibliothèque.
- wgpu 30.0.2, egui/egui-wgpu/eframe 0.37.0, winit 0.30.13 pour la fenêtre autonome.
  Résoudre une seule version de wgpu et conserver Cargo.lock pour les démonstrations.
- Dépendances proposées à confirmer par compilation lors de l’implémentation
  puis à verrouiller dans Cargo.lock — glam pour les vecteurs et matrices,
  earcutr pour les polygones locaux troués, rstar pour les recherches spatiales,
  image pour PNG, serde et serde_json pour les manifestes, pollster pour les
  points d’entrée synchrones. Aucun client HTTP.
- Stockage local en répertoires avec manifeste JSON, images PNG et grilles de
  hauteurs binaires documentées dans [le contrat](contracts/interfaces.md).
- Windows et Linux. Windows RTX 5060 Ti pour la référence chronométrée. Ubuntu
  WSL2 sert de contrôle complémentaire. Linux natif demeure un essai à réaliser.
- Cibles reprises intégralement de la spécification — 1 million de sommets source
  par scénario, 60 images/s, P95 de trame ≤ 20 ms, latence P95 ≤ 100 ms,
  retour au détail en ≤ 1 s et sélection locale à ≤ 10 cm.
- Bibliothèque réutilisable et démonstrateurs de bureau. Carte 2D complète et
  calcul orbital hors S5.

## Vérification de la constitution

Revue avant recherche et après conception. Les engagements ci-dessous sont
couverts par le plan. Leur réalisation reste à vérifier par tests.

| Principe | Disposition et preuve prévue |
| --- | --- |
| I, indépendance | Trois crates avec dépendances orientées. Compiler core seul puis wgpu seul. Démonstration winit sans egui. |
| II, moteur commun | Une scène CPU et une préparation de rendu pour les deux applications. Aucune dépendance du cœur au GPU. |
| III, précision | Coordonnées terrestres f64, origines locales et tests indépendants. Drapage et sélection partagent la définition du terrain. |
| IV, sûreté | Lints deny hérités par tous les paquets. Aucune exception unsafe planifiée. Erreurs typées pour les ressources invalides. |
| V, performance | Résidence des ressources graphiques, travail borné par image, budgets et mesure des présentations réelles. |
| VI, simplicité | Arborescence locale S5, sans plugins dynamiques ni formats supplémentaires avant besoin validé. |
| Distribution | Aucun réseau à l’exécution. Jeux locaux versionnés et séparés du cache purgeable. Licences des ressources consignées. |
| Gouvernance | Spécification et plan validés le 2026-12-28. Consigner les choix approuvés dans les ADR avant leur réalisation. |

Aucune dérogation identifiée. Aucun contrôle technique n’est déclaré réussi par
la seule présence de cette table.

## Structure du projet

### Documentation de la fonctionnalité

```text
specs/001-technical-feasibility/
  spec.md
  plan.md
  research.md
  data-model.md
  contracts/interfaces.md
  quickstart.md
  checklists/requirements.md
```

Le découpage validé au regard de ce plan figure dans [tasks.md](tasks.md).

### Sources proposées

```text
Cargo.toml
Cargo.lock
rust-toolchain.toml
crates/
  mercatia-core/        # géodésie, scène, tuiles, caméra, sélection
  mercatia-wgpu/        # shaders, ressources, rendu et texture de sortie
  mercatia-egui/        # widget, entrées et présentation de la texture
examples/
  standalone/          # paquet mercatia-standalone, fenêtre winit
  integrated/          # paquet mercatia-demo, fenêtre eframe et parcours S5
fixtures/
  s5/                  # petits jeux de contrôle et manifeste du générateur
```

Les deux exemples sont des exécutables du workspace. Le générateur et l’export
des mesures appartiennent au démonstrateur S5. Le cœur ne dépend d’aucun exemple.

## Conception proposée

### Géométrie, précision et rendu

WGS84 ellipsoïdal, altitudes au-dessus de l’ellipsoïde et calculs CPU en f64.
Les tuiles possèdent une origine cartésienne ECEF en f64. Soustraire cette origine
et la position de caméra en f64 avant conversion des petites coordonnées en f32.
Mesurer l’erreur après projection sur les repères indépendants.

Organiser le globe en tuiles géographiques subdivisibles. Sélectionner le détail
par erreur projetée et budget, avec hystérésis pour limiter les oscillations.
Construire des bords communs et des jupes de terrain pour masquer les fissures.
Le terrain grossier de repli couvre le globe, avec plusieurs niveaux sur les
zones de contrôle. Les tuiles de précision sont synthétiques à surface analytique.

Découper les grandes géométries dans les repères locaux des tuiles avant
triangulation. earcutr sert aux polygones locaux avec trous, avec contrôle d’aire
et de validité. Subdiviser les segments drapés selon l’écart projeté au terrain,
en conservant les identifiants source. Un simple passage de sommets au terrain
ne suffit pas au drapage d’un triangle sur une crête.

Éviter un appel de rendu par objet. Regrouper les tampons par tuile, couche et
matériau. Mettre à jour uniquement les portions affectées par un changement.
Préparer la géométrie sur des travailleurs CPU et limiter les transferts par image.

Le rendu écrit dans une texture couleur avec une profondeur propre au moteur.
L’adaptateur egui et l’exemple autonome présentent cette texture. Aucun calcul
3D ne dépend du Painter. Réutiliser le device et la queue de l’hôte intégré.
Après redimensionnement, invalider proprement les cibles et les générations de vue.

### Sélection

Le cœur conserve la géométrie exacte, indépendante des simplifications visuelles.
Indexer les bornes par tuile et par objet, puis effectuer le test géométrique
sur les seuls candidats. Intersecter le rayon de caméra en f64 avec le terrain
de calcul disponible. Rejeter les faces cachées et les parties occultées.
Les trous, bords et priorités suivent US2 et les cas limites de la spécification.

Lorsqu’une approximation de rendu diverge trop du terrain de calcul, raffiner
localement les zones pointables. Ne jamais valider le critère de sélection avec
une géométrie située visuellement ailleurs. Associer vue, scène et résultat à
une génération pour écarter un retour asynchrone devenu obsolète.

### Tuiles et caches

Lire les sources préparées en lecture seule. Enregistrer les entrées dérivées
dans un répertoire de cache distinct. La clé inclut l’identifiant/version de
source, le niveau, la position et la nature de la tuile. Définir les budgets CPU,
GPU et disque et l’éviction LRU des seules entrées purgeables.

États de chargement explicites, travaux bornés et annulables lors d’un changement
de vue. Replier sur la meilleure tuile locale disponible. Une absence de relief
produit un état de couverture manquante, jamais une altitude prétendument mesurée.

### Mesures et étapes de validation

1. Vérifier les références géodésiques, le jeu local, la sélection et les limites
   géographiques avant le million de sommets.
2. Exécuter les deux présentations sur les mêmes contrôles et mêmes dimensions.
3. Générer séparément B, A et C avec graine fixe et manifeste de comptage.
4. Capturer les neuf passages par configuration, en donnant B en premier dans
   le bilan et en détaillant ses quatre tranches.
5. Conserver les événements d’entrée, la première trame contenant leur effet,
   les générations de vue, les compteurs d’objets et les relevés mémoire.

Sous Windows, corréler les trames de l’application avec une trace de présentation
système, par exemple PresentMon. Le temps de boucle et l’appel à present ne
prouvent pas l’affichage. Si la trace ne permet pas de retrouver la présentation
du retour visuel, SC-005 ou SC-006 reste non mesuré, donc non concluant.
Sous Linux, choisir le même niveau de preuve en fonction du système de présentation
disponible et signaler toute limite. Pour la mémoire, distinguer allocations
suivies par Mercatia et mémoire réellement résidente, si cette dernière est accessible.

## Ordre de réalisation et risques

Ce sont des jalons de conception. Les tâches détaillées figurent dans [tasks.md](tasks.md).

- Contrats, jeux indépendants et instrumentation avant essais de performance.
- Globe local, terrain et drapage, puis sélection et deux présentations.
- Résidence des géométries et niveaux de détail, puis génération B/A/C.
- Campagne Windows et Linux, bilan par critère et rétrospective.

Le drapage troué sur relief, l’accord sélection/rendu et la mesure d’affichage
réelle sont les principaux risques. Un dépassement de budget doit être mesuré et
rapporté. Toute réduction du périmètre revient au Product Owner.

## Suivi de la complexité

Les trois bibliothèques matérialisent les frontières déjà validées. Les exemples
ne sont pas des couches réutilisables supplémentaires. Aucun écart constitutionnel
ne nécessite de dérogation. Les décisions proposées dans ce plan seront consignées
dans les ADR correspondants après arbitrage.
