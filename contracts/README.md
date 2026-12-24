# Contrats publics Astral

Choisissez la passerelle pour une lecture dans la réponse HTTP, ou les
jobs pour suivre un traitement asynchrone. Les deux parcours demandent
une école astrologique explicite, `traditional` ou `modern`, et la version
de référence publiée. Gardez le même parcours et le même demandeur pour
créer un thème puis demander son horoscope.

| Service | Depuis l'hôte | Depuis le réseau Compose |
|---|---|---|
| Passerelle | `localhost:8082` | `astral_gateway:8082` |
| Calculateur | `localhost:8080` | `astral_calculator_http:8080` |
| Intégrations | `localhost:8081` | `astral_llm_api:8081` |

## Passerelle

Les chemins restent en `/v2`. Les demandes de lecture passent en version
3. Fournissez `Idempotency-Key` et `X-Window-Resume-Secret` à chaque appel.
Utilisez une clé distincte pour chaque opération et un secret aléatoire
de 32 à 128 chiffres hexadécimaux, en nombre pair, propre au demandeur.

- `POST /v2/natal/{full|simplified}/{free|basic|premium}` reçoit
  `natal_reading_request_v3`. Ajoutez `/inspect` pour l'inspection.
- `POST /v2/horoscope/{daily|period}/{free|basic|premium}` reçoit le
  contrat v3 du service. La [liste des contrats](../docs/integration_api_contract.md)
  précise le choix par niveau.
- Après un 202 de calcul, renvoyez la même demande avec les deux
  en-têtes d'origine et `X-Window-Resume: true`. Une fenêtre terminée
  conserve ses variations et indique si la lecture est disponible.

## Calculateur technique

Utilisez `POST /v1/internal/calculations/` suivi de `natal`,
`natal/simplified`, `horoscope/daily-natal` ou `horoscope/period/natal`.
Les quatre opérations acceptent les enveloppes v2. Les mêmes opérations
sont disponibles sous `/v1/calculations/`. Pour obtenir uniquement les
faits, utilisez `POST /v1/internal/calculations/natal/facts` avec les
droits du calculateur. Un 202 contient la progression sans fait partiel.
Le calcul complet conserve les sous-contrats de projection compatibles.

Consultez [OpenAPI calculateur](calculator/openapi.yaml), les
[exemples](integration/examples/) et les [versions actives](versions.json).
Le calculateur et l'API d'intégration exposent `GET /v1/contracts`,
`GET /v1/schemas/{version}` et `GET /openapi.yaml`. Vérifiez la
disponibilité via `GET /health/ready`.

## Traitements asynchrones

Les chemins de découverte, de soumission et de suivi restent en `/v1`.
Les services de calcul utilisent les enveloppes `integration_job_*_v2`.
Lisez le [guide intégrateur](../docs/integration_api_guide.md) pour
exécuter un exemple et le [contrat des jobs](../docs/integration_api_contract.md)
pour les droits, états, reprises et erreurs. Les résultats protégés
se consultent sur `GET /v1/jobs/{run_id}` avec les mêmes droits.
Aucune notification Mercure n'est émise pour ces travaux.

Voir aussi [OpenAPI intégration](llm/openapi.yaml), le [format d'erreur](common/error_response_v1.schema.json)
et le [guide de démarrage](../docs/GUIDE_DEBUTANT_DOCKER.md).
