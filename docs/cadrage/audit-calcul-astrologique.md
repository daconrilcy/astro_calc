Avancée — Les positions planétaires sont précises sur les dates contrôlées. L’audit a aussi trouvé des erreurs qui changent le thème ou empêchent de le recevoir.
Blocage — Le résultat complet ne satisfait pas encore le niveau d’exactitude demandé. Des erreurs touchent les horoscopes et certaines lectures natales.
Décision — Conserver le noyau Swiss Ephemeris. Corriger le calcul des faits et leur restitution avant de présenter le moteur comme une référence professionnelle.

# Scope

## Audit du calcul astrologique · 24 décembre 2026

**Verdict sur la révision `eb61f8642925164354934d40ecb8a09682aeb30d` de `main`** — Les positions du Soleil, de la Lune et des huit autres corps sont précises sur l’échantillon. Le principal risque se situe entre cette position et ce que lit la personne. Par exemple, le 21 mars 1950, l’API annonce que Vénus s’éloigne de l’opposition à Pluton alors qu’elle s’en rapproche.

| Question | Résultat observé | Conséquence |
|---|---|---|
| Les coordonnées célestes sont-elles justes ? | 30 positions comparées au JPL, écart maximal de 0,2592″ en longitude et 0,2178″ en latitude | Bon résultat sur trois instants, à étendre avant toute garantie générale |
| Un thème exploitable revient-il toujours ? | 24 réponses HTTP 200 et 8 erreurs 503 sur 32 demandes valides | Des calculs réussis en base restent indisponibles pour le client |
| Les relations entre corps sont-elles correctement qualifiées ? | 16 inversions sur 93 aspects planète–planète hors seuil d’exactitude | La phase affichée peut être fausse, y compris dans la lecture finale |
| Les maisons et leurs maîtres sont-ils fiables ? | 18 signes de maîtrise différents du signe de la cuspide sur 96 maisons dominantes | Le maître annoncé peut changer |
| L’horoscope décrit-il le bon ciel ? | 5 signes lunaires erronés sur 7 jours, 3 maisons natales erronées sur 3 créneaux, 2 erreurs 500 en Premium local | Suspendre la qualification de ces résultats |
| Peut-on reconstituer le thème depuis la réponse ? | Pour Paris en 2000, 22 aspects en base, 2 signaux d’aspect dans la réponse experte, aucune liste des 12 cuspides | Une sélection interprétative ne suffit pas pour contrôler le thème |

**Cadre retenu.** Le périmètre est celui du calculateur du dépôt, en astrologie occidentale tropicale géocentrique. La domification varie selon la demande. Les orbes, maîtrises et pondérations dépendent de l’école. L’audit distingue les mesures astronomiques, les règles du catalogue et les conventions proposées. Il ne valide ni une efficacité prédictive ni une interprétation personnelle. Les résultats décrivent des cas choisis pour révéler les défauts, sans estimation d’un taux de panne en clientèle.

**Couverture.** Code Rust, référentiels, persistance, réutilisation, CLI, routes de calcul Axum, schémas, thème complet et simplifié, horoscopes quotidiens et sur sept jours. Le routeur a été appelé en mémoire, avec son vrai service de calcul, ses contrôles de schéma et PostgreSQL, sans ouvrir de serveur HTTP. L’authentification était désactivée pour ces appels de recette. Pas de test réseau, de déploiement, de charge, de lecture générée par un modèle de langage ou de validation de l’interface d’un client. Aucun changement de code ou de référentiel produit.

## Mesures et méthode

Les huit instants ci-dessous ont chacun été calculés en Placidus, signes entiers (`whole_sign`), maisons égales (`equal`) et Porphyre (`porphyry`). Heures UTC, longitudes positives vers l’est. La dernière colonne indique le résultat HTTP pour les quatre systèmes. Chaque demande utilise `time_precision=exact`, `projection.level=expert`, `language_code=fr`.

| Cas | Date et heure UTC | Latitude | Longitude | HTTP |
|---|---|---:|---:|---|
| A · Paris | 1990-06-15 12:00:00 | 48,8566 | 2,3522 | 4 × 200 |
| B · Paris | 2000-01-01 12:00:00 | 48,8566 | 2,3522 | 4 × 200 |
| C · Dallas | 2024-04-08 18:00:00 | 32,7767 | −96,7970 | 4 × 503 |
| D · Sydney | 1985-12-31 23:59:59 | −33,8688 | 151,2093 | 4 × 200 |
| E · Équateur et méridien origine | 2024-02-29 00:00:00 | 0 | 0 | 4 × 503 |
| F · Reykjavik | 1975-09-10 03:12:34 | 64,1466 | −21,9426 | 4 × 200 |
| G · Buenos Aires | 1950-03-21 02:37:00 | −34,6037 | −58,3816 | 4 × 200 |
| H · Katmandou | 2010-10-10 10:10:10 | 27,7172 | 85,3240 | 4 × 200 |

