-- i18n canonique astral_llm : langue de reponse LLM, roles astro_basis, libelles aspects (post-LLM)

CREATE TABLE IF NOT EXISTS llm_writing_locales (
    id SERIAL PRIMARY KEY,
    locale_code TEXT NOT NULL UNIQUE,
    iso_639_1 TEXT NOT NULL,
    display_name TEXT NOT NULL,
    prompt_instruction TEXT NOT NULL,
    is_active BOOLEAN NOT NULL DEFAULT true
);

CREATE TABLE IF NOT EXISTS llm_astro_basis_roles (
    id SERIAL PRIMARY KEY,
    role_code TEXT NOT NULL UNIQUE,
    is_active BOOLEAN NOT NULL DEFAULT true
);

CREATE TABLE IF NOT EXISTS llm_aspect_type_labels (
    id SERIAL PRIMARY KEY,
    aspect_code TEXT NOT NULL,
    locale TEXT NOT NULL,
    label TEXT NOT NULL,
    is_active BOOLEAN NOT NULL DEFAULT true,
    UNIQUE (aspect_code, locale)
);

INSERT INTO llm_writing_locales (locale_code, iso_639_1, display_name, prompt_instruction) VALUES
    ('fr', 'fr', 'French',
     'OUTPUT_LANGUAGE: fr. Write title, body, summary fields, and any human-readable strings you generate in astro_basis (factor, label) in French. Astro DATA may be in English; never translate fact_ids.'),
    ('en', 'en', 'English',
     'OUTPUT_LANGUAGE: en. Write title, body, summary fields, and any human-readable strings you generate in astro_basis (factor, label) in English. Astro DATA may be in another language; never translate fact_ids.'),
    ('es', 'es', 'Spanish',
     'OUTPUT_LANGUAGE: es. Write title, body, summary fields, and any human-readable strings you generate in astro_basis (factor, label) in Spanish. Astro DATA may be in English; never translate fact_ids.'),
    ('de', 'de', 'German',
     'OUTPUT_LANGUAGE: de. Write title, body, summary fields, and any human-readable strings you generate in astro_basis (factor, label) in German. Astro DATA may be in English; never translate fact_ids.')
ON CONFLICT (locale_code) DO NOTHING;

INSERT INTO llm_astro_basis_roles (role_code) VALUES
    ('core'), ('supporting'), ('nuance'), ('domain_score')
ON CONFLICT (role_code) DO NOTHING;

INSERT INTO llm_aspect_type_labels (aspect_code, locale, label) VALUES
    ('conjunction', 'fr', 'conjonction'),
    ('opposition', 'fr', 'opposition'),
    ('trine', 'fr', 'trigone'),
    ('square', 'fr', 'carré'),
    ('sextile', 'fr', 'sextile'),
    ('conjunction', 'en', 'conjunction'),
    ('opposition', 'en', 'opposition'),
    ('trine', 'en', 'trine'),
    ('square', 'en', 'square'),
    ('sextile', 'en', 'sextile'),
    ('conjunction', 'es', 'conjunción'),
    ('opposition', 'es', 'oposición'),
    ('trine', 'es', 'trígono'),
    ('square', 'es', 'cuadratura'),
    ('sextile', 'es', 'sextil'),
    ('conjunction', 'de', 'Konjunktion'),
    ('opposition', 'de', 'Opposition'),
    ('trine', 'de', 'Trigon'),
    ('square', 'de', 'Quadrat'),
    ('sextile', 'de', 'Sextil')
ON CONFLICT (aspect_code, locale) DO NOTHING;

CREATE TABLE IF NOT EXISTS llm_element_balance_labels (
    id SERIAL PRIMARY KEY,
    element_code TEXT NOT NULL,
    locale TEXT NOT NULL,
    display_label TEXT NOT NULL,
    interpretive_label TEXT NOT NULL,
    is_active BOOLEAN NOT NULL DEFAULT true,
    UNIQUE (element_code, locale)
);

CREATE TABLE IF NOT EXISTS llm_modality_balance_labels (
    id SERIAL PRIMARY KEY,
    modality_code TEXT NOT NULL,
    locale TEXT NOT NULL,
    display_label TEXT NOT NULL,
    interpretive_label TEXT NOT NULL,
    is_active BOOLEAN NOT NULL DEFAULT true,
    UNIQUE (modality_code, locale)
);

