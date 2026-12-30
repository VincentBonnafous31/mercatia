# Rétrospective Spec Kit — faisabilité S5

## Contexte et résultat

Fonctionnalité `001-technical-feasibility`, du 28 au 30 décembre 2026.
Spec Kit structure la spécification, le plan, les tâches et la revue.
Le prototype associe Rust 1.99.1, wgpu 30.0.2 et egui 0.37 sur Windows
et Ubuntu WSL2. La difficulté principale a été de conserver des géométries
pointables et un rendu exploitable à grande échelle, puis d’instrumenter
séparément la présentation effective sur chaque plateforme.
Les verdicts et limites figurent dans [le bilan S5](results/summary.md).

## Échanges et ambiguïtés

Le Product Owner a validé la spécification, puis le plan technique. Le
protocole approuvé a précisé la priorité de B, les effectifs et les
répétitions avant l’implémentation. Le nombre total de cycles de discussion
est non mesuré. L’autorisation d’élévation ETW a nécessité un échange
supplémentaire en cours d’exécution.

La distinction entre une soumission de rendu et une image réellement
présentée était explicite dans le plan. Les essais ont montré qu’un outil
qui fournit les heures d’affichage peut encore omettre les compteurs
de perte nécessaires à la qualification. Sous WSLg, le mode de fenêtre
et la résolution négociée ont également limité le protocole.

## Écarts et corrections

Les contrôles US2 ont conduit à borner la longueur des arêtes drapées, à
appliquer un dégagement local sur le terrain et à corriger la priorité
entre couches. Les preuves GPU ont ensuite été conservées avec les tests
de non-régression. [Détail US2](results/us2.md).

Pour US3, le budget de préparation distingue le mouvement et l’arrêt.
La campagne journalise les identifiants CPU, les retours visuels candidats
et les limites de mesure. Le rapport traite chaque répétition séparément.
La qualification de la capture dépend de l’accès au collecteur et du
raccord univoque aux horodatages applicatifs. [Détail présentation](results/presentation.md).

## Temps et pratique à retenir

La durée humaine active et l’attente de validation sont non mesurées.
Les campagnes Windows initiale et qualifiée ont pris chacune environ
16 minutes du chargement à la clôture du dernier relevé. Les durées de
phase sont conservées dans les rapports de campagne.

Conserver les profils à graine et les tests déterministes écrits avant
l’implémentation. Pour la prochaine campagne instrumentée, exécuter un
parcours court de qualification au moment du plan technique. Observer
le nombre de passages intégralement corrélés et le temps avant la
première preuve de présentation exploitable.
