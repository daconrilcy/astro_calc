CREATE TABLE IF NOT EXISTS public.astral_calculation_profiles (
    id integer, reference_version_id integer, astral_system_id integer, code text,
    phase_exact_deg numeric, station_deg_per_day numeric, intensity_thresholds jsonb,
    score_parameters jsonb, allow_natal_definition_fallback boolean, body_types jsonb,
    max_civil_window_seconds integer
);
CREATE TABLE IF NOT EXISTS public.astral_calculation_profile_aspects (
    profile_id integer, aspect_id integer, intensity_thresholds jsonb
);

-- Match the importer constraint names for both fresh installations and upgrades.
DO $constraints$
DECLARE c record;
BEGIN
    FOR c IN SELECT * FROM (VALUES
      ('astral_calculation_profiles', 'pk_astral_calculation_profiles_id', 'PRIMARY KEY (id)'),
      ('astral_calculation_profiles', 'uq_astral_calculation_profiles_reference_version_id_5bc047e4', 'UNIQUE NULLS NOT DISTINCT (reference_version_id, astral_system_id)'),
      ('astral_calculation_profiles', 'uq_calculation_profiles_version_code', 'UNIQUE (reference_version_id, code)'),
      ('astral_calculation_profiles', 'fk_astral_calculation_profiles_reference_version_id_46433478', 'FOREIGN KEY (reference_version_id) REFERENCES public.astral_reference_versions(id)'),
      ('astral_calculation_profiles', 'fk_astral_calculation_profiles_astral_system_id_ast_bdf87615', 'FOREIGN KEY (astral_system_id) REFERENCES public.astral_systems(id)'),
      ('astral_calculation_profiles', 'ck_calculation_phase', 'CHECK (phase_exact_deg > 0 AND phase_exact_deg <= 180)'),
      ('astral_calculation_profiles', 'ck_calculation_station', 'CHECK (station_deg_per_day > 0)'),
      ('astral_calculation_profiles', 'ck_calculation_civil_window', 'CHECK (max_civil_window_seconds > 0 AND max_civil_window_seconds <= 180000)'),
      ('astral_calculation_profile_aspects', 'uq_astral_calculation_profile_aspects_profile_id_aspect_id', 'UNIQUE NULLS NOT DISTINCT (profile_id, aspect_id)'),
      ('astral_calculation_profile_aspects', 'fk_astral_calculation_profile_aspects_profile_id_as_44a3ab5a', 'FOREIGN KEY (profile_id) REFERENCES public.astral_calculation_profiles(id)'),
      ('astral_calculation_profile_aspects', 'fk_astral_calculation_profile_aspects_aspect_id_ast_74e210a3', 'FOREIGN KEY (aspect_id) REFERENCES public.astral_aspects(id)')
    ) AS constraints(tab, name, definition)
    LOOP
      IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conrelid = format('public.%I', c.tab)::regclass AND conname = c.name) THEN
        EXECUTE format('ALTER TABLE public.%I ADD CONSTRAINT %I %s', c.tab, c.name, c.definition);
      END IF;
    END LOOP;
END $constraints$;
ALTER TABLE public.astral_calculation_profiles
    ALTER COLUMN id SET NOT NULL,
    ALTER COLUMN reference_version_id SET NOT NULL,
    ALTER COLUMN astral_system_id SET NOT NULL,
    ALTER COLUMN code SET NOT NULL,
    ALTER COLUMN phase_exact_deg SET NOT NULL,
    ALTER COLUMN station_deg_per_day SET NOT NULL,
    ALTER COLUMN intensity_thresholds SET NOT NULL,
    ALTER COLUMN score_parameters SET NOT NULL,
    ALTER COLUMN allow_natal_definition_fallback SET NOT NULL,
    ALTER COLUMN body_types SET NOT NULL,
    ALTER COLUMN max_civil_window_seconds SET NOT NULL;
ALTER TABLE public.astral_calculation_profile_aspects
    ALTER COLUMN profile_id SET NOT NULL,
    ALTER COLUMN aspect_id SET NOT NULL,
    ALTER COLUMN intensity_thresholds SET NOT NULL;
CREATE INDEX IF NOT EXISTS idx_astral_calculation_profile_aspects_profile_id
    ON public.astral_calculation_profile_aspects (profile_id);
CREATE INDEX IF NOT EXISTS idx_astral_calculation_profile_aspects_aspect_id
    ON public.astral_calculation_profile_aspects (aspect_id);
CREATE INDEX IF NOT EXISTS idx_astral_calculation_profiles_reference_version_id
    ON public.astral_calculation_profiles (reference_version_id);
CREATE INDEX IF NOT EXISTS idx_astral_calculation_profiles_astral_system_id
    ON public.astral_calculation_profiles (astral_system_id);

-- Copy the initial reference rows into the new revision. The original rows stay intact.
CREATE OR REPLACE FUNCTION pg_temp.copy_calculation_rows(tab text, predicate text, old_id integer, new_id integer)
RETURNS void LANGUAGE plpgsql AS $$
DECLARE has_id boolean; max_id integer; id_expression text;
BEGIN
    SELECT EXISTS (SELECT 1 FROM pg_attribute
        WHERE attrelid = format('public.%I', tab)::regclass AND attname = 'id' AND NOT attisdropped)
    INTO has_id;
    IF has_id THEN
        EXECUTE format('SELECT coalesce(max(id), 0) FROM public.%I', tab) INTO max_id;
        id_expression := format(
            ' || jsonb_build_object(''id'', %s + row_number() OVER (ORDER BY (to_jsonb(t)->>''id'')::integer))',
            max_id);
    ELSE
        id_expression := '';
    END IF;
    EXECUTE format(
        'INSERT INTO public.%1$I SELECT (jsonb_populate_record(NULL::public.%1$I,
          to_jsonb(t) || jsonb_build_object(''reference_version_id'', $2)%2$s)).*
         FROM public.%1$I t WHERE reference_version_id = $1 AND (%3$s)',
        tab, id_expression, predicate) USING old_id, new_id;
END $$;

DO $seed$
DECLARE old_id integer; new_id integer; max_id integer;
BEGIN
    IF EXISTS (SELECT 1 FROM public.astral_reference_versions WHERE version = 'calculation_2026_v1') THEN
        RETURN;
    END IF;
    SELECT id INTO STRICT old_id FROM public.astral_reference_versions WHERE version = 'draft_2026_06_01';
    SELECT coalesce(max(id), 0) + 1 INTO new_id FROM public.astral_reference_versions;
    INSERT INTO public.astral_reference_versions (id, version, status, description, is_locked, created_at)
    VALUES (new_id, 'calculation_2026_v1', 'draft', 'Immutable traditional and modern calculation conventions.',
            false, '2026-06-02 00:00:00+00');

    PERFORM pg_temp.copy_calculation_rows('astral_object_sign_dignities', 'true', old_id, new_id);
    PERFORM pg_temp.copy_calculation_rows('astral_aspect_definitions', 'astral_system_id IN (1, 2)', old_id, new_id);
    PERFORM pg_temp.copy_calculation_rows('astral_aspect_orb_rules',
        'astral_system_id IN (1, 2) AND is_enabled AND calculation_context IN (''natal'', ''transit_to_natal'', ''sky_to_sky'')',
        old_id, new_id);
    PERFORM pg_temp.copy_calculation_rows('astral_essential_dignity_rules', 'true', old_id, new_id);
    PERFORM pg_temp.copy_calculation_rows('astral_accidental_dignity_rules', 'true', old_id, new_id);

    SELECT max(id) INTO max_id FROM public.astral_object_sign_dignities;
    INSERT INTO public.astral_object_sign_dignities
        (id, reference_version_id, astral_system_id, astral_sign_id, chart_object_id,
         astral_dignity_type_id, weight, is_primary)
    SELECT max_id + row_number() OVER (ORDER BY astral_sign_id), new_id, 2, astral_sign_id,
           chart_object_id, astral_dignity_type_id, weight, true
    FROM public.astral_object_sign_dignities
    WHERE reference_version_id = new_id AND astral_system_id = 1
      AND astral_dignity_type_id = 1 AND is_primary AND astral_sign_id NOT IN (8, 11, 12);

    SELECT max(id) INTO max_id FROM public.astral_aspect_orb_rules;
    INSERT INTO public.astral_aspect_orb_rules
        (id, reference_version_id, astral_system_id, aspect_id,
         source_chart_object_id, source_astral_point_id, source_angle_point_id,
         target_chart_object_id, target_astral_point_id, target_angle_point_id,
         calculation_context, source_body_type, target_body_type, orb_deg, priority, is_enabled, micro_note)
    SELECT max_id + row_number() OVER (ORDER BY id), new_id, astral_system_id, aspect_id,
           source_chart_object_id, source_astral_point_id, source_angle_point_id,
           target_chart_object_id, target_astral_point_id, target_angle_point_id,
           'transit_to_natal', 'any', 'any',
           CASE aspect_id WHEN 1 THEN 2.0 WHEN 5 THEN 2.0 WHEN 3 THEN 1.5 WHEN 4 THEN 1.5 WHEN 2 THEN 1.0 END,
           100, true, 'General transit-to-natal limit for this calculation profile.'
    FROM public.astral_aspect_orb_rules
    WHERE reference_version_id = new_id AND calculation_context = 'sky_to_sky'
      AND source_body_type = 'any' AND target_body_type = 'any';

    -- Snapshot the versioned profile parameters so edits to legacy scoring data cannot change this revision.
    INSERT INTO public.astral_calculation_profiles
        (id, reference_version_id, astral_system_id, code, phase_exact_deg, station_deg_per_day,
         intensity_thresholds, score_parameters, allow_natal_definition_fallback, body_types, max_civil_window_seconds)
    SELECT p.id, new_id, s.id, s.name, 0.1, 0.0001, p.intensity_thresholds,
           p.score_parameters, true, p.body_types, 180000
    FROM (VALUES
        (1, 'traditional', '{"strong_ratio":0.33,"moderate_ratio":0.66,"weak_ratio":1.0}'::jsonb,
         $score${"essential_score_profile_id":1,"accidental_score_profile_id":1,"essential_weights":[{"score_profile_id":1,"essential_dignity_types_id":1,"score_value":5,"functional_weight":1.0,"expression_weight":0.7,"intensity_weight":0.6},{"score_profile_id":1,"essential_dignity_types_id":2,"score_value":4,"functional_weight":0.9,"expression_weight":0.6,"intensity_weight":0.9},{"score_profile_id":1,"essential_dignity_types_id":5,"score_value":3,"functional_weight":0.6,"expression_weight":0.7,"intensity_weight":0.3},{"score_profile_id":1,"essential_dignity_types_id":6,"score_value":2,"functional_weight":0.4,"expression_weight":0.5,"intensity_weight":0.2},{"score_profile_id":1,"essential_dignity_types_id":7,"score_value":1,"functional_weight":0.2,"expression_weight":0.4,"intensity_weight":0.1},{"score_profile_id":1,"essential_dignity_types_id":3,"score_value":-5,"functional_weight":-1.0,"expression_weight":-0.8,"intensity_weight":0.4},{"score_profile_id":1,"essential_dignity_types_id":4,"score_value":-4,"functional_weight":-0.9,"expression_weight":-0.7,"intensity_weight":0.4},{"score_profile_id":1,"essential_dignity_types_id":8,"score_value":-5,"functional_weight":-0.6,"expression_weight":-0.5,"intensity_weight":0.2}],"accidental_weights":[{"score_profile_id":1,"accidental_dignity_type_id":1,"score_value":4,"functional_weight":0.9,"expression_weight":0.8,"intensity_weight":0.9},{"score_profile_id":1,"accidental_dignity_type_id":2,"score_value":2,"functional_weight":0.5,"expression_weight":0.5,"intensity_weight":0.4},{"score_profile_id":1,"accidental_dignity_type_id":3,"score_value":-2,"functional_weight":-0.4,"expression_weight":-0.4,"intensity_weight":-0.2},{"score_profile_id":1,"accidental_dignity_type_id":6,"score_value":-2,"functional_weight":-0.4,"expression_weight":-0.5,"intensity_weight":0.5},{"score_profile_id":1,"accidental_dignity_type_id":5,"score_value":1,"functional_weight":0.3,"expression_weight":0.3,"intensity_weight":0.2},{"score_profile_id":1,"accidental_dignity_type_id":12,"score_value":-5,"functional_weight":-0.9,"expression_weight":-0.8,"intensity_weight":0.8},{"score_profile_id":1,"accidental_dignity_type_id":13,"score_value":-4,"functional_weight":-0.7,"expression_weight":-0.7,"intensity_weight":0.5},{"score_profile_id":1,"accidental_dignity_type_id":11,"score_value":5,"functional_weight":1,"expression_weight":0.9,"intensity_weight":1},{"score_profile_id":1,"accidental_dignity_type_id":4,"score_value":3,"functional_weight":0.6,"expression_weight":0.7,"intensity_weight":0.4},{"score_profile_id":1,"accidental_dignity_type_id":9,"score_value":1,"functional_weight":0.2,"expression_weight":0.2,"intensity_weight":0.3},{"score_profile_id":1,"accidental_dignity_type_id":10,"score_value":-1,"functional_weight":-0.2,"expression_weight":-0.2,"intensity_weight":0.1},{"score_profile_id":1,"accidental_dignity_type_id":14,"score_value":1,"functional_weight":0.1,"expression_weight":0.1,"intensity_weight":0.1},{"score_profile_id":1,"accidental_dignity_type_id":15,"score_value":1,"functional_weight":0.1,"expression_weight":0.1,"intensity_weight":0.1},{"score_profile_id":1,"accidental_dignity_type_id":16,"score_value":1,"functional_weight":0.1,"expression_weight":0.1,"intensity_weight":0.1},{"score_profile_id":1,"accidental_dignity_type_id":19,"score_value":1,"functional_weight":0.2,"expression_weight":0.2,"intensity_weight":0.1},{"score_profile_id":1,"accidental_dignity_type_id":20,"score_value":-1,"functional_weight":-0.2,"expression_weight":-0.2,"intensity_weight":0.1},{"score_profile_id":1,"accidental_dignity_type_id":21,"score_value":1,"functional_weight":0.2,"expression_weight":0.2,"intensity_weight":0.2},{"score_profile_id":1,"accidental_dignity_type_id":22,"score_value":-1,"functional_weight":-0.2,"expression_weight":-0.2,"intensity_weight":0.2},{"score_profile_id":1,"accidental_dignity_type_id":23,"score_value":1,"functional_weight":0.2,"expression_weight":0.2,"intensity_weight":0.2},{"score_profile_id":1,"accidental_dignity_type_id":24,"score_value":-1,"functional_weight":-0.2,"expression_weight":-0.2,"intensity_weight":0.2},{"score_profile_id":1,"accidental_dignity_type_id":37,"score_value":2,"functional_weight":0.3,"expression_weight":0.1,"intensity_weight":0.5},{"score_profile_id":1,"accidental_dignity_type_id":38,"score_value":2,"functional_weight":0.4,"expression_weight":0.3,"intensity_weight":0.2}],"accidental_parameters":{"id":1,"code":"basic_mvp","overall_score_baseline":0.5,"overall_score_min":0.0,"overall_score_max":1.0,"angle_proximity_max_orb_deg":10.0,"is_active":true},"dominance_score_profile_id":2,"dominance_weights":[{"score_profile_id":2,"factor_type_id":9,"weight":1.4,"min_value":0.0,"max_value":1.0,"normalization_method":"binary","factor_code":"chart_ruler"},{"score_profile_id":2,"factor_type_id":10,"weight":1.3,"min_value":0.0,"max_value":1.0,"normalization_method":"normalized_axis","factor_code":"angularity"},{"score_profile_id":2,"factor_type_id":11,"weight":1.2,"min_value":0.0,"max_value":1.0,"normalization_method":"normalized_axis","factor_code":"condition_strength"},{"score_profile_id":2,"factor_type_id":12,"weight":1.1,"min_value":0.0,"max_value":1.0,"normalization_method":"normalized_axis","factor_code":"visibility"},{"score_profile_id":2,"factor_type_id":13,"weight":1.0,"min_value":0.0,"max_value":1.0,"normalization_method":"rank_bonus","factor_code":"most_elevated"},{"score_profile_id":2,"factor_type_id":14,"weight":0.9,"min_value":0.0,"max_value":1.0,"normalization_method":"binary_or_scaled","factor_code":"luminary_emphasis"},{"score_profile_id":2,"factor_type_id":15,"weight":0.8,"min_value":0.0,"max_value":1.0,"normalization_method":"scaled_count","factor_code":"house_rulership_load"},{"score_profile_id":2,"factor_type_id":16,"weight":0.8,"min_value":0.0,"max_value":1.0,"normalization_method":"scaled_count","factor_code":"aspect_centrality"}]}$score$::jsonb, $body${"1":"luminary","2":"luminary","3":"personal_planet","4":"personal_planet","5":"personal_planet","6":"social_planet","7":"social_planet","8":"transpersonal_planet","9":"transpersonal_planet","10":"transpersonal_planet","11":"angle","12":"angle","13":"angle","14":"angle"}$body$::jsonb),
        (2, 'modern', '{"strong_ratio":0.33,"moderate_ratio":0.66,"weak_ratio":1.0}'::jsonb,
         $score${"essential_score_profile_id":1,"accidental_score_profile_id":1,"essential_weights":[{"score_profile_id":1,"essential_dignity_types_id":1,"score_value":5,"functional_weight":1.0,"expression_weight":0.7,"intensity_weight":0.6},{"score_profile_id":1,"essential_dignity_types_id":2,"score_value":4,"functional_weight":0.9,"expression_weight":0.6,"intensity_weight":0.9},{"score_profile_id":1,"essential_dignity_types_id":5,"score_value":3,"functional_weight":0.6,"expression_weight":0.7,"intensity_weight":0.3},{"score_profile_id":1,"essential_dignity_types_id":6,"score_value":2,"functional_weight":0.4,"expression_weight":0.5,"intensity_weight":0.2},{"score_profile_id":1,"essential_dignity_types_id":7,"score_value":1,"functional_weight":0.2,"expression_weight":0.4,"intensity_weight":0.1},{"score_profile_id":1,"essential_dignity_types_id":3,"score_value":-5,"functional_weight":-1.0,"expression_weight":-0.8,"intensity_weight":0.4},{"score_profile_id":1,"essential_dignity_types_id":4,"score_value":-4,"functional_weight":-0.9,"expression_weight":-0.7,"intensity_weight":0.4},{"score_profile_id":1,"essential_dignity_types_id":8,"score_value":-5,"functional_weight":-0.6,"expression_weight":-0.5,"intensity_weight":0.2}],"accidental_weights":[{"score_profile_id":1,"accidental_dignity_type_id":1,"score_value":4,"functional_weight":0.9,"expression_weight":0.8,"intensity_weight":0.9},{"score_profile_id":1,"accidental_dignity_type_id":2,"score_value":2,"functional_weight":0.5,"expression_weight":0.5,"intensity_weight":0.4},{"score_profile_id":1,"accidental_dignity_type_id":3,"score_value":-2,"functional_weight":-0.4,"expression_weight":-0.4,"intensity_weight":-0.2},{"score_profile_id":1,"accidental_dignity_type_id":6,"score_value":-2,"functional_weight":-0.4,"expression_weight":-0.5,"intensity_weight":0.5},{"score_profile_id":1,"accidental_dignity_type_id":5,"score_value":1,"functional_weight":0.3,"expression_weight":0.3,"intensity_weight":0.2},{"score_profile_id":1,"accidental_dignity_type_id":12,"score_value":-5,"functional_weight":-0.9,"expression_weight":-0.8,"intensity_weight":0.8},{"score_profile_id":1,"accidental_dignity_type_id":13,"score_value":-4,"functional_weight":-0.7,"expression_weight":-0.7,"intensity_weight":0.5},{"score_profile_id":1,"accidental_dignity_type_id":11,"score_value":5,"functional_weight":1,"expression_weight":0.9,"intensity_weight":1},{"score_profile_id":1,"accidental_dignity_type_id":4,"score_value":3,"functional_weight":0.6,"expression_weight":0.7,"intensity_weight":0.4},{"score_profile_id":1,"accidental_dignity_type_id":9,"score_value":1,"functional_weight":0.2,"expression_weight":0.2,"intensity_weight":0.3},{"score_profile_id":1,"accidental_dignity_type_id":10,"score_value":-1,"functional_weight":-0.2,"expression_weight":-0.2,"intensity_weight":0.1},{"score_profile_id":1,"accidental_dignity_type_id":14,"score_value":1,"functional_weight":0.1,"expression_weight":0.1,"intensity_weight":0.1},{"score_profile_id":1,"accidental_dignity_type_id":15,"score_value":1,"functional_weight":0.1,"expression_weight":0.1,"intensity_weight":0.1},{"score_profile_id":1,"accidental_dignity_type_id":16,"score_value":1,"functional_weight":0.1,"expression_weight":0.1,"intensity_weight":0.1},{"score_profile_id":1,"accidental_dignity_type_id":19,"score_value":1,"functional_weight":0.2,"expression_weight":0.2,"intensity_weight":0.1},{"score_profile_id":1,"accidental_dignity_type_id":20,"score_value":-1,"functional_weight":-0.2,"expression_weight":-0.2,"intensity_weight":0.1},{"score_profile_id":1,"accidental_dignity_type_id":21,"score_value":1,"functional_weight":0.2,"expression_weight":0.2,"intensity_weight":0.2},{"score_profile_id":1,"accidental_dignity_type_id":22,"score_value":-1,"functional_weight":-0.2,"expression_weight":-0.2,"intensity_weight":0.2},{"score_profile_id":1,"accidental_dignity_type_id":23,"score_value":1,"functional_weight":0.2,"expression_weight":0.2,"intensity_weight":0.2},{"score_profile_id":1,"accidental_dignity_type_id":24,"score_value":-1,"functional_weight":-0.2,"expression_weight":-0.2,"intensity_weight":0.2},{"score_profile_id":1,"accidental_dignity_type_id":37,"score_value":2,"functional_weight":0.3,"expression_weight":0.1,"intensity_weight":0.5},{"score_profile_id":1,"accidental_dignity_type_id":38,"score_value":2,"functional_weight":0.4,"expression_weight":0.3,"intensity_weight":0.2}],"accidental_parameters":{"id":1,"code":"basic_mvp","overall_score_baseline":0.5,"overall_score_min":0.0,"overall_score_max":1.0,"angle_proximity_max_orb_deg":10.0,"is_active":true},"dominance_score_profile_id":2,"dominance_weights":[{"score_profile_id":2,"factor_type_id":9,"weight":1.4,"min_value":0.0,"max_value":1.0,"normalization_method":"binary","factor_code":"chart_ruler"},{"score_profile_id":2,"factor_type_id":10,"weight":1.3,"min_value":0.0,"max_value":1.0,"normalization_method":"normalized_axis","factor_code":"angularity"},{"score_profile_id":2,"factor_type_id":11,"weight":1.2,"min_value":0.0,"max_value":1.0,"normalization_method":"normalized_axis","factor_code":"condition_strength"},{"score_profile_id":2,"factor_type_id":12,"weight":1.1,"min_value":0.0,"max_value":1.0,"normalization_method":"normalized_axis","factor_code":"visibility"},{"score_profile_id":2,"factor_type_id":13,"weight":1.0,"min_value":0.0,"max_value":1.0,"normalization_method":"rank_bonus","factor_code":"most_elevated"},{"score_profile_id":2,"factor_type_id":14,"weight":0.9,"min_value":0.0,"max_value":1.0,"normalization_method":"binary_or_scaled","factor_code":"luminary_emphasis"},{"score_profile_id":2,"factor_type_id":15,"weight":0.8,"min_value":0.0,"max_value":1.0,"normalization_method":"scaled_count","factor_code":"house_rulership_load"},{"score_profile_id":2,"factor_type_id":16,"weight":0.8,"min_value":0.0,"max_value":1.0,"normalization_method":"scaled_count","factor_code":"aspect_centrality"}]}$score$::jsonb, $body${"1":"luminary","2":"luminary","3":"personal_planet","4":"personal_planet","5":"personal_planet","6":"social_planet","7":"social_planet","8":"transpersonal_planet","9":"transpersonal_planet","10":"transpersonal_planet","11":"angle","12":"angle","13":"angle","14":"angle"}$body$::jsonb)
    ) AS p(id, code, intensity_thresholds, score_parameters, body_types)
    JOIN public.astral_systems s ON s.name = p.code;
    INSERT INTO public.astral_calculation_profile_aspects (profile_id, aspect_id, intensity_thresholds)
    SELECT p.id, a.id, CASE WHEN a.id = 2
        THEN '{"exact_orb_deg":0.8,"strong_ratio":0.33,"moderate_ratio":0.66,"weak_ratio":1.0}'::jsonb
        ELSE '{"exact_orb_deg":1.0,"strong_ratio":0.33,"moderate_ratio":0.66,"weak_ratio":1.0}'::jsonb END
    FROM public.astral_calculation_profiles p
    JOIN public.astral_aspect_definitions d ON d.reference_version_id = p.reference_version_id
        AND d.astral_system_id = p.astral_system_id AND d.is_enabled AND d.is_major
    JOIN public.astral_aspects a ON a.id = d.aspect_id
    WHERE p.reference_version_id = new_id;
