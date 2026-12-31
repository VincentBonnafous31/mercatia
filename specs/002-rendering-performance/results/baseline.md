# Mise en place du témoin S5

Le mode `s5` est le mode historique et reste celui utilisé par défaut.
Les trois autres valeurs prévues sont refusées avant le démarrage tant
que leurs chemins de rendu sont indisponibles. Le manifeste et le rapport
identifient le mode. Les anciens manifestes sans ce champ se lisent
comme des campagnes S5.

Le journal associe à chaque geste la révision de l’objet effectivement
pointé, si cet objet existe. Chaque trame peut indiquer les compteurs
cumulés de travaux de préparation envoyés, reçus et écartés, ainsi que le
temps passé dans le travailleur pour les résultats reçus. Une trame
antérieure à ces mesures ne fournit pas ces compteurs.

## Relecture des archives Windows

Le rapport enrichi relit les neuf passages
[qualifiés de S5](../../001-technical-feasibility/results/windows/qualified/README.md).
Il retrouve les 810 identifiants attendus. Les retours visibles à temps
sont comptés sur la base de l’identité correcte et du délai majoré de
l’incertitude de la capture. Un retour absent ou trop tardif ne compte
pas dans les succès.

| Profil | Survols à temps sur 60, par passage | Clics à temps sur 30, par passage |
| --- | --- | --- |
| B | 18 · 17 · 18 | 9 · 9 · 9 |
| A | 60 · 60 · 60 | 30 · 30 · 30 |
| C | 31 · 28 · 29 | 12 · 13 · 11 |

Cette relecture utilise les images déjà corrélées de S5 et conserve
leur définition du témoin visuel. Le test court local en mode debug a
produit les champs de préparation sur 1 291 trames et les révisions pour
ses 9 gestes. Le rejeu court optimisé sur la RTX 5060 Ti a reçu trois
résultats du travailleur, dont deux écartés. Le temps cumulé de préparation
était de 13,81 s, toutes phases confondues. Ces deux contrôles vérifient
la production des journaux. Ils écourtent le parcours, ne capturent pas
la présentation système et ne permettent pas de verdict comparatif.

## Contrôles

- Formatage, Clippy strict et tests du workspace réussis sous Windows
  et Ubuntu WSL2. Les deux tests GPU de validation wgpu ont aussi été
  exécutés explicitement sous Windows.
- Les [vues témoins](../../../fixtures/s5/rendering-witnesses.md) sont
  identifiées dans les recettes de référence. Leurs captures et les
  contrôles propres aux trois variantes restent à produire.