**Référence astronomique externe.** Les positions persistées de A, B et C en Placidus ont été comparées à [JPL Horizons, grandeur 31](https://ssd.jpl.nasa.gov/horizons/manual.html), coordonnées écliptiques apparentes de date au géocentre. L’[API du JPL](https://ssd-api.jpl.nasa.gov/doc/horizons.html) a reçu uniquement les identifiants des corps et des dates de test. Utiliser `EPHEM_TYPE=OBSERVER`, `CENTER=500@399`, `TIME_TYPE=UT`, `QUANTITIES=31`, `EXTRA_PREC=YES`, `CSV_FORMAT=YES`, `TLIST=2448058.0,2451545.0,2460409.25`, cibles 10, 301, 199, 299, 499, 599, 699, 799, 899 et 999. Comparer la distance circulaire en longitude et la différence absolue en latitude, en degrés multipliés par 3 600. Ces maxima sont calculés sur les valeurs publiées par Horizons et les nombres arrondis stockés par le moteur.

| Repère | Moteur | JPL | Écart |
|---|---:|---:|---:|
| Soleil, longitude A | 84,1296° | 84,1295425° | 0,2070″ |
| Lune, longitude B | 223,3238° | 223,3237860° | 0,0504″ |
| Jupiter, longitude C | 49,0426° | 49,0425280° | 0,2592″ |
| Pluton, latitude B | 10,8552° | 10,8552605° | 0,2178″ |

**Contrôle de l’intégration Swiss Ephemeris.** La liaison Python installée (moteur 2.10.03) et les mêmes fichiers locaux donnent les écarts maximaux ci-dessous, à jour julien identique. Ce contrôle vérifie la chaîne Rust et les arrondis. Il partage la même famille de calculs et de données. Le JPL apporte la comparaison externe des coordonnées planétaires. Le temps sidéral et l’obliquité restent communs au contrôle géométrique ci-dessous.

| Donnée persistée sur les 32 thèmes | Nombre | Écart maximal absolu |
|---|---:|---:|
| Longitude des corps | 320 | 0,177″ |
| Latitude écliptique | 320 | 0,179″ |
| Vitesse en longitude | 320 | 0,177″/jour |
| Hauteur topocentrique géométrique | 320 | 0,180″ |
| ASC, DSC, MC et FC | 128 | 0,178″ |
| Cuspides | 384 | 0,180″ |

**Vérification géométrique distincte.** J’ai aussi recalculé les 384 cuspides sans appeler la fonction de maisons. À partir du temps sidéral local et de l’obliquité vraie fournis par Swiss, j’ai retrouvé le méridien et l’intersection orientale avec l’horizon, résolu numériquement les tiers de semi-arcs pour Placidus, divisé les quadrants écliptiques en trois pour Porphyre et appliqué les pas de 30° depuis l’ASC ou le début de son signe. Les [définitions des systèmes de maisons](https://www.astro.com/swisseph/swisseph.htm) décrivent ces conventions. Sur 96 cuspides par méthode, les écarts maximaux au stockage sont de 0,178″ en Placidus, 0,180″ en Porphyre, 0,178″ en maisons égales et 0″ en signes entiers. Ce contrôle isole la géométrie des maisons. Il ne valide pas à lui seul l’échelle de temps.

Les quatre domifications répètent les mêmes positions planétaires pour un même instant. Les mesures portent sur **80 positions planétaires distinctes**. Sur les 32 calculs persistés, aucune divergence de signe ou d’affectation des dix corps aux maisons avec la convention des arcs écliptiques [début, fin[. Les cas de frontière testés séparément sont décrits plus bas. Les 852 aspects stockés correspondent aux paires obtenues avec les cinq orbes par défaut et l’exclusion des deux oppositions structurelles. Cela vérifie la détection selon cette règle, indépendamment de la phase et de la pertinence des orbes.

**Autres contrôles positifs.** Les 32 distinctions jour/nuit concordent avec le signe de la hauteur solaire. Les huit instants couvrent cinq des huit phases lunaires du catalogue. Angle Lune moins Soleil et secteur concordent dans les 32 thèmes. Les 92 dignités essentielles restituées correspondent aux 38 règles de signe livrées pour les sept corps classiques (12 domiciles, 12 exils, 7 exaltations, 7 chutes). Les 320 évaluations de dignité accidentelle concernent bien les corps mobiles. Leurs poids interprétatifs restent à justifier. Les 256 mouvements directs et 64 rétrogrades suivent le signe de la vitesse. À Paris le 1er avril 2024 à 21 h 14 min 30 s, 22 h 14 min 30 s et 23 h 14 min 30 s UTC, Mercure passe correctement de direct à stationnaire puis rétrograde avec la politique actuelle.

# Architecture Snapshot

Dans `C:\dev\astral\astral_calculation`, le workspace Cargo compte 11 membres. Les chemins abrégés du rapport partent de [astral_calculator/src](../../astral_calculator/src/), sauf mention explicite. L’inventaire porte sur 166 fichiers Rust du calculateur (24 759 lignes) et 10 du serveur (1 271 lignes). Les tests se trouvent dans [tests](../../tests/).

| Responsabilité | Emplacement et flux |
|---|---|
| Entrées | `main.rs`, `bootstrap/`, `engine/resolve.rs` et [routes HTTP](../../astral_calculator_http/src/routes.rs) résolvent le lieu, l’heure, les systèmes et les contrats |
| Données et calcul | `domain/` définit les faits. `astrology/` traite les éphémérides, les angles, les maisons, les vitesses, les aspects et les transits |
| Orchestration | `application/` définit les interfaces de stockage et les calculs temporaires. `features/{natal,simplified,horoscope}/` construit les produits. `runtime/` relie les dépendances |
| Persistance | `infra/db/` lit PostgreSQL, stocke les faits et les résultats. `json_db/` à la racine alimente le référentiel |
| Restitution | `features/natal/payload/` sélectionne les signaux. `engine/projection/` les transforme en données de lecture. `astral_contracts`, `astral_time_window` et `contracts/calculator/` portent les contrats et fenêtres temporelles |

Comparaison avec l’audit local antérieur `.audit/audit-1782068030.md`, qui décrivait 167 fichiers et 23 779 lignes dans le calculateur. Les qualificatifs portent sur les axes techniques, indépendamment de l’exactitude du produit.

| Axe | État et évolution | Preuve |
|---|---|---|
| Test placement | `clean`, stable | 0 fichier de production avec module de tests inline, 0 fonction `#[test]` inline sur les deux composants |
| Façades | `problematic`, recul | `features/horoscope/builders.rs` regroupe de nouveau préparation du quotidien et des périodes sur 544 lignes. Les demandes locales y sont construites puis ignorées en aval |
| Répartition des responsabilités | `improved but incomplete`, stable | Le chemin simplifié recalcule les positions et le jour julien hors de `astrology/`. Les deux chemins divergent aux frontières |
| Dépendances | `clean`, stable sur les couches vérifiées | Aucun import de l’infrastructure, du moteur ou des produits par `domain/` ou `astrology/` relevé. Tests de gouvernance réussis |
| Erreurs typées | `improved but incomplete` | Le noyau conserve `RuntimeError`. L’examen élargi à HTTP révèle un code unique pour des erreurs distinctes. Pas de régression historique démontrée sur HTTP |
| Surface publique | `improved but incomplete`, stable sur la bibliothèque | Neuf alias obsolètes dans `lib.rs`. Le schéma d’entrée accepte plus de types que le moteur natal |

# Key Findings

Les constats **BLOQUANT** correspondent à un résultat erroné, impossible à obtenir ou impossible à contrôler au niveau demandé. Les constats **IMPORTANT** précisent des risques de reproductibilité ou des conventions à rendre explicites.

## [High] 1 · BLOQUANT — Huit thèmes calculés ne parviennent pas au client

Les cas C et E passent en état `completed` dans PostgreSQL. L’API répond pourtant 503 `REFERENCE_DATA_MISSING` pour les quatre domifications. Le cas C échoue aussi en `compact`, `standard` et `rich`. Le contrôle `/health/ready` renvoie 200.

Une conjonction sélectionnée apporte `amplifying` comme modificateur d’intensité. [La projection](../../astral_calculator/src/engine/projection/dynamics.rs#L129) le cherche comme tonalité lorsque `primary_valence` manque. Le [catalogue](../../json_db/astral_projection_label_definitions.json#L52) n’a pas ce libellé dans la famille `valence`. La base identifie explicitement `amplifying` comme non tonal.

**Correction minimale.** Conserver le rôle de chaque effet, traiter explicitement l’absence de tonalité et vérifier au démarrage les correspondances requises. Sur les 32 demandes, attendre 32 réponses conformes et un rendu correct de la conjonction, y compris après relecture du calcul en base.

## [High] 2 · BLOQUANT — L’horoscope attribue les faits au mauvais objet ou à la mauvaise maison

Utiliser le thème B en Placidus. Pour le 7 juin 2026 en UTC, les créneaux du catalogue donnent les résultats suivants. La maison natale se déduit des douze cuspides de naissance. La maison du moment utilise le ciel et le lieu de l’instant considéré.

| Heure UTC | Lune | Maison natale attendue | Maison annoncée comme natale | Maison du moment à Paris |
|---|---:|---:|---:|---:|
| 09 h | 334,3307° | XII | VII | VII |
| 15 h | 337,4894° | XII | V | V |
| 21 h | 340,6689° | XII | II | II |

Le profil gratuit à midi donne VI au lieu de XII. [Le quotidien](../../astral_calculator/src/features/horoscope/daily.rs#L108) ne retient que le premier objet trié et copie la maison du transit. Deux créneaux de même code à 04 h et 12 h sont acceptés et le second reprend le premier calcul.

Pour la période du 7 au 13 juin, à midi à Paris (10 h UTC), [le calcul de période](../../astral_calculator/src/features/horoscope/period.rs#L248) sélectionne le dernier objet, Mars, et place son signe dans `moon_context.moon_sign`. Il annonce Taureau les sept jours. La Lune passe des Poissons les 7 et 8 au Bélier du 9 au 11, puis au Taureau les 12 et 13. Le 7, elle est à 334,8557° et Mars à 44,4967°. Un contrôle séparé dans [Horizons](https://ssd.jpl.nasa.gov/horizons/manual.html) pour la Lune (301, grandeur 31) confirme la séquence avec les longitudes 334,856°, 347,635°, 0,804°, 14,423°, 28,522°, 43,087° et 58,045°. Le carré de Mars à Uranus natal est réel. La maison indiquée pour ce même instant passe de IX à I si l’on inverse la liste des sept dates. Le code choisit un objet natal par indice. Mars transite la I et Uranus natal est en XI.

Les deux chemins publient un seul fait par instant malgré trois corps activés. `current_sky_aspects` reprend un contexte ou un aspect au natal avec une cible de tonalité. Il manque le calcul des paires du ciel courant. Une sélection éditoriale peut être utile si la liste des faits reste accessible.

**Correction minimale.** Identifier chaque corps par son code, utiliser les cuspides natales pour les transits, distinguer la maison de la cible et la maison locale, calculer séparément les aspects du ciel. Refuser les clés dupliquées et ne jamais fabriquer un fait à partir de l’indice. Exiger l’invariance par permutation à date, lieu et profil constants.

## [High] 3 · BLOQUANT — Le quotidien Premium local échoue

Avec les douze créneaux `daily_2h_slots` du catalogue le 7 juin 2026 en UTC, Paris puis Sydney donnent chacun HTTP 500. [Le contrat](../../contracts/calculator/horoscope_calculation_response.schema.json#L44) exige un objet `local_chart` dans chaque créneau. [Le producteur](../../astral_calculator/src/features/horoscope/daily.rs#L244) fournit `None`, omis à la sérialisation, recopie une maison dans le champ local et laisse les activations d’angles vides. [Le service](../../astral_calculator/src/features/horoscope/application/horoscope_service.rs#L223) utilise le lieu natal pour calculer le ciel temporaire, sans appliquer les coordonnées locales demandées.

**Correction minimale.** Calculer les angles et maisons au lieu demandé selon le système choisi, conserver séparément le thème natal et contrôler chaque créneau contre Swiss Ephemeris. À instant fixe, changer de lieu doit modifier la géométrie locale tout en conservant les longitudes géocentriques et les cuspides natales.

## [High] 4 · BLOQUANT — Un aspect en formation est souvent annoncé comme dépassé

Un [aspect appliquant](https://www.astro.com/astrowiki/en/Applying_Aspect) se rapproche de l’angle exact. [La fonction de phase](../../astral_calculator/src/astrology/aspects.rs#L137) projette les deux longitudes sur un jour entier à vitesse constante. Un passage à l’exact dans cet intervalle peut inverser la conclusion.

Sur les huit thèmes Placidus, 97 aspects entre corps, dont 4 dans le seuil « exact » du moteur. Sur les 93 autres, 16 sont annoncés séparants alors que leur orbe diminue une minute plus tard. Le contrôle réévalue les deux positions à l’instant puis à +60 s, avec la même définition d’angle. Les angles structurels sont exclus de ce décompte.

| Cas | Aspect | Orbe initial | Après 60 s | Observation |
|---|---|---:|---:|---|
| B | Lune carré Uranus | 1,48544° | 1,47712° | Sens inversé en base |
| C | Soleil conjoint Lune | 0,20299° | 0,19326° | Sens inversé avant l’erreur 503 |
| G | Vénus opposée à Pluton | 0,36393° | 0,36339° | `Separating` visible dans la réponse experte HTTP 200 |

Les orbes du tableau sont issus du recalcul Swiss. Une seconde mesure avec [JPL Horizons](https://ssd-api.jpl.nasa.gov/doc/horizons.html), en reprenant les cibles de chaque paire aux deux instants séparés de 60 s, confirme les trois rapprochements. Dans G, les longitudes de Vénus et Pluton donnent un orbe de 0,3639118° puis 0,3633701°. Cette inversion parvient donc bien au lecteur.

En outre, les 114 aspects hors seuil impliquant au moins un angle sont tous classés séparants. L’absence de vitesse est traitée comme `false`. Le mouvement de l’angle ou sa fixation dépend de la convention retenue.

**Correction minimale.** Déterminer le sens instantané de variation de l’orbe sur le cercle, tenir compte des rétrogradations et traiter explicitement les stations, les cas exacts et les données manquantes. Vérifier les 93 cas, les deux côtés du passage à l’exact et la traversée de 0°. Pour les angles, déclarer la règle ou retourner « indéterminé ».

## [High] 5 · BLOQUANT — Le maître d’une maison et la maison du Milieu du Ciel peuvent être faux

Selon la [maîtrise par le signe de la cuspide](https://www.astro.com/astrowiki/en/House_Ruler), le maître est celui du signe où commence la maison. [Le calcul actuel](../../astral_calculator/src/features/natal/payload/rules/rulership.rs#L452) choisit l’occupant de plus petite longitude. [Le flux natal](../../astral_calculator/src/features/natal/application/workflow.rs#L102) a déjà écarté les cuspides à cette étape. Sur 96 maisons dominantes, 18 signes diffèrent de leur cuspide. Dans B, la IX commence à 263,2373°, en Sagittaire. Le résultat désigne le Capricorne et Saturne au lieu de Jupiter. C’est une conséquence du choix de l’occupant, indépendante du débat entre maîtres classiques et modernes.

[Les angles](../../astral_calculator/src/astrology/ephemeris.rs#L268) reçoivent systématiquement la maison de leur association symbolique. Sur les 64 placements MC/FC, 16 diffèrent du secteur géométrique. Dans B en maisons égales, la IX commence à 266,7737° et la X à 296,7737°. Le MC à 281,7832° est en IX, mais `house_number` indique X. [Les scores des axes](../../astral_calculator/src/features/natal/payload/build/house_axes.rs#L211) utilisent ce champ.

**Correction minimale.** Transmettre les douze cuspides jusqu’aux maîtrises. Exposer séparément maison géométrique et association symbolique. Tester les maisons vides, les signes interceptés, le passage par 0° et les systèmes où le MC est indépendant de la cuspide X.

## [High] 6 · BLOQUANT — Les entrées invalides ou incertaines produisent une certitude injustifiée

- Dans B, `exact`, `approximate` et `unknown` produisent une réponse intégralement identique et le même identifiant. [La résolution](../../astral_calculator/src/engine/resolve.rs#L91) ignore cette précision. Les maisons, angles et la distinction jour/nuit sont affirmés même si l’heure est inconnue. Une latitude de 91° en signes entiers et une longitude de 362,3522° en Placidus ont chacune donné HTTP 200.
- Pour le 1er janvier 2000, date seule puis midi UTC sans lieu, les requêtes tropicale, sidérale et draconique donnent, à précision égale, exactement le même résultat simplifié. [Le calcul direct](../../astral_calculator/src/features/simplified/ephemeris_calc.rs#L34) reste tropical. Avec lieu et heure, les deux systèmes non pris en charge sont refusés.
- Sans heure ni fuseau, [la fenêtre de 50 heures](../../astral_calculator/src/features/simplified/resolve.rs) est échantillonnée chaque heure. [Le dernier échantillon](../../astral_calculator/src/features/simplified/facts.rs#L44) fournit la longitude et l’avertissement de proximité. Ainsi la Lune reste en Scorpion mais évolue de 210,2004° à 235,2809°. La réponse donne uniquement 235,2809° avec de nombreuses décimales et aucun avertissement, malgré une distance initiale de 0,2004° à la limite du signe pour un seuil configuré à 1°.

**Ce qui fonctionne.** Les heures de Paris du 31 mars et du 27 octobre 2024 à 02 h 30, respectivement inexistante et ambiguë, sont rejetées en 422. Le 1er janvier 2000 à 17 h 45 à Katmandou retrouve le calcul de midi UTC. En date seule, le 20 mars 2024, les signes ambigus du Soleil et de la Lune sont bien exclus des affirmations permises.

**Correction minimale.** Appliquer les bornes géographiques et le contrôle de système avant tout calcul. Pour une heure inconnue, retourner uniquement les faits stables ou guider vers le mode simplifié. Pour une heure approximative, déclarer l’incertitude et identifier les faits qui changent dans la fenêtre. Afficher un intervalle ou omettre la longitude ponctuelle, surveiller les extrema et les passages de signe.

## [High] 7 · BLOQUANT — L’arrondi change le signe et la provenance manque de précision

Le 20 mars 2024 à 03 h 06 min 24 s UTC, à Paris, le natal complet place le Soleil à **360,0000° en Bélier** et le simplifié à **359,9999972° en Poissons**. [L’arrondi à quatre décimales](../../astral_calculator/src/astrology/ephemeris.rs#L153) précède le classement. Le contrôle Swiss avec conversion UTC vers UT1 donne également une valeur inférieure à 360°. La contradiction entre deux sorties pour le même instant est établie, à proximité immédiate de la frontière. Les vitesses et les cuspides sont aussi arrondies avant certaines décisions.

[Les deux chemins](../../astral_calculator/src/astrology/ephemeris.rs#L450) construisent le jour julien directement à partir de l’heure UTC. Le [manuel Swiss Ephemeris](https://www.astro.com/swisseph/swephprg.htm) distingue UTC, UT1 et TT. Dans B, l’UT1 estimé par `swe_utc_to_jd` diffère de 0,3551 s du temps utilisé. Recalculer avec cet UT1 déplace l’ASC de 10,442″ et le MC de 4,939″. C’est une mesure de sensibilité au modèle temporel, distincte de l’accord à jour julien constant.

Le 1er juillet 1750 à midi UTC, Paris, HTTP 200 annonce `se-2026a`. Le dossier ne contient que les séries 18 et 24. La liaison de contrôle renvoie le drapeau 260 (Moshier + vitesse) et retrouve la Lune à 70,3425°. La liaison Rust `swiss-eph 0.2.1`, `safe.rs::calc_ut`, n’expose pas le drapeau effectif au moteur. Le repli est donc fortement corroboré, sans lecture directe du drapeau du processus Rust. [La disponibilité](../../astral_calculator_http/src/reference_status.rs#L91) est même déclarée avec le seul chemin de fichier `seas_24.se1`.

**Correction minimale.** Conserver les valeurs internes jusqu’au classement, normaliser la représentation publiée et employer une politique temporelle commune. Déclarer la couverture, la source effective et tout repli. Distinguer une latitude incompatible d’un fichier manquant. À Tromsø (69,6492°, 18,9553°), instant B, Placidus donne 422 `EPHEMERIS_NOT_FOUND` alors que les signes entiers réussissent. Ne pas changer de système à l’insu de l’appelant.

## [High] 8 · BLOQUANT pour l’exhaustivité — Le résultat expert ne restitue pas tous les faits

[Le flux de construction](../../astral_calculator/src/features/natal/payload/build/mod.rs#L223) limite les signaux avant la projection. Sur les 24 succès de la matrice, 608 aspects sont stockés et 36 signaux d’aspect figurent dans les charges d’audit. Certaines exclusions sont volontaires. Il n’existe toutefois pas de collection exhaustive distincte. Les 14 positions, les angles, la phase lunaire, des dignités, les dominantes et les chaînes de maîtrise sont disponibles. La liste des douze cuspides, la latitude écliptique et la vitesse numérique des corps manquent dans les positions de la réponse complète. Le mode simplifié angulaire fournit des compteurs de maisons et d’aspects, adaptés à une lecture limitée.

**Correction minimale.** Exposer une vue de calcul versionnée contenant les données d’entrée résolues, les incertitudes, les conventions, la provenance, les 10 corps, 4 angles, 12 cuspides et chaque aspect retenu avec angle, orbe, limite, phase et source de règle. Distinguer de cette vue la sélection pour la lecture. Chaque fait doit être vérifiable sans accès SQL et chaque référence doit se résoudre dans un ensemble identifié.

## [Medium] 9 · IMPORTANT — Le profil astrologique réellement appliqué reste implicite

[La requête](../../astral_calculator/src/infra/db/runtime_queries/reference.rs#L47) lit les cinq majeurs parmi vingt aspects répertoriés. Conjonction et opposition autorisent 8°, sextile, carré et trigone 6°. Les 78 règles d’orbe actives sur 79, dont 38 natales réparties entre deux systèmes, ne sont pas résolues par ce chemin. Dans B, Soleil et Mercure sont séparés de 8,4796°. La conjonction est exclue avec 8° et serait retenue avec les 10° de la règle des luminaires. Les [orbes](https://www.astro.com/astrowiki/en/Orb) relèvent d’une convention. L’écart porte sur la traçabilité du choix.

Le seuil « exact » de 0,1° et le seuil stationnaire de 0,0001°/jour sont codés dans `astrology/aspects.rs` et `motion.rs`. Le profil de conjonction contient aussi `exact_orb_deg=1` dans ses seuils d’intensité. Il faut nommer ces usages séparément. Les maîtrises agrègent plusieurs systèmes et prennent la première règle triée, tandis que les 38 dignités essentielles relèvent du système traditionnel. Les conditions accidentelles couvrent modalité de maison, proximité angulaire, mouvement, horizon et secte. La pondération de certains angles passe deux fois par [le score des maisons](../../astral_calculator/src/features/natal/payload/build/house_axes.rs#L218), comme position puis comme angle. La justification de ce cumul reste à établir.

**Correction minimale.** Versionner et renvoyer le profil appliqué, sa priorité par paire et ses seuils. Documenter les scores comme des choix interprétatifs. `is_visible` indique ici une hauteur géométrique positive ou nulle, sans calcul de visibilité optique. Le préciser. Les nœuds, Chiron, les parts, les aspects mineurs et les techniques d’autres écoles sont des extensions possibles, sans obligation universelle.

## [Medium] 10 · IMPORTANT — Installation, CLI et contrats divergent

Sur PostgreSQL vierge, le SQL de [l’importeur](../../scripts/import_json_db_to_postgres.py) échoue faute de `llm_interpretation_profiles`. Une fois le schéma et les profils du dépôt installés, l’import aboutit. En revanche, la CLI compilée avec Swiss échoue sur B en demandant `category_id` dans [la requête des coordonnées](../../astral_calculator/src/infra/db/runtime_queries/reference/systems.rs#L88). Le [fichier importé](../../json_db/astral_coordinate_reference_systems.json) définit `frame_family`. L’API résout directement la clé et peut réussir. Par défaut, la CLI est en outre compilée sans la fonctionnalité Swiss.

Le [schéma natal](../../contracts/calculator/astro_engine_request_v1.schema.json) accepte notamment `synastry`. La validation de schéma donne 200 et le calcul natal 422. Le validateur ne promet qu’une validation structurelle, mais le consommateur ne dispose pas d’une liste fiable des capacités effectives.

**Correction minimale.** Tester l’ordre d’installation depuis une base vide, aligner la requête et le référentiel, documenter la commande réelle de la CLI et publier des capacités cohérentes entre schéma et moteur.

# Principle Review (SOLID / DRY / KISS / YAGNI)

- **SOLID.** Les interfaces de dépôt et la séparation des couches protègent le calcul. Les fonctions de période et de quotidien mélangent en revanche géométrie, sélection et formulation. Une preuve calculée doit garder le même sens jusqu’à sa restitution.
- **DRY.** Mutualiser l’échelle de temps, la position non arrondie et le classement zodiacal. La divergence du 20 mars fournit le test de non-régression.
- **KISS.** Une maison se détermine à partir de ses cuspides. Éliminer les substitutions par indice et les valeurs artificielles lorsque les données sont absentes.
- **YAGNI.** Conserver Swiss Ephemeris. La priorité est de fiabiliser les fonctions exposées. Le remplacement du moteur et l’ajout de nouvelles écoles ne résoudraient pas les défauts reproduits.

Les fichiers `rulership.rs` (804 lignes), `house_axes.rs` (692) et `accidental_dignities.rs` (602) justifient un découpage ciblé là où une règle numérique, son score et son texte sont imbriqués. Le calcul de période (182 lignes) et le créneau quotidien (175) constituent les premiers endroits où séparer sélection et calcul.

# Refactoring Roadmap

| Ordre recommandé | Périmètre | Critère de sortie proposé |
|---|---|---|
| 1 · Rendre le résultat disponible | Projection des conjonctions, installation et CLI | 32/32 réponses exploitables, quatre niveaux sur C, résultat CLI sur B, base vierge reproductible |
| 2 · Sécuriser les faits | Entrées, précision, phases, cuspides et maîtrises | Aucune inversion sur les 93 cas, même signe aux frontières, 96 maîtrises justifiables selon le profil, aucun angle présenté dans une maison fausse |
| 3 · Fiabiliser les horoscopes | Ciel actuel, natal et local | 7/7 signes lunaires corrects, 3/3 maisons correctes, 12 créneaux valides par lieu et invariance par permutation |
| 4 · Publier un résultat vérifiable | Profil, métadonnées et contrat de faits | Reconstitution intégrale sans SQL, compatibilité vérifiée avec les consommateurs, tests de référence automatisés et rejouables |

## Next Closed Slice

**Premier correctif recommandé.** Garantir qu’une conjonction calculée peut être rendue sans confondre intensité et tonalité. Limiter le changement initial à la résolution de projection, aux références nécessaires et aux tests dans `tests/`. Rejouer C et E, un cas sans conjonction sélectionnée, puis les quatre niveaux sur C. Vérifier le sens de l’effet, le statut HTTP, le schéma et la stabilité entre premier calcul et réutilisation. Arrêter ce premier lot lorsque les 32 demandes passent, sans masquer le défaut par un libellé générique.

Commandes de contrôle sur base de recette isolée avec `DATABASE_URL` et `ASTRAL_EPHEMERIS_PATH` correctement renseignés. Les tests de non-régression des anomalies décrites restent à ajouter lors de l’implémentation.

```powershell
cargo test --locked -p astral_calculator --features "swisseph-engine,test-utils" --test projection_label_catalog_tests
cargo test --locked -p astral_calculator_http --test astral_calculator_http_tests
cargo test --locked -p astral_calculator --features "swisseph-engine,test-utils" -p astral_calculator_http -p astral_time_window --no-fail-fast -- --test-threads=1
```

# Quick Wins

- Ajouter les exemples C, G et le passage à 0° aux tests réels. Le test [Swiss existant](../../tests/swisseph_smoke_tests.rs) demande Moshier et vérifie seulement que les valeurs sont finies.
- Contrôler les coordonnées et le système zodiacal au même endroit pour tous les produits. Refuser explicitement un système non pris en charge.
- Rendre les erreurs exploitables en distinguant référentiel incomplet, système incompatible, heure ambiguë et éphémérides absentes.

# Open Questions / Validation Needed

## Niveau de référence recommandé

Retenir d’abord un profil occidental tropical géocentrique explicite. Pour le contrôle courant des dix corps sur dates modernes, viser au plus 1″ par coordonnée face à Horizons après alignement du repère et du temps. Pour les angles et cuspides, viser 1″ face à une référence utilisant le même UT1 et la même domification. Ces seuils sont des propositions de recette. Ils ne constituent pas une norme universelle. À proximité d’une frontière, le classement doit utiliser la valeur non arrondie et signaler l’incertitude de l’entrée.

Avant toute qualification générale, élargir les dates, les lieux, les changements d’heure historiques, les stations, les latitudes extrêmes et les valeurs juste avant et après chaque seuil. Compléter le contrôle des maisons avec une source indépendante de temps sidéral et d’obliquité. Pour les profils supplémentaires, garder les règles traditionnelles et modernes identifiables séparément avant d’étendre le catalogue.

## Reproduction et limites des preuves

1. Sur la révision auditée, compiler avec `cargo build --locked -p astral_calculator --features "swisseph-engine,test-utils" -p astral_calculator_http`. Fournir les six fichiers locaux `seas`, `semo`, `sepl` des séries 18 et 24 dans `ephe/se-2026a`. Ils sont ignorés par Git. Leur présence a été vérifiée, leur provenance binaire n’a pas fait l’objet d’une certification indépendante.
2. Vérifier le nom et le label du conteneur isolé, puis la cible avec `SELECT current_database(), current_schema()` (ici `audit`, `public`). Pour cette recette hors Compose, transmettre les requêtes à `docker exec -i astral-audit-eb61f86-pg psql -X -v ON_ERROR_STOP=1 -U postgres -d audit`, ou utiliser une connexion directe au port publié de ce seul conteneur. Appliquer [le schéma des profils](../../astral_llm/crates/astral_llm_infra/sql/llm_interpretation_profiles.sql), puis insérer les cinq documents de `config/natal_interpretation_profiles/` avec leur code, produit, version et JSON complet. [La requête d’insertion](../../scripts/manage_natal_interpretation_profiles.ps1#L250) sert uniquement de référence SQL. Envoyer ensuite à la même cible le SQL généré par `build_sql(DEFAULT_JSON_DIR, "public")` de l’importeur. Ne pas exécuter directement les scripts de gestion ou d’import sur cette recette hors Compose, car ils peuvent viser le service PostgreSQL du projet courant. Résultat vérifié sous PostgreSQL 18.7, 155 tables importées, 1 599 lignes et 218 clés étrangères, aucune ignorée, plus la table des profils.
3. La dernière commande Cargo ci-dessus a donné **413 tests réussis, aucun échec, aucun ignoré**. Les comparaisons chiffrées et appels complémentaires de cet audit sont distincts de ces tests. Ils ont utilisé le routeur `build_app` par `oneshot` comme dans [les tests HTTP](../../tests/astral_calculator_http_tests.rs). Ils ne sont pas installés comme tests permanents.
4. Appeler `POST /v1/internal/calculations/natal` avec le corps ci-dessous pour B. Varier les champs selon la matrice. Pour chaque thème, relier `astral_chart_calculations` aux tables `astral_calculated_chart_object_positions`, `astral_calculated_house_cusps`, `astral_calculated_aspects` et `astral_interpretation_generation_payloads` par `chart_calculation_id`. Pour les 503, retrouver le calcul par l’heure UTC, le lieu et le système dans `input_data_json`. Comparer les signes par secteurs de 30°, les maisons par arcs de cuspides dans l’ordre et la phase par variation de la distance à l’aspect exact. La clé de jointure est `astral_chart_calculations.id = table_de_faits.chart_calculation_id`. Compter une seule domification pour les phases entre corps.
5. Pour `horoscope/daily-natal`, prendre l’identifiant B, la date du 7 juin 2026, le fuseau UTC et les créneaux de `horoscope_time_slot_profiles` ordonnés par `sort_order`. Pour Premium, reprendre les champs et fonctionnalités de [la construction publique](../../astral_calculator/src/features/horoscope/builders.rs#L89), en Placidus. Pour `horoscope/period/natal`, reprendre `period_calculator_request` dans [les tests HTTP](../../tests/astral_calculator_http_tests.rs#L550) et remplacer seulement l’identifiant. Comparer chaque résultat à heure UTC identique, puis inverser les instantanés.

```json
{
  "request_contract_version": "astro_engine_request_v1",
  "calculation": { "type": "natal", "house_system": "placidus" },
  "birth": {
    "date": "2000-01-01", "time": "12:00:00", "timezone": "UTC",
    "time_precision": "exact",
    "location": { "latitude": 48.8566, "longitude": 2.3522 }
  },
  "projection": { "level": "expert", "language_code": "fr" }
}
```

**Suivi de recette.** Projet isolé `astral-audit-eb61f86` hors Compose, conteneur `astral-audit-eb61f86-pg`, réseau `astral-audit-eb61f86-net`, image `postgres:18-alpine`, stockage en mémoire sur `/var/lib/postgresql`, port `127.0.0.1:56194`. Un premier démarrage sur réseau interne sans port publié a été remplacé avant import. Aucun volume persistant. Cache et compilation de recette dans `tmp_target/cargo-home`, `tmp_target/debug` et `tmp_target/tmp`, sonde éphémère `tmp_target/audit-router.exe` et symboles associés. Aucune instance Docker Astral de développement active au départ. Le nettoyage prévu se limite à ces ressources de recette et à l’image téléchargée si elle reste inutilisée.
