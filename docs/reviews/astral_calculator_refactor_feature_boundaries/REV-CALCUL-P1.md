Avancée — Les responsabilités de P1 sont identifiées.
Blocage — Aucun.
Décision — Le relecteur indépendant a validé les frontières et les budgets.

# Revue P1 · Frontières du calculateur

Statut: closed

**CLEAN** sur `ec7c3e22f9cb527469cfbfb5b4a1db7ef3bcc064`. Aucun finding ouvert.

Base `e87f97a`. [Revue générale](../astral_calculator_refactor/REV-CALCUL-P1.md).

| Tâche | Fichiers de production | Frontière |
|---|---:|---|
| T1 | 12 sur 12 après avis indépendant | L’importeur construit la transaction. Les commandes PowerShell pilotent les lecteurs. Le test simplifié passe par l’exécuteur commun. |
| T2 | 6 sur 6 | Le catalogue et le delta alimentent la projection. Le constructeur transmet la langue. Le type et le schéma portent l’intensité facultative. |
| T3 | 3 sur 3 | L’infrastructure interroge les références. HTTP traduit l’état de disponibilité. |
| T4 | 3 sur 3 | La requête et le modèle correspondent au schéma. La CLI résout le code et son identifiant. |

Avant la première correction, le relecteur a approuvé le passage de cinq à
neuf fichiers de production pour P1-R02. Les scripts de gestion des profils
natals, des modèles par produit, du catalogue fournisseur et des services
d’intégration pouvaient tous sélectionner une autre base. Les quatre utilisent
maintenant l’identifiant du conteneur validé pendant la commande d’exploitation.

Avant la deuxième correction, le relecteur a approuvé deux fichiers de plus
pour P1-R02. Les helpers PowerShell des recettes simplifiée et horoscope
réutilisent désormais cette cible pour les écritures et les restaurations.

Avant la quatrième correction, le relecteur a approuvé le douzième fichier,
`docker-compose.yml`, pour le port interne et le contrôle de santé de PostgreSQL.
Le port hôte, le réseau applicatif et les volumes du projet restent inchangés.