CREATE TABLE IF NOT EXISTS llm_sect_labels (
    id SERIAL PRIMARY KEY,
    sect_code TEXT NOT NULL,
    locale TEXT NOT NULL,
    display_label TEXT NOT NULL,
    interpretive_label TEXT NOT NULL,
    is_active BOOLEAN NOT NULL DEFAULT true,
    UNIQUE (sect_code, locale)
);

CREATE TABLE IF NOT EXISTS llm_house_theme_labels (
    id SERIAL PRIMARY KEY,
    house_number SMALLINT NOT NULL,
    locale TEXT NOT NULL,
    display_label TEXT NOT NULL,
    interpretive_label TEXT NOT NULL,
    is_active BOOLEAN NOT NULL DEFAULT true,
    UNIQUE (house_number, locale)
);

INSERT INTO llm_element_balance_labels (element_code, locale, display_label, interpretive_label) VALUES
    ('fire', 'fr', 'Dominante élément Feu', 'Dominante Feu : élan, intuition et mouvement'),
    ('earth', 'fr', 'Dominante élément Terre', 'Dominante Terre : stabilité, réalisme et construction'),
    ('air', 'fr', 'Dominante élément Air', 'Dominante Air : idées, échanges et perspective'),
    ('water', 'fr', 'Dominante élément Eau', 'Dominante Eau : sensibilité, mémoire et lien intérieur')
ON CONFLICT (element_code, locale) DO NOTHING;

INSERT INTO llm_modality_balance_labels (modality_code, locale, display_label, interpretive_label) VALUES
    ('cardinal', 'fr', 'Dominante cardinale', 'Dominante cardinale : initiative et ouverture des cycles'),
    ('fixed', 'fr', 'Dominante fixe', 'Dominante fixe : persévérance et ancrage'),
    ('mutable', 'fr', 'Dominante mutable', 'Dominante mutable : adaptabilité et transition')
ON CONFLICT (modality_code, locale) DO NOTHING;

INSERT INTO llm_sect_labels (sect_code, locale, display_label, interpretive_label) VALUES
    ('day', 'fr', 'Thème diurne', 'Thème diurne : visibilité et rayonnement'),
    ('night', 'fr', 'Thème nocturne', 'Thème nocturne : intériorité et réceptivité')
ON CONFLICT (sect_code, locale) DO NOTHING;

INSERT INTO llm_house_theme_labels (house_number, locale, display_label, interpretive_label) VALUES
    (2, 'fr', 'Emphase de la maison 2', 'Emphase de la maison 2 : ressources, valeur et sécurité'),
    (3, 'fr', 'Emphase de la maison 3', 'Emphase de la maison 3 : communication et environnement proche'),
    (4, 'fr', 'Emphase de la maison 4', 'Emphase de la maison 4 : racines, foyer et mémoire'),
    (10, 'fr', 'Emphase de la maison 10', 'Emphase de la maison 10 : vocation et reconnaissance')
ON CONFLICT (house_number, locale) DO NOTHING;

CREATE TABLE IF NOT EXISTS llm_house_axis_labels (
    id SERIAL PRIMARY KEY,
    axis_code TEXT NOT NULL,
    locale TEXT NOT NULL,
    display_label TEXT NOT NULL,
    interpretive_label TEXT NOT NULL,
    is_active BOOLEAN NOT NULL DEFAULT true,
    UNIQUE (axis_code, locale)
);

INSERT INTO llm_house_axis_labels (axis_code, locale, display_label, interpretive_label) VALUES
    ('private_public', 'fr', 'Axe vie privée / vie publique',
     'Axe vie privée / vie publique : tension entre foyer intérieur, exposition et rôle social'),
    ('self_relationship', 'fr', 'Axe identité / relation',
     'Axe identité / relation : équilibre entre affirmation personnelle et rencontre de l''autre'),
    ('resources_sharing', 'fr', 'Axe ressources personnelles / ressources partagées',
     'Axe ressources personnelles / ressources partagées : circulation entre sécurité propre, confiance et engagement commun'),
    ('local_distant', 'fr', 'Axe proche / lointain',
     'Axe proche / lointain : tension entre environnement immédiat et horizons élargis'),
    ('creation_collective', 'fr', 'Axe création personnelle / collectif',
     'Axe création personnelle / collectif : tension entre expression individuelle et idéaux partagés'),
    ('control_surrender', 'fr', 'Axe maîtrise / lâcher-prise',
     'Axe maîtrise / lâcher-prise : tension entre ordre quotidien et besoin de relâchement intérieur'),
    ('private_public', 'en', 'Private / public life axis',
     'Private / public life axis: tension between inner home, visibility and social role'),
    ('self_relationship', 'en', 'Identity / relationship axis',
     'Identity / relationship axis: balance between personal assertion and encounter with others'),
    ('resources_sharing', 'en', 'Personal / shared resources axis',
     'Personal / shared resources axis: flow between self-security, trust and shared commitment'),
    ('local_distant', 'en', 'Near / distant axis',
     'Near / distant axis: tension between immediate environment and wider horizons'),
    ('creation_collective', 'en', 'Personal creation / collective axis',
     'Personal creation / collective axis: tension between individual expression and shared ideals'),
    ('control_surrender', 'en', 'Control / surrender axis',
     'Control / surrender axis: tension between daily order and inner release')
