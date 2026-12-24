INSERT INTO public.astral_projection_label_definitions
    (label_family, label_code, label_template_en, is_active, sort_order)
VALUES
    ('tonal_absence', 'fr', 'Aucune tonalité', true, 10),
    ('tonal_absence', 'en', 'No tonal valence', true, 20),
    ('tonal_absence', 'es', 'Sin tonalidad', true, 30),
    ('tonal_absence', 'de', 'Keine Tonalität', true, 40),
    ('tonal_absence', 'it', 'Nessuna tonalità', true, 50),
    ('intensity_modifier', 'amplifying', 'Amplifying', true, 10),
    ('intensity_modifier', 'obsessive_focus', 'Obsessive focus', true, 20)
ON CONFLICT (label_family, label_code) DO UPDATE SET
    label_template_en = EXCLUDED.label_template_en,
    is_active = EXCLUDED.is_active,
    sort_order = EXCLUDED.sort_order;

-- Liste immuable des libellés nécessaires à cette révision de projection.
CREATE OR REPLACE VIEW public.astral_projection_required_labels AS
SELECT * FROM (VALUES
    ('tonal_absence', 'fr'),
    ('tonal_absence', 'en'),
    ('tonal_absence', 'es'),
    ('tonal_absence', 'de'),
    ('tonal_absence', 'it'),
    ('intensity_modifier', 'amplifying'),
    ('intensity_modifier', 'obsessive_focus'),
    ('angle_display', 'ascendant'),
    ('angle_display', 'descendant'),
    ('angle_display', 'mc'),
    ('angle_display', 'ic'),
    ('axis_balance', 'primary_house_dominant'),
    ('axis_balance', 'secondary_house_dominant'),
    ('axis_balance', 'balanced_axis'),
    ('chart_sect', 'day'),
    ('chart_sect', 'night'),
    ('condition_variant', 'sect_affinity_match_day'),
    ('condition_variant', 'sect_affinity_match_night'),
    ('condition_variant', 'sect_affinity_match_default'),
    ('dignity_meaning', 'domicile'),
    ('dignity_meaning', 'exaltation'),
    ('dignity_meaning', 'detriment'),
    ('dignity_meaning', 'fall'),
    ('dignity_meaning', 'default'),
    ('dynamic_quality', 'tension'),
    ('dynamic_quality', 'flow'),
    ('dynamic_quality', 'adjustment'),
    ('dynamic_quality', 'symbolic'),
    ('dynamic_quality', 'integration'),
    ('dynamic_quality', 'intensification'),
    ('dynamic_quality', 'contextual'),
    ('hemisphere_area', 'below_horizon'),
    ('hemisphere_area', 'above_horizon'),
    ('hemisphere_area', 'balanced'),
    ('phase', 'separating'),
    ('phase', 'applying'),
    ('phase', 'exact'),
    ('motion_display', 'direct'),
    ('motion_display', 'retrograde'),
    ('motion_display', 'stationary'),
    ('reading_slot', 'core_identity'),
    ('reading_slot', 'dominant_cluster'),
    ('reading_slot', 'main_tension_or_support'),
    ('reading_slot', 'expression_style'),
    ('reading_slot', 'background_factors'),
    ('valence', 'polarizing'),
    ('valence', 'supportive'),
    ('valence', 'harmonious'),
    ('valence', 'dynamic_challenging'),
    ('valence', 'minor_friction'),
    ('valence', 'indirect_tension'),
    ('valence', 'adjustment'),
    ('valence', 'subtle_adjustment'),
    ('valence', 'creative'),
    ('valence', 'refined_creative'),
    ('valence', 'creative_ordering'),
    ('valence', 'symbolic_fated'),
    ('valence', 'spiritual_integration')
) AS required(label_family, label_code);

CREATE OR REPLACE FUNCTION public.astral_projection_catalog_ready()
RETURNS boolean LANGUAGE sql STABLE AS $catalog$
    WITH required AS (
        SELECT label_family AS family, label_code AS code
        FROM astral_projection_required_labels
        UNION
        SELECT CASE e.effect_role
            WHEN 'primary_valence' THEN 'valence'
            WHEN 'intensity_modifier' THEN 'intensity_modifier'
        END, v.name
        FROM astral_aspect_interpretive_effects e
        JOIN astral_interpretive_valence v ON v.id = e.interpretive_valence_id
        WHERE e.effect_role IN ('primary_valence', 'intensity_modifier')
    )
    SELECT EXISTS (SELECT 1 FROM astral_aspect_interpretive_effects)
       AND NOT EXISTS (
            SELECT 1 FROM astral_projection_required_labels r
            LEFT JOIN languages l ON l.code = r.label_code
            WHERE r.label_family = 'tonal_absence' AND l.code IS NULL
       )
       AND NOT EXISTS (
            SELECT 1 FROM astral_aspect_interpretive_effects e
            LEFT JOIN astral_interpretive_valence v ON v.id = e.interpretive_valence_id
            WHERE v.id IS NULL OR v.is_active IS DISTINCT FROM true
               OR e.effect_role IS NULL
               OR e.effect_role NOT IN ('primary_valence', 'intensity_modifier', 'secondary_effect')
               OR (e.effect_role = 'primary_valence' AND
                   (v.is_tonal_valence IS DISTINCT FROM true
                    OR v.is_intensity_modifier IS DISTINCT FROM false))
               OR (e.effect_role = 'intensity_modifier' AND
                   (v.is_intensity_modifier IS DISTINCT FROM true
                    OR v.is_tonal_valence IS DISTINCT FROM false))
       )
       AND NOT EXISTS (
            SELECT 1 FROM required r
            LEFT JOIN astral_projection_label_definitions l
              ON l.label_family = r.family AND l.label_code = r.code
             AND l.is_active AND btrim(l.label_template_en) <> ''
            WHERE l.label_code IS NULL
       );
$catalog$;

-- Le catalogue JSON précède l'initialisation des jobs par le service LLM.
ALTER TABLE public.llm_integration_services
    ADD COLUMN IF NOT EXISTS updated_at timestamptz NOT NULL DEFAULT now();
DO $services$ BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM pg_constraint
        WHERE conrelid = 'public.llm_integration_services'::regclass AND contype = 'p'
          AND conkey = ARRAY[(SELECT attnum FROM pg_attribute
              WHERE attrelid = 'public.llm_integration_services'::regclass
                AND attname = 'service_code')]::smallint[]
    ) THEN
        ALTER TABLE public.llm_integration_services
            ADD CONSTRAINT pk_llm_integration_services_service_code PRIMARY KEY (service_code);
    END IF;
END $services$;
