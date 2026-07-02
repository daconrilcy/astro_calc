# REV-BASIC-STANDARD-THREE-DOMINANT-HOUSES-2026-07-02

Statut: closed

## Perimetre

- Seed DB `astral_llm_projection_profiles` pour `llm_projection_natal_v1` / `standard`.
- Projection LLM natal basic via le mapping gateway existant `ProductTier::Basic -> standard`.
- Golden et regression de contrat calculateur.

## Findings

Aucun finding ouvert.

## Cycle de review

- Cycle 1: finding ferme sur la regression payload initiale, qui verifiait seulement trois entrees avec un ordre opaque.
- Correction: regression remplacee par un assert de trois maisons scorees, ordre descendant et presence d'une maison sous l'ancien seuil fort.
- Cycle 2: documentation de verification alignee sur la regression calculateur et la regression projection.

## Verification adversariale

- Le changement reste DB-backed: aucune constante Rust de limite de maisons n'est ajoutee.
- Le contrat JSON public ne change pas: seule la cardinalite effective de `dominant_themes.houses` augmente dans une liste deja existante.
- La projection expose jusqu'a 3 maisons scorees; elle ne fabrique pas de maison sans entree dans `chart_emphasis.dominant_houses`.
- Le mapping gateway basic reste `standard`, donc le comportement cible passe par le profil de projection existant.