ON CONFLICT (axis_code, locale) DO NOTHING;

CREATE TABLE IF NOT EXISTS llm_public_evidence_strength_labels (
    id SERIAL PRIMARY KEY,
    scale_code TEXT NOT NULL,
    band_code TEXT NOT NULL,
    locale TEXT NOT NULL,
    label TEXT NOT NULL,
    is_active BOOLEAN NOT NULL DEFAULT true,
    UNIQUE (scale_code, band_code, locale)
);

CREATE TABLE IF NOT EXISTS llm_public_evidence_theme_labels (
    id SERIAL PRIMARY KEY,
    theme_code TEXT NOT NULL,
    locale TEXT NOT NULL,
    label TEXT NOT NULL,
    is_active BOOLEAN NOT NULL DEFAULT true,
    UNIQUE (theme_code, locale)
);

CREATE TABLE IF NOT EXISTS llm_public_evidence_house_labels (
    id SERIAL PRIMARY KEY,
    house_number SMALLINT NOT NULL,
    locale TEXT NOT NULL,
    label TEXT NOT NULL,
    is_active BOOLEAN NOT NULL DEFAULT true,
    UNIQUE (house_number, locale)
);

CREATE TABLE IF NOT EXISTS llm_public_evidence_term_labels (
    id SERIAL PRIMARY KEY,
    term_code TEXT NOT NULL,
    locale TEXT NOT NULL,
    label TEXT NOT NULL,
    is_active BOOLEAN NOT NULL DEFAULT true,
    UNIQUE (term_code, locale)
);

INSERT INTO llm_public_evidence_strength_labels (scale_code, band_code, locale, label) VALUES
    ('evidence_strength_v1', 'very_strong', 'fr', 'Très fort'),
    ('evidence_strength_v1', 'strong', 'fr', 'Fort'),
    ('evidence_strength_v1', 'medium', 'fr', 'Moyen'),
    ('evidence_strength_v1', 'light', 'fr', 'Faible'),
    ('evidence_strength_v1', 'minimal', 'fr', 'Très faible'),
    ('evidence_strength_v1', 'none', 'fr', 'Absent'),
    ('evidence_strength_v1', 'very_strong', 'en', 'Very strong'),
    ('evidence_strength_v1', 'strong', 'en', 'Strong'),
    ('evidence_strength_v1', 'medium', 'en', 'Medium'),
    ('evidence_strength_v1', 'light', 'en', 'Light'),
    ('evidence_strength_v1', 'minimal', 'en', 'Very light'),
    ('evidence_strength_v1', 'none', 'en', 'Absent'),
    ('evidence_strength_v1', 'very_strong', 'es', 'Muy fuerte'),
    ('evidence_strength_v1', 'strong', 'es', 'Fuerte'),
    ('evidence_strength_v1', 'medium', 'es', 'Medio'),
    ('evidence_strength_v1', 'light', 'es', 'Leve'),
    ('evidence_strength_v1', 'minimal', 'es', 'Muy leve'),
    ('evidence_strength_v1', 'none', 'es', 'Ausente'),
    ('evidence_strength_v1', 'very_strong', 'de', 'Sehr stark'),
    ('evidence_strength_v1', 'strong', 'de', 'Stark'),
    ('evidence_strength_v1', 'medium', 'de', 'Mittel'),
    ('evidence_strength_v1', 'light', 'de', 'Schwach'),
    ('evidence_strength_v1', 'minimal', 'de', 'Sehr schwach'),
    ('evidence_strength_v1', 'none', 'de', 'Nicht vorhanden')