END $seed$;

CREATE OR REPLACE FUNCTION public.astral_calculation_endpoint_matches(
    body_types jsonb, body_id integer, body_class text, object_id integer,
    point_id integer, angle_id integer
) RETURNS boolean LANGUAGE sql STABLE AS $$
    SELECT point_id IS NULL
       AND (object_id IS NULL OR object_id = body_id)
       AND (angle_id IS NULL OR EXISTS (
           SELECT 1 FROM public.astral_angle_points a
           JOIN public.astral_chart_objects o ON o.id = body_id
           WHERE a.id = angle_id AND a.code = CASE o.code
               WHEN 'ascendant' THEN 'asc' WHEN 'descendant' THEN 'dsc' ELSE o.code END))
       AND (body_class = 'any' OR body_class = body_types->>body_id::text
         OR (body_class = 'planet' AND body_types->>body_id::text IN
             ('luminary', 'personal_planet', 'social_planet', 'transpersonal_planet')))
$$;

-- PostgreSQL numeric also accepts NaN and infinities. Rust requires finite f64 values.
CREATE OR REPLACE FUNCTION public.astral_calculation_f64_valid(n numeric)
RETURNS boolean LANGUAGE sql IMMUTABLE AS $$
    SELECT coalesce(n BETWEEN -1.7976931348623157e308::numeric AND 1.7976931348623157e308::numeric
        AND (n = 0 OR abs(n) >= 4.9406564584124654e-324::numeric), false)
$$;

