# astral_calculator

Le calculateur produit les faits astrologiques et les projections
natales, simplifiées et d’horoscope. Les calculs communs sont dans
`astrology/`, les règles et les types dans `domain/`, les services dans
`application/` et `features/`, les accès PostgreSQL dans `infra/db/`.

## Calcul natal en ligne de commande

Depuis la racine du dépôt, utiliser une base initialisée selon le
[guide Docker](../docs/GUIDE_DEBUTANT_DOCKER.md). Régler `DATABASE_URL`
sur cette base et `ASTRAL_EPHEMERIS_PATH` sur le répertoire des
fichiers Swiss. Choisir explicitement l’école publiée, `traditional`
ou `modern`. Les profils de lecture ne déterminent pas cette école.

Exemple PowerShell pour une heure exacte à Paris

```powershell
$env:ASTRAL_EPHEMERIS_PATH = (Resolve-Path .\ephe\se-2026a).Path
$env:ASTRAL_ASTROLOGY_PROFILE = 'traditional'
$env:ASTRAL_BIRTH_DATE = '1990-01-02'
$env:ASTRAL_BIRTH_TIME = '03:04:05'
$env:ASTRAL_BIRTH_TIMEZONE = 'Europe/Paris'
$env:ASTRAL_TIME_PRECISION = 'exact'
$env:ASTRAL_LATITUDE_DEG = '48.8566'
$env:ASTRAL_LONGITUDE_DEG = '2.3522'
$env:ASTRAL_HOUSE_SYSTEM = 'placidus'
$env:ASTRAL_PROJECTION_LEVEL = 'rich'
$env:ASTRAL_OUTPUT_LANGUAGE = 'fr'
cargo run --locked -p astral_calculator --features swisseph-engine -- --engine
cargo run --locked -p astral_calculator --features swisseph-engine -- --facts
```

`--engine` produit l’enveloppe `astro_engine_response_v2` avec les faits,
l’audit et la projection. `--facts` donne les mêmes faits indépendamment
de la projection éditoriale. Ajouter `--file` pour écrire la sortie dans
un fichier. Une erreur est signalée sur la sortie d’erreur et par un
code de retour non nul. Consulter les [contrats](../contracts/README.md)
et le [guide d’intégration](../docs/integration_api_guide.md) pour les
heures incertaines, les réponses de progression et les reprises.

## Vérification

```powershell
cargo test --locked -p astral_calculator --features "swisseph-engine,test-utils" --test swisseph_smoke_tests --test calculation_ephemeris_tests -- --test-threads=1
```

Les contrôles de sources utilisent une copie de recette des fichiers
d’éphémérides. Un fichier requis absent rend le calcul indisponible.
Swiss Ephemeris est distribue en double licence AGPL ou licence professionnelle
Swiss Ephemeris. Verifier la licence avant toute distribution ou mise en service
publique.
