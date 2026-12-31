# Qualification du raccord PresentMon

Le rejeu court de B utilise la RTX 5060 Ti et l’exécutable de la campagne
complète. Les trois compteurs de perte ETW sont à zéro. Le convertisseur
associe les 5 112 trames de navigation et d’arrêt, dont 539 affichées et
4 573 abandonnées. Les dix repères QPC donnent une incertitude maximale
de 52 µs.

Le premier passage d’analyse utilisait la fin du traitement applicatif
comme borne inférieure. Certaines lignes PresentMon précèdent ce marqueur
et se situent dans le passage de la boucle d’interface qui les produit.
Le convertisseur utilise les débuts de deux passages successifs comme
bornes. Il exige une seule ligne par trame et un appariement continu sur
la période mesurée. La qualification a été rejouée sur la capture brute
conservée ici avec le journal applicatif.