CREATE OR REPLACE FUNCTION public.astral_calculation_json_f64_valid(j jsonb)
RETURNS boolean LANGUAGE plpgsql IMMUTABLE AS $$
BEGIN
    IF jsonb_typeof(j) IS DISTINCT FROM 'number' THEN RETURN false; END IF;
    RETURN public.astral_calculation_f64_valid((j #>> '{}')::numeric);
END $$;

CREATE OR REPLACE FUNCTION public.astral_calculation_json_i32_valid(j jsonb)
RETURNS boolean LANGUAGE plpgsql IMMUTABLE AS $$
BEGIN
    -- serde rejects floating-point JSON numbers such as 1.0 for i32.
    IF jsonb_typeof(j) IS DISTINCT FROM 'number' OR j::text !~ '^-?(0|[1-9][0-9]*)$' THEN
        RETURN false;
    END IF;
    RETURN j::text::numeric BETWEEN -2147483648 AND 2147483647;
END $$;

CREATE OR REPLACE FUNCTION public.astral_calculation_thresholds_valid(t jsonb, specific boolean)
RETURNS boolean LANGUAGE plpgsql IMMUTABLE AS $$
BEGIN
    IF jsonb_typeof(t) IS DISTINCT FROM 'object'
       OR NOT public.astral_calculation_json_f64_valid(t->'strong_ratio')
       OR NOT public.astral_calculation_json_f64_valid(t->'moderate_ratio')
       OR NOT public.astral_calculation_json_f64_valid(t->'weak_ratio')
       OR (specific AND NOT public.astral_calculation_json_f64_valid(t->'exact_orb_deg'))
       OR (t->'exact_orb_deg' IS NOT NULL AND t->'exact_orb_deg' <> 'null'::jsonb
           AND NOT public.astral_calculation_json_f64_valid(t->'exact_orb_deg')) THEN
        RETURN false;
    END IF;
    RETURN (t->>'strong_ratio')::double precision > 0
       AND (t->>'strong_ratio')::double precision < (t->>'moderate_ratio')::double precision
       AND (t->>'moderate_ratio')::double precision < (t->>'weak_ratio')::double precision
       AND (t->>'weak_ratio')::double precision <= 1
       AND (NOT specific OR (t->>'exact_orb_deg')::double precision > 0);
END $$;

CREATE OR REPLACE FUNCTION public.astral_calculation_scores_valid(s jsonb)
RETURNS boolean LANGUAGE plpgsql STABLE AS $$
DECLARE item jsonb; family text; key_name text; score_key text;
BEGIN
    IF jsonb_typeof(s) IS DISTINCT FROM 'object'
       OR jsonb_typeof(s->'essential_weights') IS DISTINCT FROM 'array'
       OR jsonb_typeof(s->'accidental_weights') IS DISTINCT FROM 'array'
       OR jsonb_typeof(s->'dominance_weights') IS DISTINCT FROM 'array'
       OR jsonb_typeof(s->'accidental_parameters') IS DISTINCT FROM 'object'
       OR NOT public.astral_calculation_json_i32_valid(s->'essential_score_profile_id')
       OR NOT public.astral_calculation_json_i32_valid(s->'accidental_score_profile_id')
       OR NOT public.astral_calculation_json_i32_valid(s->'dominance_score_profile_id') THEN
        RETURN false;
    END IF;
    IF jsonb_array_length(s->'essential_weights') <> 8
       OR jsonb_array_length(s->'accidental_weights') <> 22
       OR jsonb_array_length(s->'dominance_weights') <> 8
       OR NOT ((s->'accidental_parameters') ?& ARRAY[
          'id','code','overall_score_baseline','overall_score_min','overall_score_max','angle_proximity_max_orb_deg']) THEN
        RETURN false;
    END IF;
    IF NOT public.astral_calculation_json_i32_valid(s->'accidental_parameters'->'id')
       OR jsonb_typeof(s->'accidental_parameters'->'code') IS DISTINCT FROM 'string'
       OR NOT public.astral_calculation_json_f64_valid(s->'accidental_parameters'->'overall_score_baseline')
       OR NOT public.astral_calculation_json_f64_valid(s->'accidental_parameters'->'overall_score_min')
       OR NOT public.astral_calculation_json_f64_valid(s->'accidental_parameters'->'overall_score_max')
       OR NOT public.astral_calculation_json_f64_valid(s->'accidental_parameters'->'angle_proximity_max_orb_deg')
       THEN RETURN false; END IF;
    IF (s->'accidental_parameters'->>'overall_score_min')::numeric >
          (s->'accidental_parameters'->>'overall_score_baseline')::numeric
       OR (s->'accidental_parameters'->>'overall_score_baseline')::numeric >
          (s->'accidental_parameters'->>'overall_score_max')::numeric
       OR (s->'accidental_parameters'->>'angle_proximity_max_orb_deg')::numeric <= 0 THEN
        RETURN false;
    END IF;
    FOREACH family IN ARRAY ARRAY['essential_weights','accidental_weights','dominance_weights'] LOOP
        key_name := CASE family WHEN 'essential_weights' THEN 'essential_dignity_types_id'
            WHEN 'accidental_weights' THEN 'accidental_dignity_type_id' ELSE 'factor_type_id' END;
        score_key := CASE family WHEN 'essential_weights' THEN 'essential_score_profile_id'
            WHEN 'accidental_weights' THEN 'accidental_score_profile_id' ELSE 'dominance_score_profile_id' END;
        IF (SELECT count(DISTINCT value->>key_name) FROM jsonb_array_elements(s->family)) <>
           jsonb_array_length(s->family) THEN RETURN false; END IF;
        FOR item IN SELECT value FROM jsonb_array_elements(s->family) LOOP
            IF NOT public.astral_calculation_json_i32_valid(item->key_name)
               OR NOT public.astral_calculation_json_i32_valid(item->'score_profile_id')
               OR item->>'score_profile_id' IS DISTINCT FROM s->>score_key
               OR (family <> 'dominance_weights' AND (
                   NOT public.astral_calculation_json_f64_valid(item->'score_value')
                   OR NOT public.astral_calculation_json_f64_valid(item->'functional_weight')
                   OR NOT public.astral_calculation_json_f64_valid(item->'expression_weight')
                   OR NOT public.astral_calculation_json_f64_valid(item->'intensity_weight')
                   OR (item->'essential_dignity_types_id' IS NOT NULL
                       AND item->'essential_dignity_types_id' <> 'null'::jsonb
                       AND NOT public.astral_calculation_json_i32_valid(item->'essential_dignity_types_id'))
                   OR (item->'accidental_dignity_type_id' IS NOT NULL
                       AND item->'accidental_dignity_type_id' <> 'null'::jsonb
                       AND NOT public.astral_calculation_json_i32_valid(item->'accidental_dignity_type_id'))))
               OR (family = 'dominance_weights' AND (
                   NOT public.astral_calculation_json_f64_valid(item->'weight')
                   OR (item->'min_value' IS NOT NULL AND item->'min_value' <> 'null'::jsonb
                       AND NOT public.astral_calculation_json_f64_valid(item->'min_value'))
                   OR (item->'max_value' IS NOT NULL AND item->'max_value' <> 'null'::jsonb
                       AND NOT public.astral_calculation_json_f64_valid(item->'max_value'))
                   OR jsonb_typeof(item->'factor_code') IS DISTINCT FROM 'string'
                   OR jsonb_typeof(item->'normalization_method') IS DISTINCT FROM 'string')) THEN
                RETURN false;
            END IF;
        END LOOP;
    END LOOP;
    IF NOT EXISTS (SELECT 1 FROM public.astral_dignity_score_profiles
                   WHERE id = (s->>'essential_score_profile_id')::integer)
       OR NOT EXISTS (SELECT 1 FROM public.astral_dignity_score_profiles
                      WHERE id = (s->>'accidental_score_profile_id')::integer)
       OR NOT EXISTS (SELECT 1 FROM public.astral_dominance_score_profiles
                      WHERE id = (s->>'dominance_score_profile_id')::integer)
       OR NOT EXISTS (SELECT 1 FROM public.astral_accidental_scoring_params
          WHERE id = (s->'accidental_parameters'->>'id')::integer
            AND code = s->'accidental_parameters'->>'code')
       OR EXISTS (SELECT 1 FROM jsonb_array_elements(s->'essential_weights') w
          WHERE NOT EXISTS (SELECT 1 FROM public.astral_essential_dignity_types
                            WHERE id = (w->>'essential_dignity_types_id')::integer))
       OR EXISTS (SELECT 1 FROM jsonb_array_elements(s->'accidental_weights') w
          WHERE NOT EXISTS (SELECT 1 FROM public.astral_accidental_dignity_types
                            WHERE id = (w->>'accidental_dignity_type_id')::integer))
       OR EXISTS (SELECT 1 FROM jsonb_array_elements(s->'dominance_weights') w
          WHERE NOT EXISTS (SELECT 1 FROM public.astral_dominance_factor_types
                            WHERE id = (w->>'factor_type_id')::integer
                              AND code = w->>'factor_code')) THEN
        RETURN false;
    END IF;
    RETURN true;
END $$;

-- The required classical series and accidental conditions are part of the calculation contract.
CREATE OR REPLACE FUNCTION public.astral_calculation_families_valid(v integer)
RETURNS boolean LANGUAGE plpgsql STABLE AS $$
DECLARE actual jsonb; expected jsonb;
BEGIN
    IF EXISTS (
        SELECT 1 FROM public.astral_calculation_profiles p
        WHERE p.reference_version_id = v AND p.body_types IS DISTINCT FROM (
            SELECT jsonb_object_agg(d.chart_object_id::text, r.code)
            FROM public.astral_chart_object_definitions d
            JOIN public.astral_astrological_roles r ON r.id = d.astrological_role_id
            JOIN public.astral_chart_objects o ON o.id = d.chart_object_id AND o.is_active
        )
    ) THEN RETURN false; END IF;
    SELECT jsonb_agg(x ORDER BY x) INTO actual FROM (
        SELECT jsonb_build_object('astral_system_id', d.astral_system_id,
            'astral_sign_id', d.astral_sign_id, 'chart_object_id', d.chart_object_id) x
        FROM public.astral_object_sign_dignities d
        JOIN public.astral_calculation_profiles p ON p.reference_version_id = v
          AND p.astral_system_id = d.astral_system_id
        WHERE d.reference_version_id = v AND d.astral_dignity_type_id = 1 AND d.is_primary
    ) q;
    SELECT jsonb_agg(x ORDER BY x) INTO expected
      FROM jsonb_array_elements($domiciles$[
    {"astral_system_id":1,"astral_sign_id":1,"chart_object_id":5},
    {"astral_system_id":1,"astral_sign_id":2,"chart_object_id":4},
    {"astral_system_id":1,"astral_sign_id":3,"chart_object_id":3},
    {"astral_system_id":1,"astral_sign_id":4,"chart_object_id":2},
    {"astral_system_id":1,"astral_sign_id":5,"chart_object_id":1},
    {"astral_system_id":1,"astral_sign_id":6,"chart_object_id":3},
    {"astral_system_id":1,"astral_sign_id":7,"chart_object_id":4},
    {"astral_system_id":1,"astral_sign_id":8,"chart_object_id":5},
    {"astral_system_id":1,"astral_sign_id":9,"chart_object_id":6},
    {"astral_system_id":1,"astral_sign_id":10,"chart_object_id":7},
    {"astral_system_id":1,"astral_sign_id":11,"chart_object_id":7},
    {"astral_system_id":1,"astral_sign_id":12,"chart_object_id":6},
    {"astral_system_id":2,"astral_sign_id":8,"chart_object_id":10},
    {"astral_system_id":2,"astral_sign_id":11,"chart_object_id":8},
    {"astral_system_id":2,"astral_sign_id":12,"chart_object_id":9},
    {"astral_system_id":2,"astral_sign_id":1,"chart_object_id":5},
    {"astral_system_id":2,"astral_sign_id":2,"chart_object_id":4},
    {"astral_system_id":2,"astral_sign_id":3,"chart_object_id":3},
    {"astral_system_id":2,"astral_sign_id":4,"chart_object_id":2},
    {"astral_system_id":2,"astral_sign_id":5,"chart_object_id":1},
    {"astral_system_id":2,"astral_sign_id":6,"chart_object_id":3},
    {"astral_system_id":2,"astral_sign_id":7,"chart_object_id":4},
    {"astral_system_id":2,"astral_sign_id":9,"chart_object_id":6},
    {"astral_system_id":2,"astral_sign_id":10,"chart_object_id":7}
  ]$domiciles$::jsonb) x;
    IF actual IS DISTINCT FROM expected THEN RETURN false; END IF;

    SELECT jsonb_agg(x ORDER BY x) INTO actual FROM (
        SELECT jsonb_build_object('chart_object_id', chart_object_id, 'sign_id', sign_id,
            'essential_dignity_types_id', essential_dignity_types_id,
            'degree_start', degree_start, 'degree_end', degree_end) x
        FROM public.astral_essential_dignity_rules WHERE reference_version_id = v
    ) q;
    SELECT jsonb_agg(x ORDER BY x) INTO expected
      FROM jsonb_array_elements($essential$[
    {"chart_object_id":1,"sign_id":5,"essential_dignity_types_id":1,"degree_start":0,"degree_end":30},
    {"chart_object_id":2,"sign_id":4,"essential_dignity_types_id":1,"degree_start":0,"degree_end":30},
    {"chart_object_id":3,"sign_id":3,"essential_dignity_types_id":1,"degree_start":0,"degree_end":30},
    {"chart_object_id":3,"sign_id":6,"essential_dignity_types_id":1,"degree_start":0,"degree_end":30},
    {"chart_object_id":4,"sign_id":2,"essential_dignity_types_id":1,"degree_start":0,"degree_end":30},
    {"chart_object_id":4,"sign_id":7,"essential_dignity_types_id":1,"degree_start":0,"degree_end":30},
    {"chart_object_id":5,"sign_id":1,"essential_dignity_types_id":1,"degree_start":0,"degree_end":30},
    {"chart_object_id":5,"sign_id":8,"essential_dignity_types_id":1,"degree_start":0,"degree_end":30},
    {"chart_object_id":6,"sign_id":9,"essential_dignity_types_id":1,"degree_start":0,"degree_end":30},
    {"chart_object_id":6,"sign_id":12,"essential_dignity_types_id":1,"degree_start":0,"degree_end":30},
    {"chart_object_id":7,"sign_id":10,"essential_dignity_types_id":1,"degree_start":0,"degree_end":30},
    {"chart_object_id":7,"sign_id":11,"essential_dignity_types_id":1,"degree_start":0,"degree_end":30},
    {"chart_object_id":1,"sign_id":1,"essential_dignity_types_id":2,"degree_start":0,"degree_end":30},
    {"chart_object_id":2,"sign_id":2,"essential_dignity_types_id":2,"degree_start":0,"degree_end":30},
    {"chart_object_id":3,"sign_id":6,"essential_dignity_types_id":2,"degree_start":0,"degree_end":30},
    {"chart_object_id":4,"sign_id":12,"essential_dignity_types_id":2,"degree_start":0,"degree_end":30},
    {"chart_object_id":5,"sign_id":10,"essential_dignity_types_id":2,"degree_start":0,"degree_end":30},
    {"chart_object_id":6,"sign_id":4,"essential_dignity_types_id":2,"degree_start":0,"degree_end":30},
    {"chart_object_id":7,"sign_id":7,"essential_dignity_types_id":2,"degree_start":0,"degree_end":30},
    {"chart_object_id":1,"sign_id":11,"essential_dignity_types_id":3,"degree_start":0,"degree_end":30},
    {"chart_object_id":2,"sign_id":10,"essential_dignity_types_id":3,"degree_start":0,"degree_end":30},
    {"chart_object_id":3,"sign_id":9,"essential_dignity_types_id":3,"degree_start":0,"degree_end":30},
    {"chart_object_id":3,"sign_id":12,"essential_dignity_types_id":3,"degree_start":0,"degree_end":30},
    {"chart_object_id":4,"sign_id":8,"essential_dignity_types_id":3,"degree_start":0,"degree_end":30},
    {"chart_object_id":4,"sign_id":1,"essential_dignity_types_id":3,"degree_start":0,"degree_end":30},
    {"chart_object_id":5,"sign_id":7,"essential_dignity_types_id":3,"degree_start":0,"degree_end":30},
    {"chart_object_id":5,"sign_id":2,"essential_dignity_types_id":3,"degree_start":0,"degree_end":30},
    {"chart_object_id":6,"sign_id":3,"essential_dignity_types_id":3,"degree_start":0,"degree_end":30},
    {"chart_object_id":6,"sign_id":6,"essential_dignity_types_id":3,"degree_start":0,"degree_end":30},
    {"chart_object_id":7,"sign_id":4,"essential_dignity_types_id":3,"degree_start":0,"degree_end":30},
    {"chart_object_id":7,"sign_id":5,"essential_dignity_types_id":3,"degree_start":0,"degree_end":30},
    {"chart_object_id":1,"sign_id":7,"essential_dignity_types_id":4,"degree_start":0,"degree_end":30},
    {"chart_object_id":2,"sign_id":8,"essential_dignity_types_id":4,"degree_start":0,"degree_end":30},
    {"chart_object_id":3,"sign_id":12,"essential_dignity_types_id":4,"degree_start":0,"degree_end":30},
    {"chart_object_id":4,"sign_id":6,"essential_dignity_types_id":4,"degree_start":0,"degree_end":30},
    {"chart_object_id":5,"sign_id":4,"essential_dignity_types_id":4,"degree_start":0,"degree_end":30},
    {"chart_object_id":6,"sign_id":10,"essential_dignity_types_id":4,"degree_start":0,"degree_end":30},
    {"chart_object_id":7,"sign_id":1,"essential_dignity_types_id":4,"degree_start":0,"degree_end":30}
  ]$essential$::jsonb) x;
    IF actual IS DISTINCT FROM expected THEN RETURN false; END IF;

    SELECT jsonb_agg(x ORDER BY x) INTO actual FROM (
        SELECT to_jsonb(t) - 'id' - 'reference_version_id' - 'micro_note' x
        FROM public.astral_accidental_dignity_rules t WHERE reference_version_id = v
    ) q;
    SELECT jsonb_agg(x ORDER BY x) INTO expected FROM (
        SELECT to_jsonb(jsonb_populate_record(NULL::public.astral_accidental_dignity_rules, e))
            - 'id' - 'reference_version_id' - 'micro_note' x
        FROM jsonb_array_elements($accidental$[
    {"accidental_dignity_type_id":1,"chart_object_id":null,"condition_schema_id":1,"condition_json":{"house_modality_id":1,"house_ids":[1,4,7,10]},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":null,"house_modality_id":1,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":2,"chart_object_id":null,"condition_schema_id":1,"condition_json":{"house_modality_id":2,"house_ids":[2,5,8,11]},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":null,"house_modality_id":2,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":3,"chart_object_id":null,"condition_schema_id":1,"condition_json":{"house_modality_id":3,"house_ids":[3,6,9,12]},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":null,"house_modality_id":3,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":5,"chart_object_id":null,"condition_schema_id":2,"condition_json":{"motion_state_id":1},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":1,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":6,"chart_object_id":null,"condition_schema_id":2,"condition_json":{"motion_state_id":2},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":2,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":37,"chart_object_id":null,"condition_schema_id":2,"condition_json":{"motion_state_id":3,"absolute_speed_max_deg_per_day":0.05},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":3,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":9,"chart_object_id":null,"condition_schema_id":3,"condition_json":{"speed_relation_id":1},"astral_system_id":1,"speed_relation_id":1,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":10,"chart_object_id":null,"condition_schema_id":3,"condition_json":{"speed_relation_id":2},"astral_system_id":1,"speed_relation_id":2,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":11,"chart_object_id":null,"condition_schema_id":4,"condition_json":{"relative_chart_object_id":1,"angular_distance_min_deg":0,"angular_distance_max_deg":0.283},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":1,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":12,"chart_object_id":null,"condition_schema_id":4,"condition_json":{"relative_chart_object_id":1,"angular_distance_min_deg":0.283,"angular_distance_max_deg":8.5},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":1,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":13,"chart_object_id":null,"condition_schema_id":4,"condition_json":{"relative_chart_object_id":1,"angular_distance_min_deg":8.5,"angular_distance_max_deg":17},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":1,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":14,"chart_object_id":null,"condition_schema_id":4,"condition_json":{"relative_chart_object_id":1,"angular_distance_min_deg":17,"angular_distance_max_deg":180},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":1,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":15,"chart_object_id":null,"condition_schema_id":5,"condition_json":{"relative_chart_object_id":1,"heliacal_condition_id":1},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":1,"heliacal_condition_id":1,"horizon_position_id":null,"chart_sect_id":null,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":16,"chart_object_id":null,"condition_schema_id":5,"condition_json":{"relative_chart_object_id":1,"heliacal_condition_id":2},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":1,"heliacal_condition_id":2,"horizon_position_id":null,"chart_sect_id":null,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":17,"chart_object_id":null,"condition_schema_id":6,"condition_json":{"horizon_position_id":1,"house_ids":[7,8,9,10,11,12]},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":1,"chart_sect_id":null,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":18,"chart_object_id":null,"condition_schema_id":6,"condition_json":{"horizon_position_id":2,"house_ids":[1,2,3,4,5,6]},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":2,"chart_sect_id":null,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":19,"chart_object_id":1,"condition_schema_id":7,"condition_json":{"chart_sect_id":1},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":1,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":19,"chart_object_id":6,"condition_schema_id":7,"condition_json":{"chart_sect_id":1},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":1,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":19,"chart_object_id":7,"condition_schema_id":7,"condition_json":{"chart_sect_id":1},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":1,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":19,"chart_object_id":3,"condition_schema_id":7,"condition_json":{"chart_sect_id":3},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":3,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":19,"chart_object_id":2,"condition_schema_id":7,"condition_json":{"chart_sect_id":2},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":2,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":19,"chart_object_id":4,"condition_schema_id":7,"condition_json":{"chart_sect_id":2},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":2,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":19,"chart_object_id":5,"condition_schema_id":7,"condition_json":{"chart_sect_id":2},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":2,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":20,"chart_object_id":1,"condition_schema_id":7,"condition_json":{"chart_sect_id":2},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":2,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":20,"chart_object_id":2,"condition_schema_id":7,"condition_json":{"chart_sect_id":1},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":1,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":4,"chart_object_id":3,"condition_schema_id":8,"condition_json":{"house_id":1},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":1,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":4,"chart_object_id":2,"condition_schema_id":8,"condition_json":{"house_id":3},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":3,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":4,"chart_object_id":4,"condition_schema_id":8,"condition_json":{"house_id":5},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":5,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":4,"chart_object_id":5,"condition_schema_id":8,"condition_json":{"house_id":6},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":6,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":4,"chart_object_id":1,"condition_schema_id":8,"condition_json":{"house_id":9},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":9,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":4,"chart_object_id":6,"condition_schema_id":8,"condition_json":{"house_id":11},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":11,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":4,"chart_object_id":7,"condition_schema_id":8,"condition_json":{"house_id":12},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":12,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":38,"chart_object_id":1,"condition_schema_id":9,"condition_json":{"chart_sect_id":1,"horizon_position_id":1,"sign_gender_id":1},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":1,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":1,"chart_sect_id":1,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":38,"chart_object_id":6,"condition_schema_id":9,"condition_json":{"chart_sect_id":1,"horizon_position_id":1,"sign_gender_id":1},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":1,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":1,"chart_sect_id":1,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":38,"chart_object_id":7,"condition_schema_id":9,"condition_json":{"chart_sect_id":1,"horizon_position_id":1,"sign_gender_id":1},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":1,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":1,"chart_sect_id":1,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":38,"chart_object_id":2,"condition_schema_id":9,"condition_json":{"chart_sect_id":2,"horizon_position_id":2,"sign_gender_id":2},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":2,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":2,"chart_sect_id":2,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":38,"chart_object_id":4,"condition_schema_id":9,"condition_json":{"chart_sect_id":2,"horizon_position_id":2,"sign_gender_id":2},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":2,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":2,"chart_sect_id":2,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":38,"chart_object_id":5,"condition_schema_id":9,"condition_json":{"chart_sect_id":2,"horizon_position_id":2,"sign_gender_id":2},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":2,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":2,"chart_sect_id":2,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":21,"chart_object_id":null,"condition_schema_id":10,"condition_json":{"aspect_from_object_nature_type_id":1,"aspect_ids":[1,2,4],"max_orb_deg":6},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":1,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":22,"chart_object_id":null,"condition_schema_id":10,"condition_json":{"aspect_from_object_nature_type_id":2,"aspect_ids":[1,3,5],"max_orb_deg":6},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":2,"bounding_object_nature_type_id":null},
    {"accidental_dignity_type_id":23,"chart_object_id":null,"condition_schema_id":11,"condition_json":{"condition_operator_id":1,"bounding_object_nature_type_id":1},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":null,"condition_operator_id":1,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":1},
    {"accidental_dignity_type_id":24,"chart_object_id":null,"condition_schema_id":11,"condition_json":{"condition_operator_id":1,"bounding_object_nature_type_id":2},"astral_system_id":1,"speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":null,"condition_operator_id":1,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":2}
  ]$accidental$::jsonb) e
    ) q;
    RETURN actual IS NOT DISTINCT FROM expected;
END $$;

CREATE OR REPLACE FUNCTION public.astral_calculation_publication_valid(v integer)
RETURNS boolean LANGUAGE plpgsql STABLE AS $$
BEGIN
    IF NOT public.astral_calculation_families_valid(v) THEN RETURN false; END IF;
    IF (SELECT count(*) FROM public.astral_calculation_profiles WHERE reference_version_id = v) <> 2
       OR EXISTS (
           SELECT 1 FROM public.astral_calculation_profiles p
           JOIN public.astral_systems s ON s.id = p.astral_system_id
           WHERE p.reference_version_id = v AND
             (p.code NOT IN ('traditional', 'modern') OR p.code <> s.name
              OR p.phase_exact_deg <= 0 OR p.station_deg_per_day <= 0
              OR NOT public.astral_calculation_f64_valid(p.phase_exact_deg)
              OR NOT public.astral_calculation_f64_valid(p.station_deg_per_day)
              OR p.phase_exact_deg > 180
              OR p.max_civil_window_seconds IS NULL OR p.max_civil_window_seconds <= 0
              OR p.max_civil_window_seconds > 180000
              OR NOT p.allow_natal_definition_fallback
              OR jsonb_typeof(p.body_types) <> 'object'
              OR (SELECT count(*) FROM jsonb_each_text(p.body_types)) <> 14
              OR EXISTS (SELECT 1 FROM jsonb_each_text(p.body_types) b
                  WHERE b.key !~ '^[0-9]+$' OR b.value IS NULL OR b.value NOT IN
                    ('luminary','personal_planet','social_planet','transpersonal_planet','angle'))
              OR EXISTS (SELECT 1 FROM jsonb_each_text(p.body_types) b
                  WHERE NOT EXISTS (SELECT 1 FROM public.astral_chart_objects o WHERE o.id::text = b.key))
              OR NOT public.astral_calculation_thresholds_valid(p.intensity_thresholds, false)
              OR NOT public.astral_calculation_scores_valid(p.score_parameters)))
       OR (SELECT count(DISTINCT code) FROM public.astral_calculation_profiles
           WHERE reference_version_id = v) <> 2 THEN
        RETURN false;
    END IF;
    -- Each profile has exactly one primary domicile for every sign.
    IF EXISTS (
        SELECT 1 FROM public.astral_calculation_profiles p CROSS JOIN public.astral_signs s
        WHERE p.reference_version_id = v AND
            (SELECT count(*) FROM public.astral_object_sign_dignities d
             WHERE d.reference_version_id = v AND d.astral_system_id = p.astral_system_id
               AND d.astral_sign_id = s.id AND d.astral_dignity_type_id = 1 AND d.is_primary) <> 1
    ) OR (SELECT count(*) FROM public.astral_signs) <> 12 THEN
        RETURN false;
    END IF;
    IF EXISTS (SELECT 1 FROM public.astral_signs WHERE code IS NULL)
       OR EXISTS (
          SELECT 1 FROM public.astral_object_sign_dignities d
          JOIN public.astral_calculation_profiles p ON p.reference_version_id = d.reference_version_id
            AND p.astral_system_id = d.astral_system_id
          WHERE d.reference_version_id = v AND d.astral_dignity_type_id = 1 AND d.is_primary
            AND NOT public.astral_calculation_f64_valid(d.weight)
       ) THEN RETURN false; END IF;
    -- Essential dignities are the common classical series, independent of rulership.
    IF (SELECT count(*) FROM public.astral_essential_dignity_rules WHERE reference_version_id = v) <> 38
       OR (SELECT count(DISTINCT (chart_object_id, sign_id, essential_dignity_types_id,
                                  degree_start, degree_end))
           FROM public.astral_essential_dignity_rules WHERE reference_version_id = v) <> 38
       OR EXISTS (SELECT 1 FROM public.astral_essential_dignity_rules
                  WHERE reference_version_id = v AND astral_system_id <> 1)
       OR NOT EXISTS (SELECT 1 FROM public.astral_accidental_dignity_rules WHERE reference_version_id = v)
       OR EXISTS (SELECT 1 FROM public.astral_aspect_orb_rule_inheritance WHERE reference_version_id = v) THEN
        RETURN false;
    END IF;
    -- Every enabled aspect has its own definition and mandatory rule families.
    IF EXISTS (
        SELECT 1 FROM public.astral_calculation_profiles p
        WHERE p.reference_version_id = v AND
          (SELECT count(*) FROM public.astral_calculation_profile_aspects a WHERE a.profile_id = p.id) <> 5
    ) OR EXISTS (
        SELECT 1 FROM public.astral_calculation_profiles p
        JOIN public.astral_calculation_profile_aspects a ON a.profile_id = p.id
        WHERE p.reference_version_id = v AND (
          NOT EXISTS (SELECT 1 FROM public.astral_aspect_definitions d
            WHERE d.reference_version_id = v AND d.astral_system_id = p.astral_system_id
              AND d.aspect_id = a.aspect_id AND d.is_enabled AND d.is_major
              AND public.astral_calculation_f64_valid(d.default_orb_deg) AND d.default_orb_deg > 0)
          OR NOT EXISTS (SELECT 1 FROM public.astral_aspects x
              WHERE x.id = a.aspect_id AND x.code IS NOT NULL AND x.angle IS NOT NULL)
          OR NOT public.astral_calculation_thresholds_valid(a.intensity_thresholds, true)
          OR EXISTS (
            SELECT 1 FROM (VALUES
              ('natal','luminary','any'), ('natal','angle','any'),
              ('natal','transpersonal_planet','transpersonal_planet'),
              ('transit_to_natal','any','luminary'), ('transit_to_natal','any','angle'),
              ('transit_to_natal','any','any'), ('sky_to_sky','any','any')
            ) AS required(context, source_class, target_class)
            WHERE NOT EXISTS (
              SELECT 1 FROM public.astral_aspect_orb_rules r
              WHERE r.reference_version_id = v AND r.astral_system_id = p.astral_system_id
                AND r.aspect_id = a.aspect_id AND r.is_enabled
                AND r.calculation_context = required.context
                AND ((r.source_body_type = required.source_class AND r.target_body_type = required.target_class)
                  OR (required.context = 'natal' AND r.target_body_type = required.source_class
                      AND r.source_body_type = required.target_class))
                AND num_nonnulls(r.source_chart_object_id, r.source_astral_point_id, r.source_angle_point_id,
                                 r.target_chart_object_id, r.target_astral_point_id, r.target_angle_point_id) = 0
            )
          )
        )
    ) OR EXISTS (
        SELECT 1 FROM public.astral_aspect_orb_rules r
        JOIN public.astral_calculation_profiles p ON p.reference_version_id = r.reference_version_id
          AND p.astral_system_id = r.astral_system_id
        WHERE r.reference_version_id = v AND r.is_enabled AND (
          r.calculation_context IS NULL
          OR r.calculation_context NOT IN ('natal','transit_to_natal','sky_to_sky','any')
          OR r.source_body_type IS NULL OR r.target_body_type IS NULL
          OR r.source_body_type NOT IN ('any','planet','luminary','personal_planet','social_planet',
                                        'transpersonal_planet','angle','point')
          OR r.target_body_type NOT IN ('any','planet','luminary','personal_planet','social_planet',
                                        'transpersonal_planet','angle','point')
          OR NOT public.astral_calculation_f64_valid(r.orb_deg) OR r.orb_deg <= 0 OR r.orb_deg > 180
          OR r.priority IS NULL OR r.priority < 0
          OR r.source_astral_point_id IS NOT NULL OR r.target_astral_point_id IS NOT NULL
          OR num_nonnulls(r.source_chart_object_id, r.source_astral_point_id, r.source_angle_point_id) > 1
          OR num_nonnulls(r.target_chart_object_id, r.target_astral_point_id, r.target_angle_point_id) > 1
          OR NOT EXISTS (SELECT 1 FROM jsonb_each_text(p.body_types) b
              WHERE public.astral_calculation_endpoint_matches(p.body_types, b.key::integer,
                r.source_body_type, r.source_chart_object_id, r.source_astral_point_id, r.source_angle_point_id))
          OR NOT EXISTS (SELECT 1 FROM jsonb_each_text(p.body_types) b
              WHERE public.astral_calculation_endpoint_matches(p.body_types, b.key::integer,
                r.target_body_type, r.target_chart_object_id, r.target_astral_point_id, r.target_angle_point_id))
        )
    ) THEN
        RETURN false;
    END IF;
    -- Compare the ranking of all rules matching each supported ordered pair.
    IF EXISTS (
        WITH matches AS (
          SELECT p.id AS profile_id, a.aspect_id, ctx.context, x.key AS source_id, y.key AS target_id,
                 r.priority, (r.calculation_context = ctx.context)::integer AS context_rank,
                 num_nonnulls(r.source_chart_object_id, r.source_astral_point_id, r.source_angle_point_id,
                              r.target_chart_object_id, r.target_astral_point_id, r.target_angle_point_id) AS explicit_rank,
                 (r.source_body_type <> 'any')::integer + (r.target_body_type <> 'any')::integer AS class_rank
          FROM public.astral_calculation_profiles p
          JOIN public.astral_calculation_profile_aspects a ON a.profile_id = p.id
          CROSS JOIN LATERAL jsonb_each_text(p.body_types) x
          CROSS JOIN LATERAL jsonb_each_text(p.body_types) y
          CROSS JOIN (VALUES ('natal'),('transit_to_natal'),('sky_to_sky')) ctx(context)
          JOIN public.astral_aspect_orb_rules r ON r.reference_version_id = v
            AND r.astral_system_id = p.astral_system_id AND r.aspect_id = a.aspect_id AND r.is_enabled
            AND r.calculation_context IN (ctx.context, 'any')
          WHERE p.reference_version_id = v AND (
            (public.astral_calculation_endpoint_matches(p.body_types,x.key::integer,r.source_body_type,
                r.source_chart_object_id,r.source_astral_point_id,r.source_angle_point_id)
             AND public.astral_calculation_endpoint_matches(p.body_types,y.key::integer,r.target_body_type,
                r.target_chart_object_id,r.target_astral_point_id,r.target_angle_point_id))
            OR (ctx.context <> 'transit_to_natal'
             AND public.astral_calculation_endpoint_matches(p.body_types,y.key::integer,r.source_body_type,
                r.source_chart_object_id,r.source_astral_point_id,r.source_angle_point_id)
             AND public.astral_calculation_endpoint_matches(p.body_types,x.key::integer,r.target_body_type,
                r.target_chart_object_id,r.target_astral_point_id,r.target_angle_point_id))
          )
        )
        SELECT 1 FROM matches GROUP BY profile_id, aspect_id, context, source_id, target_id,
            context_rank, priority, explicit_rank, class_rank HAVING count(*) > 1
    ) THEN
        RETURN false;
    END IF;
    RETURN true;
EXCEPTION WHEN invalid_text_representation OR numeric_value_out_of_range THEN
    RETURN false;
END $$;

-- Check the complete published payload against the versioned seed. A modified legacy draft cannot be promoted.
DO $snapshot$
DECLARE item record; actual jsonb; expected jsonb; v integer;
BEGIN
    SELECT id INTO STRICT v FROM public.astral_reference_versions WHERE version = 'calculation_2026_v1';
    FOR item IN SELECT * FROM (VALUES
      ('astral_object_sign_dignities', $rows$[
        {"id":51,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":1,"chart_object_id":5,"astral_dignity_type_id":1,"weight":1.0,"is_primary":true},
        {"id":52,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":2,"chart_object_id":4,"astral_dignity_type_id":1,"weight":1.0,"is_primary":true},
        {"id":53,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":3,"chart_object_id":3,"astral_dignity_type_id":1,"weight":1.0,"is_primary":true},
        {"id":54,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":4,"chart_object_id":2,"astral_dignity_type_id":1,"weight":1.0,"is_primary":true},
        {"id":55,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":5,"chart_object_id":1,"astral_dignity_type_id":1,"weight":1.0,"is_primary":true},
        {"id":56,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":6,"chart_object_id":3,"astral_dignity_type_id":1,"weight":1.0,"is_primary":true},
        {"id":57,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":7,"chart_object_id":4,"astral_dignity_type_id":1,"weight":1.0,"is_primary":true},
        {"id":58,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":8,"chart_object_id":5,"astral_dignity_type_id":1,"weight":1.0,"is_primary":true},
        {"id":59,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":9,"chart_object_id":6,"astral_dignity_type_id":1,"weight":1.0,"is_primary":true},
        {"id":60,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":10,"chart_object_id":7,"astral_dignity_type_id":1,"weight":1.0,"is_primary":true},
        {"id":61,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":11,"chart_object_id":7,"astral_dignity_type_id":1,"weight":1.0,"is_primary":true},
        {"id":62,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":12,"chart_object_id":6,"astral_dignity_type_id":1,"weight":1.0,"is_primary":true},
        {"id":63,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":7,"chart_object_id":5,"astral_dignity_type_id":2,"weight":-1.0,"is_primary":true},
        {"id":64,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":8,"chart_object_id":4,"astral_dignity_type_id":2,"weight":-1.0,"is_primary":true},
        {"id":65,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":9,"chart_object_id":3,"astral_dignity_type_id":2,"weight":-1.0,"is_primary":true},
        {"id":66,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":10,"chart_object_id":2,"astral_dignity_type_id":2,"weight":-1.0,"is_primary":true},
        {"id":67,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":11,"chart_object_id":1,"astral_dignity_type_id":2,"weight":-1.0,"is_primary":true},
        {"id":68,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":12,"chart_object_id":3,"astral_dignity_type_id":2,"weight":-1.0,"is_primary":true},
        {"id":69,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":1,"chart_object_id":4,"astral_dignity_type_id":2,"weight":-1.0,"is_primary":true},
        {"id":70,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":2,"chart_object_id":5,"astral_dignity_type_id":2,"weight":-1.0,"is_primary":true},
        {"id":71,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":3,"chart_object_id":6,"astral_dignity_type_id":2,"weight":-1.0,"is_primary":true},
        {"id":72,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":4,"chart_object_id":7,"astral_dignity_type_id":2,"weight":-1.0,"is_primary":true},
        {"id":73,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":5,"chart_object_id":7,"astral_dignity_type_id":2,"weight":-1.0,"is_primary":true},
        {"id":74,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":6,"chart_object_id":6,"astral_dignity_type_id":2,"weight":-1.0,"is_primary":true},
        {"id":75,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":1,"chart_object_id":1,"astral_dignity_type_id":3,"weight":0.8,"is_primary":true},
        {"id":76,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":2,"chart_object_id":2,"astral_dignity_type_id":3,"weight":0.8,"is_primary":true},
        {"id":77,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":4,"chart_object_id":6,"astral_dignity_type_id":3,"weight":0.8,"is_primary":true},
        {"id":78,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":6,"chart_object_id":3,"astral_dignity_type_id":3,"weight":0.8,"is_primary":true},
        {"id":79,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":7,"chart_object_id":7,"astral_dignity_type_id":3,"weight":0.8,"is_primary":true},
        {"id":80,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":10,"chart_object_id":5,"astral_dignity_type_id":3,"weight":0.8,"is_primary":true},
        {"id":81,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":12,"chart_object_id":4,"astral_dignity_type_id":3,"weight":0.8,"is_primary":true},
        {"id":82,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":7,"chart_object_id":1,"astral_dignity_type_id":4,"weight":-0.8,"is_primary":true},
        {"id":83,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":8,"chart_object_id":2,"astral_dignity_type_id":4,"weight":-0.8,"is_primary":true},
        {"id":84,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":10,"chart_object_id":6,"astral_dignity_type_id":4,"weight":-0.8,"is_primary":true},
        {"id":85,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":12,"chart_object_id":3,"astral_dignity_type_id":4,"weight":-0.8,"is_primary":true},
        {"id":86,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":1,"chart_object_id":7,"astral_dignity_type_id":4,"weight":-0.8,"is_primary":true},
        {"id":87,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":4,"chart_object_id":5,"astral_dignity_type_id":4,"weight":-0.8,"is_primary":true},
        {"id":88,"reference_version_id":2,"astral_system_id":1,"astral_sign_id":6,"chart_object_id":4,"astral_dignity_type_id":4,"weight":-0.8,"is_primary":true},
        {"id":89,"reference_version_id":2,"astral_system_id":2,"astral_sign_id":8,"chart_object_id":10,"astral_dignity_type_id":1,"weight":1.0,"is_primary":true},
        {"id":90,"reference_version_id":2,"astral_system_id":2,"astral_sign_id":11,"chart_object_id":8,"astral_dignity_type_id":1,"weight":1.0,"is_primary":true},
        {"id":91,"reference_version_id":2,"astral_system_id":2,"astral_sign_id":12,"chart_object_id":9,"astral_dignity_type_id":1,"weight":1.0,"is_primary":true},
        {"id":92,"reference_version_id":2,"astral_system_id":2,"astral_sign_id":2,"chart_object_id":10,"astral_dignity_type_id":2,"weight":-1.0,"is_primary":true},
        {"id":93,"reference_version_id":2,"astral_system_id":2,"astral_sign_id":5,"chart_object_id":8,"astral_dignity_type_id":2,"weight":-1.0,"is_primary":true},
        {"id":94,"reference_version_id":2,"astral_system_id":2,"astral_sign_id":6,"chart_object_id":9,"astral_dignity_type_id":2,"weight":-1.0,"is_primary":true},
        {"id":95,"reference_version_id":2,"astral_system_id":2,"astral_sign_id":11,"chart_object_id":8,"astral_dignity_type_id":3,"weight":0.8,"is_primary":false},
        {"id":96,"reference_version_id":2,"astral_system_id":2,"astral_sign_id":8,"chart_object_id":9,"astral_dignity_type_id":3,"weight":0.8,"is_primary":false},
        {"id":97,"reference_version_id":2,"astral_system_id":2,"astral_sign_id":5,"chart_object_id":10,"astral_dignity_type_id":3,"weight":0.8,"is_primary":false},
        {"id":98,"reference_version_id":2,"astral_system_id":2,"astral_sign_id":5,"chart_object_id":8,"astral_dignity_type_id":4,"weight":-0.8,"is_primary":false},
        {"id":99,"reference_version_id":2,"astral_system_id":2,"astral_sign_id":2,"chart_object_id":9,"astral_dignity_type_id":4,"weight":-0.8,"is_primary":false},
        {"id":100,"reference_version_id":2,"astral_system_id":2,"astral_sign_id":11,"chart_object_id":10,"astral_dignity_type_id":4,"weight":-0.8,"is_primary":false},
        {"id":101,"reference_version_id":2,"astral_system_id":2,"astral_sign_id":1,"chart_object_id":5,"astral_dignity_type_id":1,"weight":1.0,"is_primary":true},
        {"id":102,"reference_version_id":2,"astral_system_id":2,"astral_sign_id":2,"chart_object_id":4,"astral_dignity_type_id":1,"weight":1.0,"is_primary":true},
        {"id":103,"reference_version_id":2,"astral_system_id":2,"astral_sign_id":3,"chart_object_id":3,"astral_dignity_type_id":1,"weight":1.0,"is_primary":true},
        {"id":104,"reference_version_id":2,"astral_system_id":2,"astral_sign_id":4,"chart_object_id":2,"astral_dignity_type_id":1,"weight":1.0,"is_primary":true},
        {"id":105,"reference_version_id":2,"astral_system_id":2,"astral_sign_id":5,"chart_object_id":1,"astral_dignity_type_id":1,"weight":1.0,"is_primary":true},
        {"id":106,"reference_version_id":2,"astral_system_id":2,"astral_sign_id":6,"chart_object_id":3,"astral_dignity_type_id":1,"weight":1.0,"is_primary":true},
        {"id":107,"reference_version_id":2,"astral_system_id":2,"astral_sign_id":7,"chart_object_id":4,"astral_dignity_type_id":1,"weight":1.0,"is_primary":true},
        {"id":108,"reference_version_id":2,"astral_system_id":2,"astral_sign_id":9,"chart_object_id":6,"astral_dignity_type_id":1,"weight":1.0,"is_primary":true},
        {"id":109,"reference_version_id":2,"astral_system_id":2,"astral_sign_id":10,"chart_object_id":7,"astral_dignity_type_id":1,"weight":1.0,"is_primary":true}
    ]$rows$::jsonb),
      ('astral_aspect_definitions', $rows$[
        {"id":81,"reference_version_id":2,"aspect_id":1,"astral_system_id":2,"is_enabled":true,"is_major":true,"is_minor":false,"default_orb_deg":8.0,"display_priority":100,"interpretation_weight":1.5,"scoring_weight":1.5,"micro_note":"Major aspect of fusion, emphasis and intensification."},
        {"id":82,"reference_version_id":2,"aspect_id":5,"astral_system_id":2,"is_enabled":true,"is_major":true,"is_minor":false,"default_orb_deg":8.0,"display_priority":95,"interpretation_weight":1.35,"scoring_weight":1.35,"micro_note":"Major aspect of polarity, confrontation and rebalancing."},
        {"id":83,"reference_version_id":2,"aspect_id":3,"astral_system_id":2,"is_enabled":true,"is_major":true,"is_minor":false,"default_orb_deg":6.0,"display_priority":90,"interpretation_weight":1.25,"scoring_weight":1.25,"micro_note":"Major dynamic aspect of friction, pressure and activation."},
        {"id":84,"reference_version_id":2,"aspect_id":4,"astral_system_id":2,"is_enabled":true,"is_major":true,"is_minor":false,"default_orb_deg":6.0,"display_priority":85,"interpretation_weight":1.0,"scoring_weight":1.0,"micro_note":"Major harmonious aspect of flow, ease and integration."},
        {"id":85,"reference_version_id":2,"aspect_id":2,"astral_system_id":2,"is_enabled":true,"is_major":true,"is_minor":false,"default_orb_deg":4.0,"display_priority":80,"interpretation_weight":0.8,"scoring_weight":0.8,"micro_note":"Major supportive aspect of opportunity and cooperation."},
        {"id":86,"reference_version_id":2,"aspect_id":10,"astral_system_id":2,"is_enabled":true,"is_major":false,"is_minor":true,"default_orb_deg":3.0,"display_priority":60,"interpretation_weight":0.65,"scoring_weight":0.35,"micro_note":"Minor adjustment aspect requiring adaptation between incompatible principles."},
        {"id":87,"reference_version_id":2,"aspect_id":7,"astral_system_id":2,"is_enabled":true,"is_major":false,"is_minor":true,"default_orb_deg":2.0,"display_priority":45,"interpretation_weight":0.45,"scoring_weight":0.25,"micro_note":"Minor friction aspect indicating irritation, pressure or low-grade tension."},
        {"id":88,"reference_version_id":2,"aspect_id":9,"astral_system_id":2,"is_enabled":true,"is_major":false,"is_minor":true,"default_orb_deg":2.0,"display_priority":44,"interpretation_weight":0.45,"scoring_weight":0.25,"micro_note":"Minor dynamic aspect indicating accumulated tension or indirect pressure."},
        {"id":89,"reference_version_id":2,"aspect_id":6,"astral_system_id":2,"is_enabled":true,"is_major":false,"is_minor":true,"default_orb_deg":2.0,"display_priority":40,"interpretation_weight":0.35,"scoring_weight":0.15,"micro_note":"Minor aspect of subtle adjustment, proximity and emerging connection."},
        {"id":90,"reference_version_id":2,"aspect_id":8,"astral_system_id":2,"is_enabled":true,"is_major":false,"is_minor":true,"default_orb_deg":2.0,"display_priority":35,"interpretation_weight":0.4,"scoring_weight":0.1,"micro_note":"Creative minor aspect associated with talent, patterning and intentional expression."},
        {"id":91,"reference_version_id":2,"aspect_id":11,"astral_system_id":2,"is_enabled":true,"is_major":false,"is_minor":true,"default_orb_deg":2.0,"display_priority":34,"interpretation_weight":0.35,"scoring_weight":0.1,"micro_note":"Creative minor aspect refining talent, design and symbolic intelligence."},
        {"id":92,"reference_version_id":2,"aspect_id":12,"astral_system_id":2,"is_enabled":false,"is_major":false,"is_minor":true,"default_orb_deg":1.0,"display_priority":20,"interpretation_weight":0.25,"scoring_weight":0.0,"micro_note":"Advanced symbolic aspect, disabled by default for public V1."},
        {"id":93,"reference_version_id":2,"aspect_id":13,"astral_system_id":2,"is_enabled":false,"is_major":false,"is_minor":true,"default_orb_deg":1.0,"display_priority":19,"interpretation_weight":0.25,"scoring_weight":0.0,"micro_note":"Advanced symbolic aspect, disabled by default for public V1."},
        {"id":94,"reference_version_id":2,"aspect_id":14,"astral_system_id":2,"is_enabled":false,"is_major":false,"is_minor":true,"default_orb_deg":1.0,"display_priority":18,"interpretation_weight":0.25,"scoring_weight":0.0,"micro_note":"Advanced symbolic aspect, disabled by default for public V1."},
        {"id":95,"reference_version_id":2,"aspect_id":15,"astral_system_id":2,"is_enabled":false,"is_major":false,"is_minor":true,"default_orb_deg":1.0,"display_priority":17,"interpretation_weight":0.25,"scoring_weight":0.0,"micro_note":"Advanced spiritual or harmonic aspect, disabled by default for public V1."},
        {"id":96,"reference_version_id":2,"aspect_id":16,"astral_system_id":2,"is_enabled":false,"is_major":false,"is_minor":true,"default_orb_deg":1.0,"display_priority":16,"interpretation_weight":0.25,"scoring_weight":0.0,"micro_note":"Advanced spiritual or harmonic aspect, disabled by default for public V1."},
        {"id":97,"reference_version_id":2,"aspect_id":17,"astral_system_id":2,"is_enabled":false,"is_major":false,"is_minor":true,"default_orb_deg":1.0,"display_priority":15,"interpretation_weight":0.25,"scoring_weight":0.0,"micro_note":"Advanced spiritual or harmonic aspect, disabled by default for public V1."},
        {"id":98,"reference_version_id":2,"aspect_id":18,"astral_system_id":2,"is_enabled":false,"is_major":false,"is_minor":true,"default_orb_deg":1.0,"display_priority":14,"interpretation_weight":0.25,"scoring_weight":0.0,"micro_note":"Advanced creative harmonic aspect, disabled by default for public V1."},
        {"id":99,"reference_version_id":2,"aspect_id":19,"astral_system_id":2,"is_enabled":false,"is_major":false,"is_minor":true,"default_orb_deg":1.0,"display_priority":13,"interpretation_weight":0.25,"scoring_weight":0.0,"micro_note":"Advanced creative harmonic aspect, disabled by default for public V1."},
        {"id":100,"reference_version_id":2,"aspect_id":20,"astral_system_id":2,"is_enabled":false,"is_major":false,"is_minor":true,"default_orb_deg":1.5,"display_priority":12,"interpretation_weight":0.3,"scoring_weight":0.0,"micro_note":"Advanced obsessive or intensifying minor aspect, disabled by default for public V1."},
        {"id":101,"reference_version_id":2,"aspect_id":1,"astral_system_id":1,"is_enabled":true,"is_major":true,"is_minor":false,"default_orb_deg":8.0,"display_priority":100,"interpretation_weight":1.5,"scoring_weight":1.5,"micro_note":"Configured as a major operative contact in the application, although conjunction has a distinct status in older aspect doctrine."},
        {"id":102,"reference_version_id":2,"aspect_id":5,"astral_system_id":1,"is_enabled":true,"is_major":true,"is_minor":false,"default_orb_deg":8.0,"display_priority":95,"interpretation_weight":1.35,"scoring_weight":1.35,"micro_note":"Major Ptolemaic aspect of polarity."},
        {"id":103,"reference_version_id":2,"aspect_id":3,"astral_system_id":1,"is_enabled":true,"is_major":true,"is_minor":false,"default_orb_deg":6.0,"display_priority":90,"interpretation_weight":1.25,"scoring_weight":1.25,"micro_note":"Major Ptolemaic aspect of tension."},
        {"id":104,"reference_version_id":2,"aspect_id":4,"astral_system_id":1,"is_enabled":true,"is_major":true,"is_minor":false,"default_orb_deg":6.0,"display_priority":85,"interpretation_weight":1.0,"scoring_weight":1.0,"micro_note":"Major Ptolemaic aspect of harmony."},
        {"id":105,"reference_version_id":2,"aspect_id":2,"astral_system_id":1,"is_enabled":true,"is_major":true,"is_minor":false,"default_orb_deg":4.0,"display_priority":80,"interpretation_weight":0.8,"scoring_weight":0.8,"micro_note":"Major Ptolemaic aspect of moderate support."},
        {"id":106,"reference_version_id":2,"aspect_id":6,"astral_system_id":1,"is_enabled":false,"is_major":false,"is_minor":true,"default_orb_deg":null,"display_priority":null,"interpretation_weight":0.0,"scoring_weight":0.0,"micro_note":"Disabled for this astrological system."},
        {"id":107,"reference_version_id":2,"aspect_id":7,"astral_system_id":1,"is_enabled":false,"is_major":false,"is_minor":true,"default_orb_deg":null,"display_priority":null,"interpretation_weight":0.0,"scoring_weight":0.0,"micro_note":"Disabled for this astrological system."},
        {"id":108,"reference_version_id":2,"aspect_id":8,"astral_system_id":1,"is_enabled":false,"is_major":false,"is_minor":true,"default_orb_deg":null,"display_priority":null,"interpretation_weight":0.0,"scoring_weight":0.0,"micro_note":"Disabled for this astrological system."},
        {"id":109,"reference_version_id":2,"aspect_id":9,"astral_system_id":1,"is_enabled":false,"is_major":false,"is_minor":true,"default_orb_deg":null,"display_priority":null,"interpretation_weight":0.0,"scoring_weight":0.0,"micro_note":"Disabled for this astrological system."},
        {"id":110,"reference_version_id":2,"aspect_id":10,"astral_system_id":1,"is_enabled":false,"is_major":false,"is_minor":true,"default_orb_deg":null,"display_priority":null,"interpretation_weight":0.0,"scoring_weight":0.0,"micro_note":"Disabled for this astrological system."},
        {"id":111,"reference_version_id":2,"aspect_id":11,"astral_system_id":1,"is_enabled":false,"is_major":false,"is_minor":true,"default_orb_deg":null,"display_priority":null,"interpretation_weight":0.0,"scoring_weight":0.0,"micro_note":"Disabled for this astrological system."},
        {"id":112,"reference_version_id":2,"aspect_id":12,"astral_system_id":1,"is_enabled":false,"is_major":false,"is_minor":true,"default_orb_deg":null,"display_priority":null,"interpretation_weight":0.0,"scoring_weight":0.0,"micro_note":"Disabled for this astrological system."},
        {"id":113,"reference_version_id":2,"aspect_id":13,"astral_system_id":1,"is_enabled":false,"is_major":false,"is_minor":true,"default_orb_deg":null,"display_priority":null,"interpretation_weight":0.0,"scoring_weight":0.0,"micro_note":"Disabled for this astrological system."},
        {"id":114,"reference_version_id":2,"aspect_id":14,"astral_system_id":1,"is_enabled":false,"is_major":false,"is_minor":true,"default_orb_deg":null,"display_priority":null,"interpretation_weight":0.0,"scoring_weight":0.0,"micro_note":"Disabled for this astrological system."},
        {"id":115,"reference_version_id":2,"aspect_id":15,"astral_system_id":1,"is_enabled":false,"is_major":false,"is_minor":true,"default_orb_deg":null,"display_priority":null,"interpretation_weight":0.0,"scoring_weight":0.0,"micro_note":"Disabled for this astrological system."},
        {"id":116,"reference_version_id":2,"aspect_id":16,"astral_system_id":1,"is_enabled":false,"is_major":false,"is_minor":true,"default_orb_deg":null,"display_priority":null,"interpretation_weight":0.0,"scoring_weight":0.0,"micro_note":"Disabled for this astrological system."},
        {"id":117,"reference_version_id":2,"aspect_id":17,"astral_system_id":1,"is_enabled":false,"is_major":false,"is_minor":true,"default_orb_deg":null,"display_priority":null,"interpretation_weight":0.0,"scoring_weight":0.0,"micro_note":"Disabled for this astrological system."},
        {"id":118,"reference_version_id":2,"aspect_id":18,"astral_system_id":1,"is_enabled":false,"is_major":false,"is_minor":true,"default_orb_deg":null,"display_priority":null,"interpretation_weight":0.0,"scoring_weight":0.0,"micro_note":"Disabled for this astrological system."},
        {"id":119,"reference_version_id":2,"aspect_id":19,"astral_system_id":1,"is_enabled":false,"is_major":false,"is_minor":true,"default_orb_deg":null,"display_priority":null,"interpretation_weight":0.0,"scoring_weight":0.0,"micro_note":"Disabled for this astrological system."},
        {"id":120,"reference_version_id":2,"aspect_id":20,"astral_system_id":1,"is_enabled":false,"is_major":false,"is_minor":true,"default_orb_deg":null,"display_priority":null,"interpretation_weight":0.0,"scoring_weight":0.0,"micro_note":"Disabled for this astrological system."}
    ]$rows$::jsonb),
      ('astral_aspect_orb_rules', $rows$[
        {"id":80,"reference_version_id":2,"astral_system_id":2,"aspect_id":1,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"luminary","target_body_type":"any","orb_deg":10.0,"priority":900,"is_enabled":true,"micro_note":"Wider natal orb when a luminary is involved."},
        {"id":81,"reference_version_id":2,"astral_system_id":2,"aspect_id":5,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"luminary","target_body_type":"any","orb_deg":10.0,"priority":900,"is_enabled":true,"micro_note":"Wider natal orb when a luminary is involved."},
        {"id":82,"reference_version_id":2,"astral_system_id":2,"aspect_id":3,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"luminary","target_body_type":"any","orb_deg":8.0,"priority":900,"is_enabled":true,"micro_note":"Luminary squares remain highly visible in natal interpretation."},
        {"id":83,"reference_version_id":2,"astral_system_id":2,"aspect_id":4,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"luminary","target_body_type":"any","orb_deg":8.0,"priority":900,"is_enabled":true,"micro_note":"Luminary trines receive a wider natal orb."},
        {"id":84,"reference_version_id":2,"astral_system_id":2,"aspect_id":2,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"luminary","target_body_type":"any","orb_deg":5.0,"priority":900,"is_enabled":true,"micro_note":"Luminary sextiles receive a moderate widening."},
        {"id":85,"reference_version_id":2,"astral_system_id":2,"aspect_id":1,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"angle","target_body_type":"any","orb_deg":6.0,"priority":850,"is_enabled":true,"micro_note":"Aspects involving ASC, DSC, MC or IC use a dedicated angular orb."},
        {"id":86,"reference_version_id":2,"astral_system_id":2,"aspect_id":5,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"angle","target_body_type":"any","orb_deg":6.0,"priority":850,"is_enabled":true,"micro_note":"Angular oppositions are treated as structurally important."},
        {"id":87,"reference_version_id":2,"astral_system_id":2,"aspect_id":3,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"angle","target_body_type":"any","orb_deg":5.0,"priority":850,"is_enabled":true,"micro_note":"Angular squares receive a dedicated orb."},
        {"id":88,"reference_version_id":2,"astral_system_id":2,"aspect_id":4,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"angle","target_body_type":"any","orb_deg":5.0,"priority":850,"is_enabled":true,"micro_note":"Angular trines receive a dedicated orb."},
        {"id":89,"reference_version_id":2,"astral_system_id":2,"aspect_id":2,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"angle","target_body_type":"any","orb_deg":4.0,"priority":850,"is_enabled":true,"micro_note":"Angular sextiles receive a dedicated orb."},
        {"id":90,"reference_version_id":2,"astral_system_id":2,"aspect_id":1,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"transpersonal_planet","target_body_type":"transpersonal_planet","orb_deg":4.0,"priority":700,"is_enabled":true,"micro_note":"Reduced natal orb for slow collective planet pairs."},
        {"id":91,"reference_version_id":2,"astral_system_id":2,"aspect_id":5,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"transpersonal_planet","target_body_type":"transpersonal_planet","orb_deg":4.0,"priority":700,"is_enabled":true,"micro_note":"Reduced natal orb for slow collective planet pairs."},
        {"id":92,"reference_version_id":2,"astral_system_id":2,"aspect_id":3,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"transpersonal_planet","target_body_type":"transpersonal_planet","orb_deg":3.0,"priority":700,"is_enabled":true,"micro_note":"Reduced natal orb for slow collective planet pairs."},
        {"id":93,"reference_version_id":2,"astral_system_id":2,"aspect_id":4,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"transpersonal_planet","target_body_type":"transpersonal_planet","orb_deg":3.0,"priority":700,"is_enabled":true,"micro_note":"Reduced natal orb for slow collective planet pairs."},
        {"id":94,"reference_version_id":2,"astral_system_id":2,"aspect_id":2,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"transpersonal_planet","target_body_type":"transpersonal_planet","orb_deg":2.0,"priority":700,"is_enabled":true,"micro_note":"Reduced natal orb for slow collective planet pairs."},
        {"id":95,"reference_version_id":2,"astral_system_id":2,"aspect_id":10,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"luminary","target_body_type":"any","orb_deg":3.5,"priority":600,"is_enabled":true,"micro_note":"Slightly wider quincunx orb when a luminary is involved."},
        {"id":96,"reference_version_id":2,"astral_system_id":2,"aspect_id":6,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"luminary","target_body_type":"any","orb_deg":2.5,"priority":600,"is_enabled":true,"micro_note":"Minor luminary adjustment aspect."},
        {"id":97,"reference_version_id":2,"astral_system_id":2,"aspect_id":7,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"luminary","target_body_type":"any","orb_deg":2.5,"priority":600,"is_enabled":true,"micro_note":"Minor luminary friction aspect."},
        {"id":98,"reference_version_id":2,"astral_system_id":2,"aspect_id":9,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"luminary","target_body_type":"any","orb_deg":2.5,"priority":600,"is_enabled":true,"micro_note":"Minor luminary tension aspect."},
        {"id":99,"reference_version_id":2,"astral_system_id":2,"aspect_id":1,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"transit_to_natal","source_body_type":"any","target_body_type":"luminary","orb_deg":3.0,"priority":500,"is_enabled":true,"micro_note":"Transit to natal luminary receives a wider predictive orb."},
        {"id":100,"reference_version_id":2,"astral_system_id":2,"aspect_id":5,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"transit_to_natal","source_body_type":"any","target_body_type":"luminary","orb_deg":3.0,"priority":500,"is_enabled":true,"micro_note":"Transit to natal luminary receives a wider predictive orb."},
        {"id":101,"reference_version_id":2,"astral_system_id":2,"aspect_id":3,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"transit_to_natal","source_body_type":"any","target_body_type":"luminary","orb_deg":2.5,"priority":500,"is_enabled":true,"micro_note":"Transit square to natal luminary receives a wider predictive orb."},
        {"id":102,"reference_version_id":2,"astral_system_id":2,"aspect_id":4,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"transit_to_natal","source_body_type":"any","target_body_type":"luminary","orb_deg":2.5,"priority":500,"is_enabled":true,"micro_note":"Transit trine to natal luminary receives a wider predictive orb."},
        {"id":103,"reference_version_id":2,"astral_system_id":2,"aspect_id":2,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"transit_to_natal","source_body_type":"any","target_body_type":"luminary","orb_deg":2.0,"priority":500,"is_enabled":true,"micro_note":"Transit sextile to natal luminary receives a moderate predictive orb."},
        {"id":104,"reference_version_id":2,"astral_system_id":2,"aspect_id":1,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"transit_to_natal","source_body_type":"any","target_body_type":"angle","orb_deg":2.5,"priority":480,"is_enabled":true,"micro_note":"Transit to natal angle receives a dedicated predictive orb."},
        {"id":105,"reference_version_id":2,"astral_system_id":2,"aspect_id":5,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"transit_to_natal","source_body_type":"any","target_body_type":"angle","orb_deg":2.5,"priority":480,"is_enabled":true,"micro_note":"Transit to natal angle receives a dedicated predictive orb."},
        {"id":106,"reference_version_id":2,"astral_system_id":2,"aspect_id":3,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"transit_to_natal","source_body_type":"any","target_body_type":"angle","orb_deg":2.0,"priority":480,"is_enabled":true,"micro_note":"Transit square to natal angle receives a dedicated predictive orb."},
        {"id":107,"reference_version_id":2,"astral_system_id":2,"aspect_id":4,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"transit_to_natal","source_body_type":"any","target_body_type":"angle","orb_deg":2.0,"priority":480,"is_enabled":true,"micro_note":"Transit trine to natal angle receives a dedicated predictive orb."},
        {"id":108,"reference_version_id":2,"astral_system_id":2,"aspect_id":2,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"transit_to_natal","source_body_type":"any","target_body_type":"angle","orb_deg":1.5,"priority":480,"is_enabled":true,"micro_note":"Transit sextile to natal angle receives a dedicated predictive orb."},
        {"id":109,"reference_version_id":2,"astral_system_id":2,"aspect_id":1,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"sky_to_sky","source_body_type":"any","target_body_type":"any","orb_deg":1.5,"priority":300,"is_enabled":true,"micro_note":"Display-only sky-to-sky aspect orb."},
        {"id":110,"reference_version_id":2,"astral_system_id":2,"aspect_id":5,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"sky_to_sky","source_body_type":"any","target_body_type":"any","orb_deg":1.5,"priority":300,"is_enabled":true,"micro_note":"Display-only sky-to-sky aspect orb."},
        {"id":111,"reference_version_id":2,"astral_system_id":2,"aspect_id":3,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"sky_to_sky","source_body_type":"any","target_body_type":"any","orb_deg":1.2,"priority":300,"is_enabled":true,"micro_note":"Display-only sky-to-sky aspect orb."},
        {"id":112,"reference_version_id":2,"astral_system_id":2,"aspect_id":4,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"sky_to_sky","source_body_type":"any","target_body_type":"any","orb_deg":1.2,"priority":300,"is_enabled":true,"micro_note":"Display-only sky-to-sky aspect orb."},
        {"id":113,"reference_version_id":2,"astral_system_id":2,"aspect_id":2,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"sky_to_sky","source_body_type":"any","target_body_type":"any","orb_deg":1.0,"priority":300,"is_enabled":true,"micro_note":"Display-only sky-to-sky aspect orb."},
        {"id":114,"reference_version_id":2,"astral_system_id":1,"aspect_id":1,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"luminary","target_body_type":"any","orb_deg":10.0,"priority":900,"is_enabled":true,"micro_note":"Wider natal orb when a luminary is involved."},
        {"id":115,"reference_version_id":2,"astral_system_id":1,"aspect_id":5,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"luminary","target_body_type":"any","orb_deg":10.0,"priority":900,"is_enabled":true,"micro_note":"Wider natal orb when a luminary is involved."},
        {"id":116,"reference_version_id":2,"astral_system_id":1,"aspect_id":3,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"luminary","target_body_type":"any","orb_deg":8.0,"priority":900,"is_enabled":true,"micro_note":"Luminary squares remain highly visible in natal interpretation."},
        {"id":117,"reference_version_id":2,"astral_system_id":1,"aspect_id":4,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"luminary","target_body_type":"any","orb_deg":8.0,"priority":900,"is_enabled":true,"micro_note":"Luminary trines receive a wider natal orb."},
        {"id":118,"reference_version_id":2,"astral_system_id":1,"aspect_id":2,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"luminary","target_body_type":"any","orb_deg":5.0,"priority":900,"is_enabled":true,"micro_note":"Luminary sextiles receive a moderate widening."},
        {"id":119,"reference_version_id":2,"astral_system_id":1,"aspect_id":1,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"angle","target_body_type":"any","orb_deg":6.0,"priority":850,"is_enabled":true,"micro_note":"Aspects involving ASC, DSC, MC or IC use a dedicated angular orb."},
        {"id":120,"reference_version_id":2,"astral_system_id":1,"aspect_id":5,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"angle","target_body_type":"any","orb_deg":6.0,"priority":850,"is_enabled":true,"micro_note":"Angular oppositions are treated as structurally important."},
        {"id":121,"reference_version_id":2,"astral_system_id":1,"aspect_id":3,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"angle","target_body_type":"any","orb_deg":5.0,"priority":850,"is_enabled":true,"micro_note":"Angular squares receive a dedicated orb."},
        {"id":122,"reference_version_id":2,"astral_system_id":1,"aspect_id":4,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"angle","target_body_type":"any","orb_deg":5.0,"priority":850,"is_enabled":true,"micro_note":"Angular trines receive a dedicated orb."},
        {"id":123,"reference_version_id":2,"astral_system_id":1,"aspect_id":2,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"angle","target_body_type":"any","orb_deg":4.0,"priority":850,"is_enabled":true,"micro_note":"Angular sextiles receive a dedicated orb."},
        {"id":124,"reference_version_id":2,"astral_system_id":1,"aspect_id":1,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"transpersonal_planet","target_body_type":"transpersonal_planet","orb_deg":4.0,"priority":700,"is_enabled":true,"micro_note":"Reduced natal orb for slow collective planet pairs."},
        {"id":125,"reference_version_id":2,"astral_system_id":1,"aspect_id":5,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"transpersonal_planet","target_body_type":"transpersonal_planet","orb_deg":4.0,"priority":700,"is_enabled":true,"micro_note":"Reduced natal orb for slow collective planet pairs."},
        {"id":126,"reference_version_id":2,"astral_system_id":1,"aspect_id":3,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"transpersonal_planet","target_body_type":"transpersonal_planet","orb_deg":3.0,"priority":700,"is_enabled":true,"micro_note":"Reduced natal orb for slow collective planet pairs."},
        {"id":127,"reference_version_id":2,"astral_system_id":1,"aspect_id":4,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"transpersonal_planet","target_body_type":"transpersonal_planet","orb_deg":3.0,"priority":700,"is_enabled":true,"micro_note":"Reduced natal orb for slow collective planet pairs."},
        {"id":128,"reference_version_id":2,"astral_system_id":1,"aspect_id":2,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"transpersonal_planet","target_body_type":"transpersonal_planet","orb_deg":2.0,"priority":700,"is_enabled":true,"micro_note":"Reduced natal orb for slow collective planet pairs."},
        {"id":129,"reference_version_id":2,"astral_system_id":1,"aspect_id":10,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"luminary","target_body_type":"any","orb_deg":3.5,"priority":600,"is_enabled":true,"micro_note":"Slightly wider quincunx orb when a luminary is involved."},
        {"id":130,"reference_version_id":2,"astral_system_id":1,"aspect_id":6,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"luminary","target_body_type":"any","orb_deg":2.5,"priority":600,"is_enabled":true,"micro_note":"Minor luminary adjustment aspect."},
        {"id":131,"reference_version_id":2,"astral_system_id":1,"aspect_id":7,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"luminary","target_body_type":"any","orb_deg":2.5,"priority":600,"is_enabled":true,"micro_note":"Minor luminary friction aspect."},
        {"id":132,"reference_version_id":2,"astral_system_id":1,"aspect_id":9,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"natal","source_body_type":"luminary","target_body_type":"any","orb_deg":2.5,"priority":600,"is_enabled":true,"micro_note":"Minor luminary tension aspect."},
        {"id":133,"reference_version_id":2,"astral_system_id":1,"aspect_id":1,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"transit_to_natal","source_body_type":"any","target_body_type":"luminary","orb_deg":3.0,"priority":500,"is_enabled":true,"micro_note":"Transit to natal luminary receives a wider predictive orb."},
        {"id":134,"reference_version_id":2,"astral_system_id":1,"aspect_id":5,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"transit_to_natal","source_body_type":"any","target_body_type":"luminary","orb_deg":3.0,"priority":500,"is_enabled":true,"micro_note":"Transit to natal luminary receives a wider predictive orb."},
        {"id":135,"reference_version_id":2,"astral_system_id":1,"aspect_id":3,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"transit_to_natal","source_body_type":"any","target_body_type":"luminary","orb_deg":2.5,"priority":500,"is_enabled":true,"micro_note":"Transit square to natal luminary receives a wider predictive orb."},
        {"id":136,"reference_version_id":2,"astral_system_id":1,"aspect_id":4,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"transit_to_natal","source_body_type":"any","target_body_type":"luminary","orb_deg":2.5,"priority":500,"is_enabled":true,"micro_note":"Transit trine to natal luminary receives a wider predictive orb."},
        {"id":137,"reference_version_id":2,"astral_system_id":1,"aspect_id":2,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"transit_to_natal","source_body_type":"any","target_body_type":"luminary","orb_deg":2.0,"priority":500,"is_enabled":true,"micro_note":"Transit sextile to natal luminary receives a moderate predictive orb."},
        {"id":138,"reference_version_id":2,"astral_system_id":1,"aspect_id":1,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"transit_to_natal","source_body_type":"any","target_body_type":"angle","orb_deg":2.5,"priority":480,"is_enabled":true,"micro_note":"Transit to natal angle receives a dedicated predictive orb."},
        {"id":139,"reference_version_id":2,"astral_system_id":1,"aspect_id":5,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"transit_to_natal","source_body_type":"any","target_body_type":"angle","orb_deg":2.5,"priority":480,"is_enabled":true,"micro_note":"Transit to natal angle receives a dedicated predictive orb."},
        {"id":140,"reference_version_id":2,"astral_system_id":1,"aspect_id":3,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"transit_to_natal","source_body_type":"any","target_body_type":"angle","orb_deg":2.0,"priority":480,"is_enabled":true,"micro_note":"Transit square to natal angle receives a dedicated predictive orb."},
        {"id":141,"reference_version_id":2,"astral_system_id":1,"aspect_id":4,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"transit_to_natal","source_body_type":"any","target_body_type":"angle","orb_deg":2.0,"priority":480,"is_enabled":true,"micro_note":"Transit trine to natal angle receives a dedicated predictive orb."},
        {"id":142,"reference_version_id":2,"astral_system_id":1,"aspect_id":2,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"transit_to_natal","source_body_type":"any","target_body_type":"angle","orb_deg":1.5,"priority":480,"is_enabled":true,"micro_note":"Transit sextile to natal angle receives a dedicated predictive orb."},
        {"id":143,"reference_version_id":2,"astral_system_id":1,"aspect_id":1,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"sky_to_sky","source_body_type":"any","target_body_type":"any","orb_deg":1.5,"priority":300,"is_enabled":true,"micro_note":"Display-only sky-to-sky aspect orb."},
        {"id":144,"reference_version_id":2,"astral_system_id":1,"aspect_id":5,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"sky_to_sky","source_body_type":"any","target_body_type":"any","orb_deg":1.5,"priority":300,"is_enabled":true,"micro_note":"Display-only sky-to-sky aspect orb."},
        {"id":145,"reference_version_id":2,"astral_system_id":1,"aspect_id":3,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"sky_to_sky","source_body_type":"any","target_body_type":"any","orb_deg":1.2,"priority":300,"is_enabled":true,"micro_note":"Display-only sky-to-sky aspect orb."},
        {"id":146,"reference_version_id":2,"astral_system_id":1,"aspect_id":4,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"sky_to_sky","source_body_type":"any","target_body_type":"any","orb_deg":1.2,"priority":300,"is_enabled":true,"micro_note":"Display-only sky-to-sky aspect orb."},
        {"id":147,"reference_version_id":2,"astral_system_id":1,"aspect_id":2,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"sky_to_sky","source_body_type":"any","target_body_type":"any","orb_deg":1.0,"priority":300,"is_enabled":true,"micro_note":"Display-only sky-to-sky aspect orb."},
        {"id":148,"reference_version_id":2,"astral_system_id":2,"aspect_id":1,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"transit_to_natal","source_body_type":"any","target_body_type":"any","orb_deg":2.0,"priority":100,"is_enabled":true,"micro_note":"General transit-to-natal limit for this calculation profile."},
        {"id":149,"reference_version_id":2,"astral_system_id":2,"aspect_id":5,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"transit_to_natal","source_body_type":"any","target_body_type":"any","orb_deg":2.0,"priority":100,"is_enabled":true,"micro_note":"General transit-to-natal limit for this calculation profile."},
        {"id":150,"reference_version_id":2,"astral_system_id":2,"aspect_id":3,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"transit_to_natal","source_body_type":"any","target_body_type":"any","orb_deg":1.5,"priority":100,"is_enabled":true,"micro_note":"General transit-to-natal limit for this calculation profile."},
        {"id":151,"reference_version_id":2,"astral_system_id":2,"aspect_id":4,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"transit_to_natal","source_body_type":"any","target_body_type":"any","orb_deg":1.5,"priority":100,"is_enabled":true,"micro_note":"General transit-to-natal limit for this calculation profile."},
        {"id":152,"reference_version_id":2,"astral_system_id":2,"aspect_id":2,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"transit_to_natal","source_body_type":"any","target_body_type":"any","orb_deg":1.0,"priority":100,"is_enabled":true,"micro_note":"General transit-to-natal limit for this calculation profile."},
        {"id":153,"reference_version_id":2,"astral_system_id":1,"aspect_id":1,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"transit_to_natal","source_body_type":"any","target_body_type":"any","orb_deg":2.0,"priority":100,"is_enabled":true,"micro_note":"General transit-to-natal limit for this calculation profile."},
        {"id":154,"reference_version_id":2,"astral_system_id":1,"aspect_id":5,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"transit_to_natal","source_body_type":"any","target_body_type":"any","orb_deg":2.0,"priority":100,"is_enabled":true,"micro_note":"General transit-to-natal limit for this calculation profile."},
        {"id":155,"reference_version_id":2,"astral_system_id":1,"aspect_id":3,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"transit_to_natal","source_body_type":"any","target_body_type":"any","orb_deg":1.5,"priority":100,"is_enabled":true,"micro_note":"General transit-to-natal limit for this calculation profile."},
        {"id":156,"reference_version_id":2,"astral_system_id":1,"aspect_id":4,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"transit_to_natal","source_body_type":"any","target_body_type":"any","orb_deg":1.5,"priority":100,"is_enabled":true,"micro_note":"General transit-to-natal limit for this calculation profile."},
        {"id":157,"reference_version_id":2,"astral_system_id":1,"aspect_id":2,"source_chart_object_id":null,"source_astral_point_id":null,"source_angle_point_id":null,"target_chart_object_id":null,"target_astral_point_id":null,"target_angle_point_id":null,"calculation_context":"transit_to_natal","source_body_type":"any","target_body_type":"any","orb_deg":1.0,"priority":100,"is_enabled":true,"micro_note":"General transit-to-natal limit for this calculation profile."}
    ]$rows$::jsonb),
      ('astral_essential_dignity_rules', $rows$[
        {"chart_object_id":1,"sign_id":5,"essential_dignity_types_id":1,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Solar domicile."},
        {"chart_object_id":2,"sign_id":4,"essential_dignity_types_id":1,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Lunar domicile."},
        {"chart_object_id":3,"sign_id":3,"essential_dignity_types_id":1,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Mercury domicile in Gemini."},
        {"chart_object_id":3,"sign_id":6,"essential_dignity_types_id":1,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Mercury domicile in Virgo."},
        {"chart_object_id":4,"sign_id":2,"essential_dignity_types_id":1,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Venus domicile in Taurus."},
        {"chart_object_id":4,"sign_id":7,"essential_dignity_types_id":1,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Venus domicile in Libra."},
        {"chart_object_id":5,"sign_id":1,"essential_dignity_types_id":1,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Mars domicile in Aries."},
        {"chart_object_id":5,"sign_id":8,"essential_dignity_types_id":1,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Mars domicile in Scorpio."},
        {"chart_object_id":6,"sign_id":9,"essential_dignity_types_id":1,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Jupiter domicile in Sagittarius."},
        {"chart_object_id":6,"sign_id":12,"essential_dignity_types_id":1,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Jupiter domicile in Pisces."},
        {"chart_object_id":7,"sign_id":10,"essential_dignity_types_id":1,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Saturn domicile in Capricorn."},
        {"chart_object_id":7,"sign_id":11,"essential_dignity_types_id":1,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Saturn domicile in Aquarius."},
        {"chart_object_id":1,"sign_id":1,"essential_dignity_types_id":2,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Solar exaltation in Aries."},
        {"chart_object_id":2,"sign_id":2,"essential_dignity_types_id":2,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Lunar exaltation in Taurus."},
        {"chart_object_id":3,"sign_id":6,"essential_dignity_types_id":2,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Mercury exaltation in Virgo."},
        {"chart_object_id":4,"sign_id":12,"essential_dignity_types_id":2,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Venus exaltation in Pisces."},
        {"chart_object_id":5,"sign_id":10,"essential_dignity_types_id":2,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Mars exaltation in Capricorn."},
        {"chart_object_id":6,"sign_id":4,"essential_dignity_types_id":2,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Jupiter exaltation in Cancer."},
        {"chart_object_id":7,"sign_id":7,"essential_dignity_types_id":2,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Saturn exaltation in Libra."},
        {"chart_object_id":1,"sign_id":11,"essential_dignity_types_id":3,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Opposite of solar domicile in Leo."},
        {"chart_object_id":2,"sign_id":10,"essential_dignity_types_id":3,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Opposite of lunar domicile in Cancer."},
        {"chart_object_id":3,"sign_id":9,"essential_dignity_types_id":3,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Opposite of Mercury domicile in Gemini."},
        {"chart_object_id":3,"sign_id":12,"essential_dignity_types_id":3,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Opposite of Mercury domicile in Virgo."},
        {"chart_object_id":4,"sign_id":8,"essential_dignity_types_id":3,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Opposite of Venus domicile in Taurus."},
        {"chart_object_id":4,"sign_id":1,"essential_dignity_types_id":3,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Opposite of Venus domicile in Libra."},
        {"chart_object_id":5,"sign_id":7,"essential_dignity_types_id":3,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Opposite of Mars domicile in Aries."},
        {"chart_object_id":5,"sign_id":2,"essential_dignity_types_id":3,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Opposite of Mars domicile in Scorpio."},
        {"chart_object_id":6,"sign_id":3,"essential_dignity_types_id":3,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Opposite of Jupiter domicile in Sagittarius."},
        {"chart_object_id":6,"sign_id":6,"essential_dignity_types_id":3,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Opposite of Jupiter domicile in Pisces."},
        {"chart_object_id":7,"sign_id":4,"essential_dignity_types_id":3,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Opposite of Saturn domicile in Capricorn."},
        {"chart_object_id":7,"sign_id":5,"essential_dignity_types_id":3,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Opposite of Saturn domicile in Aquarius."},
        {"chart_object_id":1,"sign_id":7,"essential_dignity_types_id":4,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Opposite of solar exaltation in Aries."},
        {"chart_object_id":2,"sign_id":8,"essential_dignity_types_id":4,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Opposite of lunar exaltation in Taurus."},
        {"chart_object_id":3,"sign_id":12,"essential_dignity_types_id":4,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Opposite of Mercury exaltation in Virgo."},
        {"chart_object_id":4,"sign_id":6,"essential_dignity_types_id":4,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Opposite of Venus exaltation in Pisces."},
        {"chart_object_id":5,"sign_id":4,"essential_dignity_types_id":4,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Opposite of Mars exaltation in Capricorn."},
        {"chart_object_id":6,"sign_id":10,"essential_dignity_types_id":4,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Opposite of Jupiter exaltation in Cancer."},
        {"chart_object_id":7,"sign_id":1,"essential_dignity_types_id":4,"degree_start":0,"degree_end":30,"astral_system_id":1,"reference_version_id":2,"source_id":4,"micro_note":"Opposite of Saturn exaltation in Libra."}
    ]$rows$::jsonb),
      ('astral_accidental_dignity_rules', $rows$[
        {"accidental_dignity_type_id":1,"chart_object_id":null,"condition_schema_id":1,"condition_json":{"house_modality_id":1,"house_ids":[1,4,7,10]},"astral_system_id":1,"reference_version_id":2,"micro_note":"Planète en maison angulaire.","speed_relation_id":null,"sign_gender_id":null,"house_modality_id":1,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":43},
        {"accidental_dignity_type_id":2,"chart_object_id":null,"condition_schema_id":1,"condition_json":{"house_modality_id":2,"house_ids":[2,5,8,11]},"astral_system_id":1,"reference_version_id":2,"micro_note":"Planète en maison succédente.","speed_relation_id":null,"sign_gender_id":null,"house_modality_id":2,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":44},
        {"accidental_dignity_type_id":3,"chart_object_id":null,"condition_schema_id":1,"condition_json":{"house_modality_id":3,"house_ids":[3,6,9,12]},"astral_system_id":1,"reference_version_id":2,"micro_note":"Planète en maison cadente.","speed_relation_id":null,"sign_gender_id":null,"house_modality_id":3,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":45},
        {"accidental_dignity_type_id":5,"chart_object_id":null,"condition_schema_id":2,"condition_json":{"motion_state_id":1},"astral_system_id":1,"reference_version_id":2,"micro_note":"Planète en mouvement direct.","speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":1,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":46},
        {"accidental_dignity_type_id":6,"chart_object_id":null,"condition_schema_id":2,"condition_json":{"motion_state_id":2},"astral_system_id":1,"reference_version_id":2,"micro_note":"Planète en mouvement rétrograde.","speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":2,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":47},
        {"accidental_dignity_type_id":37,"chart_object_id":null,"condition_schema_id":2,"condition_json":{"motion_state_id":3,"absolute_speed_max_deg_per_day":0.05},"astral_system_id":1,"reference_version_id":2,"micro_note":"Planète stationnaire, seuil à adapter selon planète.","speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":3,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":48},
        {"accidental_dignity_type_id":9,"chart_object_id":null,"condition_schema_id":3,"condition_json":{"speed_relation_id":1},"astral_system_id":1,"reference_version_id":2,"micro_note":"Planète plus rapide que sa vitesse moyenne.","speed_relation_id":1,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":49},
        {"accidental_dignity_type_id":10,"chart_object_id":null,"condition_schema_id":3,"condition_json":{"speed_relation_id":2},"astral_system_id":1,"reference_version_id":2,"micro_note":"Planète plus lente que sa vitesse moyenne.","speed_relation_id":2,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":50},
        {"accidental_dignity_type_id":11,"chart_object_id":null,"condition_schema_id":4,"condition_json":{"relative_chart_object_id":1,"angular_distance_min_deg":0,"angular_distance_max_deg":0.283},"astral_system_id":1,"reference_version_id":2,"micro_note":"Planète au cœur du Soleil.","speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":1,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":51},
        {"accidental_dignity_type_id":12,"chart_object_id":null,"condition_schema_id":4,"condition_json":{"relative_chart_object_id":1,"angular_distance_min_deg":0.283,"angular_distance_max_deg":8.5},"astral_system_id":1,"reference_version_id":2,"micro_note":"Planète trop proche du Soleil.","speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":1,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":52},
        {"accidental_dignity_type_id":13,"chart_object_id":null,"condition_schema_id":4,"condition_json":{"relative_chart_object_id":1,"angular_distance_min_deg":8.5,"angular_distance_max_deg":17},"astral_system_id":1,"reference_version_id":2,"micro_note":"Planète sous les rayons du Soleil.","speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":1,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":53},
        {"accidental_dignity_type_id":14,"chart_object_id":null,"condition_schema_id":4,"condition_json":{"relative_chart_object_id":1,"angular_distance_min_deg":17,"angular_distance_max_deg":180},"astral_system_id":1,"reference_version_id":2,"micro_note":"Planète libre des rayons du Soleil.","speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":1,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":54},
        {"accidental_dignity_type_id":15,"chart_object_id":null,"condition_schema_id":5,"condition_json":{"relative_chart_object_id":1,"heliacal_condition_id":1},"astral_system_id":1,"reference_version_id":2,"micro_note":"Planète orientale au Soleil.","speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":1,"heliacal_condition_id":1,"horizon_position_id":null,"chart_sect_id":null,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":55},
        {"accidental_dignity_type_id":16,"chart_object_id":null,"condition_schema_id":5,"condition_json":{"relative_chart_object_id":1,"heliacal_condition_id":2},"astral_system_id":1,"reference_version_id":2,"micro_note":"Planète occidentale au Soleil.","speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":1,"heliacal_condition_id":2,"horizon_position_id":null,"chart_sect_id":null,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":56},
        {"accidental_dignity_type_id":17,"chart_object_id":null,"condition_schema_id":6,"condition_json":{"horizon_position_id":1,"house_ids":[7,8,9,10,11,12]},"astral_system_id":1,"reference_version_id":2,"micro_note":"Planète au-dessus de l'horizon.","speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":1,"chart_sect_id":null,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":57},
        {"accidental_dignity_type_id":18,"chart_object_id":null,"condition_schema_id":6,"condition_json":{"horizon_position_id":2,"house_ids":[1,2,3,4,5,6]},"astral_system_id":1,"reference_version_id":2,"micro_note":"Planète sous l'horizon.","speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":2,"chart_sect_id":null,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":58},
        {"accidental_dignity_type_id":19,"chart_object_id":1,"condition_schema_id":7,"condition_json":{"chart_sect_id":1},"astral_system_id":1,"reference_version_id":2,"micro_note":"Le Soleil est en secte dans un thème diurne.","speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":1,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":59},
        {"accidental_dignity_type_id":19,"chart_object_id":6,"condition_schema_id":7,"condition_json":{"chart_sect_id":1},"astral_system_id":1,"reference_version_id":2,"micro_note":"Jupiter est une planète diurne.","speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":1,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":60},
        {"accidental_dignity_type_id":19,"chart_object_id":7,"condition_schema_id":7,"condition_json":{"chart_sect_id":1},"astral_system_id":1,"reference_version_id":2,"micro_note":"Saturne est une planète diurne.","speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":1,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":61},
        {"accidental_dignity_type_id":19,"chart_object_id":3,"condition_schema_id":7,"condition_json":{"chart_sect_id":3},"astral_system_id":1,"reference_version_id":2,"micro_note":"Mercure est commun et varie selon les conditions.","speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":3,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":62},
        {"accidental_dignity_type_id":19,"chart_object_id":2,"condition_schema_id":7,"condition_json":{"chart_sect_id":2},"astral_system_id":1,"reference_version_id":2,"micro_note":"La Lune est en secte dans un thème nocturne.","speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":2,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":63},
        {"accidental_dignity_type_id":19,"chart_object_id":4,"condition_schema_id":7,"condition_json":{"chart_sect_id":2},"astral_system_id":1,"reference_version_id":2,"micro_note":"Vénus est une planète nocturne.","speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":2,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":64},
        {"accidental_dignity_type_id":19,"chart_object_id":5,"condition_schema_id":7,"condition_json":{"chart_sect_id":2},"astral_system_id":1,"reference_version_id":2,"micro_note":"Mars est une planète nocturne.","speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":2,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":65},
        {"accidental_dignity_type_id":20,"chart_object_id":1,"condition_schema_id":7,"condition_json":{"chart_sect_id":2},"astral_system_id":1,"reference_version_id":2,"micro_note":"Le Soleil est hors secte dans un thème nocturne.","speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":2,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":66},
        {"accidental_dignity_type_id":20,"chart_object_id":2,"condition_schema_id":7,"condition_json":{"chart_sect_id":1},"astral_system_id":1,"reference_version_id":2,"micro_note":"La Lune est hors secte dans un thème diurne.","speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":1,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":67},
        {"accidental_dignity_type_id":4,"chart_object_id":3,"condition_schema_id":8,"condition_json":{"house_id":1},"astral_system_id":1,"reference_version_id":2,"micro_note":"Joie traditionnelle de Mercure.","speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":1,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":68},
        {"accidental_dignity_type_id":4,"chart_object_id":2,"condition_schema_id":8,"condition_json":{"house_id":3},"astral_system_id":1,"reference_version_id":2,"micro_note":"Joie traditionnelle de la Lune.","speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":3,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":69},
        {"accidental_dignity_type_id":4,"chart_object_id":4,"condition_schema_id":8,"condition_json":{"house_id":5},"astral_system_id":1,"reference_version_id":2,"micro_note":"Joie traditionnelle de Vénus.","speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":5,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":70},
        {"accidental_dignity_type_id":4,"chart_object_id":5,"condition_schema_id":8,"condition_json":{"house_id":6},"astral_system_id":1,"reference_version_id":2,"micro_note":"Joie traditionnelle de Mars.","speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":6,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":71},
        {"accidental_dignity_type_id":4,"chart_object_id":1,"condition_schema_id":8,"condition_json":{"house_id":9},"astral_system_id":1,"reference_version_id":2,"micro_note":"Joie traditionnelle du Soleil.","speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":9,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":72},
        {"accidental_dignity_type_id":4,"chart_object_id":6,"condition_schema_id":8,"condition_json":{"house_id":11},"astral_system_id":1,"reference_version_id":2,"micro_note":"Joie traditionnelle de Jupiter.","speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":11,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":73},
        {"accidental_dignity_type_id":4,"chart_object_id":7,"condition_schema_id":8,"condition_json":{"house_id":12},"astral_system_id":1,"reference_version_id":2,"micro_note":"Joie traditionnelle de Saturne.","speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":12,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":74},
        {"accidental_dignity_type_id":38,"chart_object_id":1,"condition_schema_id":9,"condition_json":{"chart_sect_id":1,"horizon_position_id":1,"sign_gender_id":1},"astral_system_id":1,"reference_version_id":2,"micro_note":"Soleil en hayz : secte, hémisphère et genre du signe cohérents.","speed_relation_id":null,"sign_gender_id":1,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":1,"chart_sect_id":1,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":75},
        {"accidental_dignity_type_id":38,"chart_object_id":6,"condition_schema_id":9,"condition_json":{"chart_sect_id":1,"horizon_position_id":1,"sign_gender_id":1},"astral_system_id":1,"reference_version_id":2,"micro_note":"Jupiter en hayz.","speed_relation_id":null,"sign_gender_id":1,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":1,"chart_sect_id":1,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":76},
        {"accidental_dignity_type_id":38,"chart_object_id":7,"condition_schema_id":9,"condition_json":{"chart_sect_id":1,"horizon_position_id":1,"sign_gender_id":1},"astral_system_id":1,"reference_version_id":2,"micro_note":"Saturne en hayz.","speed_relation_id":null,"sign_gender_id":1,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":1,"chart_sect_id":1,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":77},
        {"accidental_dignity_type_id":38,"chart_object_id":2,"condition_schema_id":9,"condition_json":{"chart_sect_id":2,"horizon_position_id":2,"sign_gender_id":2},"astral_system_id":1,"reference_version_id":2,"micro_note":"Lune en hayz.","speed_relation_id":null,"sign_gender_id":2,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":2,"chart_sect_id":2,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":78},
        {"accidental_dignity_type_id":38,"chart_object_id":4,"condition_schema_id":9,"condition_json":{"chart_sect_id":2,"horizon_position_id":2,"sign_gender_id":2},"astral_system_id":1,"reference_version_id":2,"micro_note":"Vénus en hayz.","speed_relation_id":null,"sign_gender_id":2,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":2,"chart_sect_id":2,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":79},
        {"accidental_dignity_type_id":38,"chart_object_id":5,"condition_schema_id":9,"condition_json":{"chart_sect_id":2,"horizon_position_id":2,"sign_gender_id":2},"astral_system_id":1,"reference_version_id":2,"micro_note":"Mars en hayz.","speed_relation_id":null,"sign_gender_id":2,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":2,"chart_sect_id":2,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":null,"id":80},
        {"accidental_dignity_type_id":21,"chart_object_id":null,"condition_schema_id":10,"condition_json":{"aspect_from_object_nature_type_id":1,"aspect_ids":[1,2,4],"max_orb_deg":6},"astral_system_id":1,"reference_version_id":2,"micro_note":"Soutien par aspect harmonique d'une bénéfique.","speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":1,"bounding_object_nature_type_id":null,"id":81},
        {"accidental_dignity_type_id":22,"chart_object_id":null,"condition_schema_id":10,"condition_json":{"aspect_from_object_nature_type_id":2,"aspect_ids":[1,3,5],"max_orb_deg":6},"astral_system_id":1,"reference_version_id":2,"micro_note":"Affliction par aspect dur d'une maléfique.","speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":null,"condition_operator_id":null,"aspect_from_object_nature_type_id":2,"bounding_object_nature_type_id":null,"id":82},
        {"accidental_dignity_type_id":23,"chart_object_id":null,"condition_schema_id":11,"condition_json":{"condition_operator_id":1,"bounding_object_nature_type_id":1},"astral_system_id":1,"reference_version_id":2,"micro_note":"Planète encadrée par deux bénéfiques.","speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":null,"condition_operator_id":1,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":1,"id":83},
        {"accidental_dignity_type_id":24,"chart_object_id":null,"condition_schema_id":11,"condition_json":{"condition_operator_id":1,"bounding_object_nature_type_id":2},"astral_system_id":1,"reference_version_id":2,"micro_note":"Planète encadrée par deux maléfiques.","speed_relation_id":null,"sign_gender_id":null,"house_modality_id":null,"motion_state_id":null,"relative_chart_object_id":null,"heliacal_condition_id":null,"horizon_position_id":null,"chart_sect_id":null,"house_id":null,"condition_operator_id":1,"aspect_from_object_nature_type_id":null,"bounding_object_nature_type_id":2,"id":84}
    ]$rows$::jsonb)
    ) AS seeds(tab, rows)
    LOOP
        EXECUTE format('SELECT jsonb_agg(value ORDER BY value) FROM
            (SELECT to_jsonb(t) - ''id'' - ''reference_version_id'' AS value
             FROM public.%I t WHERE reference_version_id = $1) q', item.tab)
            INTO actual USING v;
        EXECUTE format('SELECT jsonb_agg(value ORDER BY value) FROM
            (SELECT to_jsonb(jsonb_populate_record(NULL::public.%I, e))
                - ''id'' - ''reference_version_id'' AS value
             FROM jsonb_array_elements($1) e) q', item.tab)
            INTO expected USING item.rows;
        IF actual IS DISTINCT FROM expected THEN
            RAISE EXCEPTION 'Calculation revision differs from seed for %', item.tab;
        END IF;
    END LOOP;
END $snapshot$;

CREATE OR REPLACE FUNCTION public.astral_calculation_guard_versioned()
RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE old_v integer; new_v integer; locked boolean;
BEGIN
    IF TG_OP = 'TRUNCATE' THEN
        RAISE EXCEPTION 'Cannot truncate versioned reference data';
    END IF;
    IF TG_OP <> 'INSERT' THEN old_v := (to_jsonb(OLD)->>'reference_version_id')::integer; END IF;
    IF TG_OP <> 'DELETE' THEN new_v := (to_jsonb(NEW)->>'reference_version_id')::integer; END IF;
    -- Lock both versions, including when a row is moved between revisions.
    FOR locked IN SELECT is_locked FROM public.astral_reference_versions
        WHERE id IN (old_v, new_v) ORDER BY id FOR SHARE
    LOOP
        IF locked THEN RAISE EXCEPTION 'Locked reference revision is immutable'; END IF;
    END LOOP;
    IF TG_OP = 'DELETE' THEN RETURN OLD; END IF;
    RETURN NEW;
END $$;

CREATE OR REPLACE FUNCTION public.astral_calculation_guard_aspects()
RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE old_p integer; new_p integer; v integer; locked boolean;
BEGIN
    IF TG_OP = 'TRUNCATE' THEN RAISE EXCEPTION 'Cannot truncate calculation aspects'; END IF;
    IF TG_OP <> 'INSERT' THEN old_p := OLD.profile_id; END IF;
    IF TG_OP <> 'DELETE' THEN new_p := NEW.profile_id; END IF;
    FOR v IN SELECT DISTINCT reference_version_id FROM public.astral_calculation_profiles
        WHERE id IN (old_p, new_p) ORDER BY reference_version_id
    LOOP
        SELECT is_locked INTO locked FROM public.astral_reference_versions WHERE id = v FOR SHARE;
        IF locked THEN RAISE EXCEPTION 'Locked calculation profile is immutable'; END IF;
    END LOOP;
    IF TG_OP = 'DELETE' THEN RETURN OLD; END IF;
    RETURN NEW;
END $$;

CREATE OR REPLACE FUNCTION public.astral_calculation_guard_revision()
RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'TRUNCATE' THEN RAISE EXCEPTION 'Cannot truncate reference revisions'; END IF;
    IF TG_OP <> 'INSERT' AND OLD.is_locked THEN
        RAISE EXCEPTION 'Locked reference revision is immutable';
    END IF;
    IF TG_OP <> 'DELETE' AND NEW.is_locked AND EXISTS (
        SELECT 1 FROM public.astral_calculation_profiles WHERE reference_version_id = NEW.id
    ) AND (NEW.status <> 'published' OR NOT public.astral_calculation_publication_valid(NEW.id)) THEN
        RAISE EXCEPTION 'Incomplete or ambiguous calculation publication';
    END IF;
    IF TG_OP = 'DELETE' THEN RETURN OLD; END IF;
    RETURN NEW;
END $$;

-- Shared catalog entries used by a locked calculation cannot be changed underneath it.
CREATE OR REPLACE FUNCTION public.astral_calculation_guard_catalog()
RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE item_id integer; used boolean;
BEGIN
    IF NOT EXISTS (SELECT 1 FROM public.astral_calculation_profiles p
        JOIN public.astral_reference_versions v ON v.id = p.reference_version_id
        WHERE v.is_locked AND v.status = 'published') THEN
        IF TG_OP = 'DELETE' THEN RETURN OLD; END IF;
        RETURN NEW;
    END IF;
    IF TG_OP = 'TRUNCATE' THEN RAISE EXCEPTION 'Cannot truncate published calculation catalog'; END IF;
    IF TG_OP = 'INSERT' THEN
        IF TG_TABLE_NAME IN ('astral_signs', 'astral_chart_object_definitions', 'astral_astrological_roles') THEN
            RAISE EXCEPTION 'Cannot change published calculation sign coverage';
        END IF;
        RETURN NEW;
    END IF;
    item_id := (to_jsonb(OLD)->>'id')::integer;
    SELECT CASE TG_TABLE_NAME
      WHEN 'astral_systems' THEN EXISTS (
          SELECT 1 FROM public.astral_calculation_profiles p WHERE p.astral_system_id = item_id)
      WHEN 'astral_signs' THEN true
      WHEN 'astral_chart_objects' THEN EXISTS (
          SELECT 1 FROM public.astral_calculation_profiles p WHERE p.body_types ? item_id::text)
      WHEN 'astral_aspects' THEN EXISTS (
          SELECT 1 FROM public.astral_calculation_profile_aspects a WHERE a.aspect_id = item_id)
      WHEN 'astral_angle_points' THEN true
      WHEN 'astral_dignity_type' THEN EXISTS (
          SELECT 1 FROM public.astral_object_sign_dignities d WHERE d.astral_dignity_type_id = item_id)
      WHEN 'astral_essential_dignity_types' THEN EXISTS (
          SELECT 1 FROM public.astral_essential_dignity_rules d WHERE d.essential_dignity_types_id = item_id)
      WHEN 'astral_accidental_dignity_types' THEN EXISTS (
          SELECT 1 FROM public.astral_accidental_dignity_rules d WHERE d.accidental_dignity_type_id = item_id)
      WHEN 'astral_sources' THEN EXISTS (
          SELECT 1 FROM public.astral_essential_dignity_rules d WHERE d.source_id = item_id)
      ELSE true END INTO used;
    IF used THEN RAISE EXCEPTION 'Published calculation catalog is immutable'; END IF;
    IF TG_OP = 'DELETE' THEN RETURN OLD; END IF;
    RETURN NEW;
END $$;

DO $guards$
DECLARE tab text;
BEGIN
    FOREACH tab IN ARRAY ARRAY[
        'astral_object_sign_dignities', 'astral_aspect_definitions', 'astral_aspect_orb_rules',
        'astral_aspect_orb_rule_inheritance', 'astral_essential_dignity_rules',
        'astral_accidental_dignity_rules', 'astral_calculation_profiles'
    ] LOOP
        EXECUTE format('CREATE TRIGGER calculation_version_guard BEFORE INSERT OR UPDATE OR DELETE
            ON public.%I FOR EACH ROW EXECUTE FUNCTION public.astral_calculation_guard_versioned()', tab);
        EXECUTE format('CREATE TRIGGER calculation_truncate_guard BEFORE TRUNCATE
            ON public.%I FOR EACH STATEMENT EXECUTE FUNCTION public.astral_calculation_guard_versioned()', tab);
    END LOOP;
    FOREACH tab IN ARRAY ARRAY[
        'astral_systems', 'astral_signs', 'astral_chart_objects', 'astral_aspects',
        'astral_angle_points', 'astral_chart_object_definitions', 'astral_astrological_roles',
        'astral_dignity_type', 'astral_essential_dignity_types',
        'astral_accidental_dignity_types', 'astral_sources', 'astral_dignity_score_profiles',
        'astral_dominance_score_profiles', 'astral_dominance_factor_types', 'astral_accidental_scoring_params'
    ] LOOP
        EXECUTE format('CREATE TRIGGER calculation_catalog_guard BEFORE INSERT OR UPDATE OR DELETE
            ON public.%I FOR EACH ROW EXECUTE FUNCTION public.astral_calculation_guard_catalog()', tab);
        EXECUTE format('CREATE TRIGGER calculation_catalog_truncate_guard BEFORE TRUNCATE
            ON public.%I FOR EACH STATEMENT EXECUTE FUNCTION public.astral_calculation_guard_catalog()', tab);
    END LOOP;
END $guards$;
CREATE TRIGGER calculation_aspects_guard BEFORE INSERT OR UPDATE OR DELETE
    ON public.astral_calculation_profile_aspects FOR EACH ROW
    EXECUTE FUNCTION public.astral_calculation_guard_aspects();
CREATE TRIGGER calculation_aspects_truncate_guard BEFORE TRUNCATE
    ON public.astral_calculation_profile_aspects FOR EACH STATEMENT
    EXECUTE FUNCTION public.astral_calculation_guard_aspects();
CREATE TRIGGER calculation_revision_guard BEFORE INSERT OR UPDATE OR DELETE
    ON public.astral_reference_versions FOR EACH ROW
    EXECUTE FUNCTION public.astral_calculation_guard_revision();
CREATE TRIGGER calculation_revision_truncate_guard BEFORE TRUNCATE
    ON public.astral_reference_versions FOR EACH STATEMENT
    EXECUTE FUNCTION public.astral_calculation_guard_revision();

DO $publish$
DECLARE v integer;
BEGIN
    SELECT id INTO STRICT v FROM public.astral_reference_versions WHERE version = 'calculation_2026_v1';
    IF NOT public.astral_calculation_publication_valid(v) THEN
        RAISE EXCEPTION 'Incomplete or ambiguous initial calculation publication';
    END IF;
    UPDATE public.astral_reference_versions SET status = 'published', is_locked = true
    WHERE id = v AND NOT is_locked;
    IF NOT EXISTS (SELECT 1 FROM public.astral_reference_versions
        WHERE id = v AND status = 'published' AND is_locked) THEN
        RAISE EXCEPTION 'Calculation revision was not published';
    END IF;
END $publish$;

CREATE OR REPLACE FUNCTION public.astral_calculation_catalog_ready()
RETURNS boolean LANGUAGE sql STABLE AS $$
    SELECT EXISTS (SELECT 1 FROM public.astral_reference_versions
        WHERE version = 'calculation_2026_v1' AND status = 'published' AND is_locked
          AND public.astral_calculation_publication_valid(id))
$$;
