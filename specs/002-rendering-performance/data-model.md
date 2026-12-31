# Modèle de données

| Entité | Identité et données | Règles |
| --- | --- | --- |
| Objet source | Identifiant stable, couche, style, géométrie WGS84 en double précision, révision | Le pointage se fait sur ces données. Déplacer un objet préserve son identifiant et la sélection. |
| Secteur de rendu | Niveau et indices x/y dans le quadrillage géographique, bornes en degrés, liens parent/enfants | Adopter la même convention de longitude que S5. En bordure, inclure le halo de filtrage et les fragments traversants tout en limitant la composition à l’intérieur utile. |
| Contenu dérivé | Secteur, révision locale de contenu et de style, résolution, couverture, ressources CPU/GPU | La révision dépend des données concernées et la priorité dépend de la caméra. Une édition marque les secteurs touchés par les anciennes et nouvelles emprises, leurs marges et ancêtres. |
| État de vue | Secteurs requis, représentations disponibles, correspondance UV de repli, niveau cible | Publier un enfant prêt par quadrant. Un enfant vide validé masque aussi le parent dans ce quadrant. À l’arrêt, comparer à l’objectif de détail figé pour la vue. |
| Interaction | Numéro de geste, type, horodatage, identifiant exact et révision, image candidate | Un même témoin visuel est émis quand la représentation de l’objet et le retour du mode sont soumis. Il ne prouve l’affichage qu’après corrélation. |
| Passage | Empreintes des données et des règles, mode, configuration, événements, captures et verdicts | Un passage appartient à un profil et un mode. Réinitialiser la scène avant le passage et conserver les résultats incomplets avec leur statut. |

Un contenu passe d’en attente à prêt côté CPU, puis à prêt côté GPU ou
à vide validé. Un résultat périmé à la publication est rejeté. Une
ressource évincée retourne à l’état indisponible. Pour une édition, une
représentation antérieure peut rester en cours de remplacement mais ne
peut être réintroduite après publication de la nouvelle révision.
Les preuves d’édition indiquent la première image qui présente la
nouvelle forme sans l’ancienne.
