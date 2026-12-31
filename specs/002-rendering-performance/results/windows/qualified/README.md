# Campagne Windows avec capture de présentation

La campagne est lancée depuis la racine du dépôt avec
[`compare-rendering.ps1`](../../../../../fixtures/s5/compare-rendering.ps1).
Le [rejeu court de qualification](../calibration) utilise le même
exécutable. La [configuration](comparison.json) enregistre les empreintes
du binaire et du manifeste des données ainsi que la fréquence déclarée
pour chaque carte graphique. Les [empreintes des recettes](recipe-sha256.json)
correspondent aux profils copiés dans le dossier du témoin S5.

Chaque mode ouvre une session ETW dédiée. Le rapport du mode conserve
les verdicts par passage. Les mesures de cadence portent sur les 60 s de
navigation et les latences visibles incluent la marge d’incertitude de
l’horloge corrélée. Les rapports distinguent le délai de soumission de
celui de la première image effectivement affichée.

Le [comparatif consolidé](comparison-results.json) couvre les 36 passages
mesurés. Chaque session ETW indique zéro perte. Les rapports et compteurs
sont conservés pour le [témoin S5](s5), la [géométrie](geometry), les
[textures](textures) et l’[hybride](hybrid).

Les [empreintes des preuves brutes](raw-artifacts-sha256.json) couvrent
les CSV PresentMon, les journaux applicatifs et les correspondances par
trame sous `target/002-qualified-95da693fbaca4f4bb9a160d1fd07b7ed`.
La copie de la capture hybride a échoué lorsque le fichier était encore
ouvert. Le CSV d’origine a été copié après fermeture du processus, puis
les neuf passages ont été corrélés et le rapport a été généré à partir
du même rejeu.
