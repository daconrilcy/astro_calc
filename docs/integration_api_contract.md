# Contrat des jobs de calcul

Les routes HTTP restent en `/v1`. Les travaux de calcul utilisent
les enveloppes v2. Les clients doivent mettre à jour ensemble la
demande, la lecture de progression et le contrôle des droits.
Le [guide intégrateur](integration_api_guide.md) donne un parcours
complet. Les fichiers de référence sont les [schémas](../contracts/llm/),
[l'index des versions](../contracts/versions.json) et
[OpenAPI](../contracts/llm/openapi.yaml).

## Découverte

`GET /v1/services` retourne les services actifs et bêta.
`?include=planned` inclut les services planifiés, fermés à la soumission.
`GET /v1/services/{code}/contract` donne `contracts`, `schema_links`,
`example_request`, `mapping_notes` et `validation_notes`. L'exemple est
une enveloppe entière. Les identifiants de thème qu'il contient illustrent
le format. Remplacez-les par ceux de votre propre calcul exact.

| Service | État du catalogue à la migration | Contrat de `payload` |
|---|---|---|
| `natal_simplified` | Actif | `astro_simplified_natal_request_v2` |
| `natal_basic` | Actif | `astro_engine_request_v2` |
| `natal_premium` | Bêta | `astro_engine_request_v2` |
| `natal_light`, `natal_premium_plus` | Planifiés | `astro_engine_request_v2` |
| `horoscope_free_daily` | Bêta | `horoscope_daily_natal_request_v3` |
| `horoscope_basic_daily_natal_3_slots` | Bêta | `horoscope_basic_daily_natal_request_v3` |
| `horoscope_premium_daily_local_2h_slots` | Bêta | `horoscope_premium_daily_local_request_v3` |
| `horoscope_free_next_7_days_natal` | Actif | `horoscope_period_natal_request_v3` |
| `horoscope_basic_next_7_days_natal`, `horoscope_premium_next_7_days_natal` | Bêta | `horoscope_period_natal_request_v3` |

Les cinq services historiques `*_from_payload` sont dépréciés.
Leur contrat de lecture sur contenu fourni reste distinct. Les travaux
conservés de la génération antérieure gardent leur portée et leur format.
Ils ne peuvent pas servir de reprise à une soumission de calcul v2.
Les routes synchrones retirées ne font plus partie de cette interface.

Les anciens appels internes `/v1/internal/horoscope/daily/render` et
`/v1/internal/horoscope/period/render` renvoient 422 avec le code
`CONTRACT_MIGRATION_REQUIRED`. Les schémas de rédaction et de réponse
pour une période portent respectivement les identifiants
`urn:astral:llm:horoscope_period_writer_request:v3` et
`urn:astral:llm:horoscope_period_response:v3`. Une journée peut ne
retenir aucun transit. Elle garde sa date dans la chronologie lorsqu’elle
est publiée. Une absence de preuve ne justifie aucun signal inventé.

## Identité et idempotence

| En-tête | Exigence |
|---|---|
| `X-API-Key` ou `Authorization: Bearer …` | Un seul mode, avec une clé configurée et valide, y compris en développement |
| `X-Tenant-Id` | Identifiant non vide du locataire, ASCII visible sans espace ni virgule |
| `X-Window-Resume-Secret` | Secret aléatoire du demandeur, 32 à 128 caractères hexadécimaux en nombre pair |
| `Idempotency-Key` | À la soumission, 1 à 128 caractères ASCII visibles sans espace ni virgule |

Envoyer chaque en-tête une seule fois. Garder les trois premiers
identiques à chaque consultation et pour l'horoscope lié au thème.
Le secret est traité comme une chaîne sensible à la casse. Ne le
placer ni dans le JSON, ni dans l'URL, ni dans les journaux. Le
serveur garde son empreinte. Une clé d'API partagée entre plusieurs
clients exige un secret distinct par demandeur.

Une clé d'idempotence s'applique à la combinaison locataire, identité
technique et empreinte du secret. Pour une même combinaison, le rejeu
retrouve le même `run_id` tant que le job est conservé. Changer de
service, de données de naissance, d'école ou d'options avec la même
clé provoque un conflit. Une même clé utilisée par deux demandeurs
distincts ouvre deux travaux indépendants.

L'identité logique comprend `service_code`, `payload`, `user_language`
(par défaut `fr`), `audience_level` (`beginner`) et `astrologer_profile`
(objet vide). L'empreinte SHA-256 est calculée après tri récursif des
clés JSON, en préservant l'ordre des tableaux. Le serveur distingue
cette empreinte de celle du corps complet.

## Soumission

`POST /v1/jobs` reçoit le [contrat de demande](../contracts/llm/integration_job_request_v2.schema.json).
Les champs obligatoires sont `contract_version` égal à
`integration_job_request_v2`, `service_code` et `payload`. Le serveur
vérifie l'enveloppe puis le contenu selon le contrat du service.

Pour un natal, renseigner l'école dans
`payload.request.selection.astrology_profile` et la révision dans
`payload.request.selection.reference_version_id`. La précision et les
systèmes se trouvent sous `payload.request.input`. Pour un horoscope,
renseigner directement dans `payload` les mêmes `astrology_profile` et
`reference_version_id` ainsi que `chart_calculation_id` sous forme de
chaîne. Fournir le lieu de l'observateur et la domification pour le
Premium quotidien local. Le niveau de lecture ne choisit jamais l'école.

Une nouvelle soumission donne HTTP 202 avec `run_id`, `poll_url`,
`service_code` et `status` dans la [réponse v2](../contracts/llm/integration_job_response_v2.schema.json).
Un rejeu en cours peut aussi donner `progress` et `poll_after_ms`.
Un succès déjà disponible donne HTTP 200 avec le résultat. Utiliser
le suivi pour connaître l'issue de toute soumission acceptée.

## Suivi et résultat

`GET /v1/jobs/{run_id}` reçoit l'UUID du travail. Le
[statut v2](../contracts/llm/integration_job_status_v2.schema.json)
donne les dates et le délai conseillé avant nouvelle consultation.

- En `queued` ou `running`, attendre `poll_after_ms`. Un retour de
  `running` à `queued` avec `progress.cursor` et `progress.total`
  indique une continuation. Aucun résultat partiel n'est livré.
- En `completed`, lire `result.calculation`, `result.reading_status`
  et `result.reading`. Une fenêtre peut se terminer avec une lecture
  `unavailable` et une valeur nulle. Les variations restent dans le
  calcul. Le niveau `available` indique une lecture présente.
- En `failed` ou `safety_rejected`, traiter l'erreur rendue. Un travail
  annulé ou expiré ne doit pas être attendu indéfiniment. Après purge
  du résultat terminal, la consultation rend 404. La durée dépend de
  la configuration de rétention.

Une fenêtre peut expirer avant que le worker la reprenne. Tant que
le job est consultable, son propriétaire reçoit un statut `failed`
et un `error.code` qui distingue les situations suivantes.

| Code du job | Réponse du calculateur à la reprise |
|---|---|
| `WINDOW_EXPIRED` | 410, les données temporaires ont expiré et le marqueur existe encore |
| `WINDOW_NOT_FOUND` | 404, aucun état de reprise ne subsiste |
| `WINDOW_VERSION_CHANGED` | 409, le calcul engagé ne peut plus continuer avec les versions courantes |

Dans les trois cas, soumettre une nouvelle demande avec une nouvelle
clé d'idempotence. Ces codes décrivent l'issue du calcul. Le 404 de
consultation d'un job absent ou hors de portée reste distinct.

Les services de calcul annoncent `supports_mercure=false`. Aucun
sujet ni événement de succès, de progression ou d'erreur n'est publié.
La route d'audit `/v1/runs/{id}` reste fermée pour les identifiants
protégés, y compris après purge.

## Erreurs

| HTTP | Cas et conduite |
|---|---|
| 400 | Corriger l'enveloppe, le locataire, la clé d'idempotence ou le format de l'UUID |
| 401 | Corriger l'authentification ou le secret de soumission |
| 404 | Service inconnu ou indisponible, travail absent, expiré ou hors de la portée de lecture |
| 409 | `IDEMPOTENCY_CONFLICT` sur une clé déjà utilisée pour une demande différente |
| 422 | `CONTRACT_MIGRATION_REQUIRED` pour une ancienne enveloppe de calcul ou `PAYLOAD_VALIDATION_FAILED` pour un contenu invalide |
| 501 | Aucun orchestrateur disponible pour le service |
| 503 | Persistance ou dépendance indisponible. Reprendre avec la même identité et la même clé |

Une erreur de calcul constatée après acceptation apparaît dans le
statut du travail. Un thème d'une autre école ou d'un autre demandeur
entraîne un refus définitif sans génération de lecture.

## Résumé public des preuves astrologiques

Les réponses de lecture natale peuvent exposer `reading.evidence_summary`. Cette section est additive et directement affichable côté frontend.

- `reading.evidence_summary.language` reprend la langue effective de la lecture (`fr`, `en`, `es`, `de`).
- Tous les champs affichables sont localisés dans cette langue : maisons, thèmes, objets, signes, axes, aspects, qualités, phases, preuves et niveaux de score.
- Le frontend doit afficher les champs `*_label` et `evidence[].label`, pas les champs bruts de `calculation`.
- Les champs techniques (`kind_code`, `object_code`, `axis_code`, `house_number`) servent uniquement de clés stables.
- Chaque score public expose `score`, `strength_code` et `strength_label` avec l'échelle `evidence_strength_v1`.

Seuils `evidence_strength_v1` :

| Code | Condition | Exemple FR |
|------|-----------|------------|
| `very_strong` | `score >= 0.80` | Très fort |
| `strong` | `0.60 <= score < 0.80` | Fort |
| `medium` | `0.30 <= score < 0.60` | Moyen |
| `light` | `0.10 <= score < 0.30` | Faible |
| `minimal` | `0 < score < 0.10` | Très faible |
| `none` | `score == 0` | Absent |

Exemple :

```json
{
  "reading": {
    "evidence_summary": {
      "language": "fr",
      "score_scale_version": "evidence_strength_v1",
      "dominant_houses": [
        {
          "house_number": 10,
          "house_label": "Maison X - Carrière",
          "theme_code": "career",
          "theme_label": "Carrière",
          "score": 0.8587,
          "strength_code": "very_strong",
          "strength_label": "Très fort",
          "evidence": [
            { "kind_code": "placement", "label": "Soleil en maison X", "object_code": "sun", "house_number": 10 }
          ]
        }
      ]
    }
  }
}
```