ON CONFLICT (scale_code, band_code, locale) DO NOTHING;

INSERT INTO llm_public_evidence_theme_labels (theme_code, locale, label) VALUES
    ('identity', 'fr', 'Identité'), ('identity', 'en', 'Identity'), ('identity', 'es', 'Identidad'), ('identity', 'de', 'Identität'),
    ('resources', 'fr', 'Ressources'), ('resources', 'en', 'Resources'), ('resources', 'es', 'Recursos'), ('resources', 'de', 'Ressourcen'),
    ('communication', 'fr', 'Communication'), ('communication', 'en', 'Communication'), ('communication', 'es', 'Comunicación'), ('communication', 'de', 'Kommunikation'),
    ('roots', 'fr', 'Foyer'), ('roots', 'en', 'Home'), ('roots', 'es', 'Hogar'), ('roots', 'de', 'Zuhause'),
    ('creativity', 'fr', 'Créativité'), ('creativity', 'en', 'Creativity'), ('creativity', 'es', 'Creatividad'), ('creativity', 'de', 'Kreativität'),
    ('work_health', 'fr', 'Routines / hygiène de vie'), ('work_health', 'en', 'Routines / health'), ('work_health', 'es', 'Rutinas / salud'), ('work_health', 'de', 'Routinen / Gesundheit'),
    ('relationships', 'fr', 'Relations'), ('relationships', 'en', 'Relationships'), ('relationships', 'es', 'Relaciones'), ('relationships', 'de', 'Beziehungen'),
    ('shared_resources', 'fr', 'Transformation'), ('shared_resources', 'en', 'Transformation'), ('shared_resources', 'es', 'Transformación'), ('shared_resources', 'de', 'Transformation'),
    ('beliefs', 'fr', 'Horizons'), ('beliefs', 'en', 'Beliefs'), ('beliefs', 'es', 'Creencias'), ('beliefs', 'de', 'Überzeugungen'),
    ('career', 'fr', 'Carrière'), ('career', 'en', 'Career'), ('career', 'es', 'Carrera'), ('career', 'de', 'Beruf'),
    ('community', 'fr', 'Collectif'), ('community', 'en', 'Community'), ('community', 'es', 'Comunidad'), ('community', 'de', 'Gemeinschaft'),
    ('inner_world', 'fr', 'Inconscient'), ('inner_world', 'en', 'Inner world'), ('inner_world', 'es', 'Mundo interior'), ('inner_world', 'de', 'Innenwelt'),
    ('aspect', 'fr', 'Aspect'), ('aspect', 'en', 'Aspect'), ('aspect', 'es', 'Aspecto'), ('aspect', 'de', 'Aspekt')
ON CONFLICT (theme_code, locale) DO NOTHING;

INSERT INTO llm_public_evidence_house_labels (house_number, locale, label) VALUES
    (1, 'fr', 'Maison I - Identité'), (1, 'en', 'House I - Identity'), (1, 'es', 'Casa I - Identidad'), (1, 'de', 'Haus I - Identität'),
    (2, 'fr', 'Maison II - Ressources'), (2, 'en', 'House II - Resources'), (2, 'es', 'Casa II - Recursos'), (2, 'de', 'Haus II - Ressourcen'),
    (3, 'fr', 'Maison III - Communication'), (3, 'en', 'House III - Communication'), (3, 'es', 'Casa III - Comunicación'), (3, 'de', 'Haus III - Kommunikation'),
    (4, 'fr', 'Maison IV - Foyer'), (4, 'en', 'House IV - Home'), (4, 'es', 'Casa IV - Hogar'), (4, 'de', 'Haus IV - Zuhause'),
    (5, 'fr', 'Maison V - Créativité'), (5, 'en', 'House V - Creativity'), (5, 'es', 'Casa V - Creatividad'), (5, 'de', 'Haus V - Kreativität'),
    (6, 'fr', 'Maison VI - Routines / hygiène de vie'), (6, 'en', 'House VI - Routines / health'), (6, 'es', 'Casa VI - Rutinas / salud'), (6, 'de', 'Haus VI - Routinen / Gesundheit'),
    (7, 'fr', 'Maison VII - Relations'), (7, 'en', 'House VII - Relationships'), (7, 'es', 'Casa VII - Relaciones'), (7, 'de', 'Haus VII - Beziehungen'),
    (8, 'fr', 'Maison VIII - Transformation'), (8, 'en', 'House VIII - Transformation'), (8, 'es', 'Casa VIII - Transformación'), (8, 'de', 'Haus VIII - Transformation'),
    (9, 'fr', 'Maison IX - Horizons'), (9, 'en', 'House IX - Beliefs'), (9, 'es', 'Casa IX - Creencias'), (9, 'de', 'Haus IX - Überzeugungen'),
    (10, 'fr', 'Maison X - Carrière'), (10, 'en', 'House X - Career'), (10, 'es', 'Casa X - Carrera'), (10, 'de', 'Haus X - Beruf'),
    (11, 'fr', 'Maison XI - Collectif'), (11, 'en', 'House XI - Community'), (11, 'es', 'Casa XI - Comunidad'), (11, 'de', 'Haus XI - Gemeinschaft'),
    (12, 'fr', 'Maison XII - Inconscient'), (12, 'en', 'House XII - Inner world'), (12, 'es', 'Casa XII - Mundo interior'), (12, 'de', 'Haus XII - Innenwelt')
ON CONFLICT (house_number, locale) DO NOTHING;

INSERT INTO llm_public_evidence_term_labels (term_code, locale, label) VALUES
    ('flow', 'fr', 'Flux'), ('flow', 'en', 'Flow'), ('flow', 'es', 'Flujo'), ('flow', 'de', 'Fluss'),
    ('tension', 'fr', 'Tension'), ('tension', 'en', 'Tension'), ('tension', 'es', 'Tensión'), ('tension', 'de', 'Spannung'),
    ('fusion', 'fr', 'Fusion'), ('fusion', 'en', 'Fusion'), ('fusion', 'es', 'Fusión'), ('fusion', 'de', 'Fusion'),
    ('separating', 'fr', 'Séparant'), ('separating', 'en', 'Separating'), ('separating', 'es', 'Separativo'), ('separating', 'de', 'Separierend'),
    ('applying', 'fr', 'Appliquant'), ('applying', 'en', 'Applying'), ('applying', 'es', 'Aplicativo'), ('applying', 'de', 'Annähernd'),
    ('exact', 'fr', 'Exact'), ('exact', 'en', 'Exact'), ('exact', 'es', 'Exacto'), ('exact', 'de', 'Exakt'),
    ('multiple_objects', 'fr', 'Stellium / concentration de plusieurs facteurs'), ('multiple_objects', 'en', 'Stellium / multiple-factor concentration'), ('multiple_objects', 'es', 'Stellium / concentración de varios factores'), ('multiple_objects', 'de', 'Stellium / Konzentration mehrerer Faktoren'),
    ('essential_dignity', 'fr', 'Dignité essentielle'), ('essential_dignity', 'en', 'Essential dignity'), ('essential_dignity', 'es', 'Dignidad esencial'), ('essential_dignity', 'de', 'Essenzielle Würde'),
    ('domicile', 'fr', 'Domicile'), ('domicile', 'en', 'Domicile'), ('domicile', 'es', 'Domicilio'), ('domicile', 'de', 'Domizil'),
    ('detriment', 'fr', 'Exil'), ('detriment', 'en', 'Detriment'), ('detriment', 'es', 'Exilio'), ('detriment', 'de', 'Exil'),
    ('exaltation', 'fr', 'Exaltation'), ('exaltation', 'en', 'Exaltation'), ('exaltation', 'es', 'Exaltación'), ('exaltation', 'de', 'Erhöhung'),
    ('fall', 'fr', 'Chute'), ('fall', 'en', 'Fall'), ('fall', 'es', 'Caída'), ('fall', 'de', 'Fall')
ON CONFLICT (term_code, locale) DO NOTHING;

UPDATE llm_public_evidence_term_labels
SET label = CASE locale
    WHEN 'fr' THEN 'Stellium / concentration de plusieurs facteurs'
    WHEN 'en' THEN 'Stellium / multiple-factor concentration'
    WHEN 'es' THEN 'Stellium / concentración de varios factores'
    WHEN 'de' THEN 'Stellium / Konzentration mehrerer Faktoren'
    ELSE label
END
WHERE term_code = 'multiple_objects'
  AND locale IN ('fr', 'en', 'es', 'de');
