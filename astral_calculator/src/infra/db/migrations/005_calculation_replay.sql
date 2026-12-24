-- Historical facts are retained unchanged. The editorial binding is independent
-- of the calculation school and of the fact format.
CREATE OR REPLACE FUNCTION public.astral_projection_catalog_snapshot(v integer)
RETURNS jsonb LANGUAGE plpgsql STABLE AS $$
DECLARE
    tab text;
    rows_json jsonb;
    result jsonb := '{}'::jsonb;
BEGIN
    FOREACH tab IN ARRAY ARRAY[
        'astral_chart_object_definitions', 'astral_astrological_roles',
        'astral_house_systems', 'astral_coordinate_reference_systems',
        'astral_zodiacal_reference_systems',
        'astral_object_nature_types', 'astral_sign_profiles', 'astral_elements',
        'astral_modalities', 'astral_polarities', 'astral_sign_keywords',
        'astral_houses', 'astral_house_modalities', 'astral_object_motion_states',
        'astral_interpretive_valence', 'astral_projection_label_definitions',
        'astral_projection_reason_definitions', 'astral_chart_objects',
        'astral_signs', 'astral_aspects', 'astral_horizon_positions',
        'astral_house_axis_definitions', 'astral_house_axis_members',
        'astral_lunar_phase_definitions', 'astral_basic_product_scoring_profiles',
        'astral_dignity_functional_effects', 'astral_essential_dignity_score_weights',
        'astral_accidental_overall_polarity_bands', 'astral_aspect_families',
        'astral_essential_dignity_types', 'astral_accidental_scoring_params',
        'astral_accidental_condition_triggers', 'astral_accidental_dignity_condition_definitions',
        'astral_object_sect_affinities', 'astral_dignity_type',
        'astral_dignity_score_profiles', 'astral_accidental_dignity_score_weights',
        'astral_angle_points', 'languages'
    ] LOOP
        EXECUTE format('SELECT coalesce(jsonb_agg(to_jsonb(t) - ARRAY[''created_at'',''updated_at''] ORDER BY (to_jsonb(t) - ARRAY[''created_at'',''updated_at''])::text), ''[]''::jsonb) FROM public.%I t', tab)
            INTO rows_json;
        result := result || jsonb_build_object(tab, rows_json);
    END LOOP;
    FOREACH tab IN ARRAY ARRAY[
        'astral_object_nature_assignments', 'astral_chart_object_signal_profiles',
        'astral_aspect_profiles', 'astral_aspect_interpretive_effects',
        'astral_interpretation_signal_types', 'astral_essential_dignity_rules'
    ] LOOP
        EXECUTE format('SELECT coalesce(jsonb_agg(to_jsonb(t) - ARRAY[''created_at'',''updated_at''] ORDER BY (to_jsonb(t) - ARRAY[''created_at'',''updated_at''])::text), ''[]''::jsonb) FROM public.%I t WHERE reference_version_id = $1', tab)
            INTO rows_json USING v;
        result := result || jsonb_build_object(tab, rows_json);
    END LOOP;
    RETURN result;
END $$;

CREATE TABLE IF NOT EXISTS public.astral_calculation_projection_references (
    calculation_reference_version_id integer PRIMARY KEY
        REFERENCES public.astral_reference_versions(id),
    projection_reference_version_id integer NOT NULL
        REFERENCES public.astral_reference_versions(id),
    projection_catalog_snapshot_json jsonb NOT NULL,
    UNIQUE (calculation_reference_version_id, projection_reference_version_id),
    CHECK (jsonb_typeof(projection_catalog_snapshot_json) = 'object')
);

CREATE OR REPLACE FUNCTION public.astral_projection_catalog_complete(v integer)
RETURNS boolean LANGUAGE sql STABLE AS $$
    WITH expected(aspect, valence, role) AS (VALUES
      ('conjunction','amplifying','intensity_modifier'),
      ('sextile','supportive','primary_valence'),
      ('square','dynamic_challenging','primary_valence'),
      ('trine','harmonious','primary_valence'),
      ('opposition','polarizing','primary_valence'),
      ('semi_sextile','subtle_adjustment','primary_valence'),
      ('semi_square','minor_friction','primary_valence'),
      ('quintile','creative','primary_valence'),
      ('sesquiquadrate','indirect_tension','primary_valence'),
      ('quincunx','adjustment','primary_valence'),
      ('biquintile','refined_creative','primary_valence'),
      ('septile','symbolic_fated','primary_valence'),
      ('biseptile','symbolic_fated','primary_valence'),
      ('triseptile','symbolic_fated','primary_valence'),
      ('novile','spiritual_integration','primary_valence'),
      ('binovile','spiritual_integration','primary_valence'),
      ('quadranovile','spiritual_integration','primary_valence'),
      ('decile','creative_ordering','primary_valence'),
      ('tredecile','creative_ordering','primary_valence'),
      ('quindecile','obsessive_focus','intensity_modifier')
    )
    SELECT (SELECT count(*) FROM public.astral_chart_object_signal_profiles
            WHERE reference_version_id = v) = 14
       AND (SELECT count(*) FROM public.astral_aspect_profiles WHERE reference_version_id = v) = 20
       AND (SELECT count(*) FROM public.astral_aspect_interpretive_effects WHERE reference_version_id = v) = 20
       AND (SELECT count(*) FROM public.astral_interpretation_signal_types
            WHERE reference_version_id = v AND is_active) = 4
       AND NOT EXISTS (
           SELECT 1 FROM expected x WHERE NOT EXISTS (
               SELECT 1 FROM public.astral_aspect_interpretive_effects e
               JOIN public.astral_aspect_profiles p ON p.id = e.aspect_profile_id
               JOIN public.astral_aspects a ON a.id = p.aspect_id
               JOIN public.astral_interpretive_valence t ON t.id = e.interpretive_valence_id
               WHERE e.reference_version_id = v AND p.reference_version_id = v
                 AND a.code = x.aspect AND t.name = x.valence AND t.is_active
                 AND e.effect_role = x.role AND e.weight = 1 AND e.sort_order = 1
           )
       )
       AND NOT EXISTS (
           SELECT 1 FROM unnest(ARRAY['sun','moon','mercury','venus','mars','jupiter',
               'saturn','uranus','neptune','pluto','ascendant','descendant','mc','ic']) x(code)
           WHERE NOT EXISTS (
               SELECT 1 FROM public.astral_chart_object_signal_profiles p
               JOIN public.astral_chart_objects o ON o.id = p.chart_object_id
               WHERE p.reference_version_id = v AND o.code = x.code
           )
       )
       AND NOT EXISTS (
           SELECT 1 FROM public.astral_aspect_interpretive_effects e
           LEFT JOIN public.astral_aspect_profiles p ON p.id = e.aspect_profile_id
           LEFT JOIN public.astral_interpretive_valence t ON t.id = e.interpretive_valence_id
           WHERE e.reference_version_id = v
             AND (p.reference_version_id IS DISTINCT FROM v OR t.id IS NULL OR NOT t.is_active)
       );
$$;

INSERT INTO public.astral_calculation_projection_references
    (calculation_reference_version_id, projection_reference_version_id, projection_catalog_snapshot_json)
SELECT c.id, p.id, public.astral_projection_catalog_snapshot(p.id)
FROM public.astral_reference_versions c CROSS JOIN public.astral_reference_versions p
WHERE c.version = 'calculation_2026_v1' AND p.version = 'draft_2026_06_01'
  AND public.astral_projection_catalog_complete(p.id)
ON CONFLICT (calculation_reference_version_id) DO NOTHING;

CREATE OR REPLACE FUNCTION public.astral_projection_binding_guard()
RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE old_v integer; new_v integer;
BEGIN
    IF TG_OP = 'TRUNCATE' THEN RAISE EXCEPTION 'Cannot truncate projection bindings'; END IF;
    IF TG_OP <> 'INSERT' THEN old_v := OLD.calculation_reference_version_id; END IF;
    IF TG_OP <> 'DELETE' THEN new_v := NEW.calculation_reference_version_id; END IF;
    IF EXISTS (SELECT 1 FROM public.astral_reference_versions
        WHERE id IN (old_v, new_v) AND is_locked) THEN
        RAISE EXCEPTION 'Published projection binding is immutable';
    END IF;
    IF TG_OP = 'DELETE' THEN RETURN OLD; END IF;
    IF NOT public.astral_projection_catalog_complete(NEW.projection_reference_version_id)
       OR NEW.projection_catalog_snapshot_json IS DISTINCT FROM
          public.astral_projection_catalog_snapshot(NEW.projection_reference_version_id) THEN
        RAISE EXCEPTION 'Incomplete or changed projection catalogue';
    END IF;
    RETURN NEW;
END $$;

DROP TRIGGER IF EXISTS projection_binding_guard ON public.astral_calculation_projection_references;
CREATE TRIGGER projection_binding_guard BEFORE INSERT OR UPDATE OR DELETE
    ON public.astral_calculation_projection_references FOR EACH ROW
    EXECUTE FUNCTION public.astral_projection_binding_guard();
DROP TRIGGER IF EXISTS projection_binding_truncate_guard ON public.astral_calculation_projection_references;
CREATE TRIGGER projection_binding_truncate_guard BEFORE TRUNCATE
    ON public.astral_calculation_projection_references FOR EACH STATEMENT
    EXECUTE FUNCTION public.astral_projection_binding_guard();

ALTER TABLE public.astral_chart_calculations
    ADD COLUMN IF NOT EXISTS fact_version text,
    ADD COLUMN IF NOT EXISTS calculation_profile_version_id integer,
    ADD COLUMN IF NOT EXISTS projection_reference_version_id integer,
    ADD COLUMN IF NOT EXISTS fact_provenance_json jsonb;
ALTER TABLE public.astral_calculated_chart_object_positions
    ADD COLUMN IF NOT EXISTS fact_snapshot_json jsonb;
ALTER TABLE public.astral_calculated_aspects
    ADD COLUMN IF NOT EXISTS fact_snapshot_json jsonb;

DO $constraints$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conrelid = 'public.astral_calculation_profiles'::regclass
        AND conname = 'uq_calculation_profile_reference_binding') THEN
        ALTER TABLE public.astral_calculation_profiles ADD CONSTRAINT uq_calculation_profile_reference_binding
            UNIQUE (id, reference_version_id);
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conrelid = 'public.astral_chart_calculations'::regclass
        AND conname = 'fk_chart_calculation_profile_binding') THEN
        ALTER TABLE public.astral_chart_calculations ADD CONSTRAINT fk_chart_calculation_profile_binding
            FOREIGN KEY (calculation_profile_version_id, reference_version_id)
            REFERENCES public.astral_calculation_profiles (id, reference_version_id);
        ALTER TABLE public.astral_chart_calculations ADD CONSTRAINT fk_chart_calculation_projection_binding
            FOREIGN KEY (reference_version_id, projection_reference_version_id)
            REFERENCES public.astral_calculation_projection_references
                (calculation_reference_version_id, projection_reference_version_id);
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conrelid = 'public.astral_chart_calculations'::regclass
        AND conname = 'ck_chart_calculation_fact_version') THEN
        ALTER TABLE public.astral_chart_calculations ADD CONSTRAINT ck_chart_calculation_fact_version CHECK (
            fact_version IS NULL OR (
                fact_version = 'calculated_chart_v2'
                AND calculation_profile_version_id IS NOT NULL
                AND projection_reference_version_id IS NOT NULL
                AND jsonb_typeof(fact_provenance_json) IS NOT DISTINCT FROM 'object'
            )
        );
    END IF;
END $constraints$;

CREATE OR REPLACE FUNCTION public.astral_fact_envelope_valid(snapshot jsonb)
RETURNS boolean LANGUAGE sql IMMUTABLE AS $$
    SELECT snapshot IS NULL OR (
        jsonb_typeof(snapshot) IS NOT DISTINCT FROM 'object'
        AND jsonb_typeof(snapshot->'ordinal') IS NOT DISTINCT FROM 'number'
        AND (snapshot->>'ordinal') ~ '^(0|[1-9][0-9]*)$'
        AND jsonb_typeof(snapshot->'fact') IS NOT DISTINCT FROM 'object'
    );
$$;

DO $constraints$
BEGIN
    IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conrelid = 'public.astral_calculated_chart_object_positions'::regclass
        AND conname = 'ck_position_fact_snapshot') THEN
        ALTER TABLE public.astral_calculated_chart_object_positions ADD CONSTRAINT ck_position_fact_snapshot
        CHECK (public.astral_fact_envelope_valid(fact_snapshot_json) AND (
            fact_snapshot_json IS NULL OR (
                fact_snapshot_json->'fact'->'chart_object_id' = to_jsonb(chart_object_id)
                AND fact_snapshot_json->'fact'->'zodiacal_reference_system_id' = to_jsonb(zodiacal_reference_system_id)
                AND fact_snapshot_json->'fact'->'coordinate_reference_system_id' = to_jsonb(coordinate_reference_system_id)
                AND fact_snapshot_json->'fact'->'sign_id' IS NOT DISTINCT FROM coalesce(to_jsonb(sign_id), 'null'::jsonb)
                AND fact_snapshot_json->'fact'->'house_id' IS NOT DISTINCT FROM coalesce(to_jsonb(house_id), 'null'::jsonb)
                AND fact_snapshot_json->'fact'->'motion_state_id' IS NOT DISTINCT FROM coalesce(to_jsonb(motion_state_id), 'null'::jsonb)
                AND fact_snapshot_json->'fact'->'horizon_position_id' IS NOT DISTINCT FROM coalesce(to_jsonb(horizon_position_id), 'null'::jsonb)
                AND fact_snapshot_json->'fact'->'longitude_deg' = to_jsonb(longitude_deg)
                AND fact_snapshot_json->'fact'->'latitude_deg' IS NOT DISTINCT FROM coalesce(to_jsonb(latitude_deg), 'null'::jsonb)
                AND fact_snapshot_json->'fact'->'apparent_speed_deg_per_day' IS NOT DISTINCT FROM coalesce(to_jsonb(apparent_speed_deg_per_day), 'null'::jsonb)
                AND fact_snapshot_json->'fact'->'altitude_deg' IS NOT DISTINCT FROM coalesce(to_jsonb(altitude_deg), 'null'::jsonb)
                AND fact_snapshot_json->'fact'->'is_visible' IS NOT DISTINCT FROM coalesce(to_jsonb(is_visible), 'null'::jsonb)
            ) IS TRUE
        ));
    END IF;
    IF NOT EXISTS (SELECT 1 FROM pg_constraint WHERE conrelid = 'public.astral_calculated_aspects'::regclass
        AND conname = 'ck_aspect_fact_snapshot') THEN
        ALTER TABLE public.astral_calculated_aspects ADD CONSTRAINT ck_aspect_fact_snapshot
        CHECK (public.astral_fact_envelope_valid(fact_snapshot_json) AND (
            fact_snapshot_json IS NULL OR (
                fact_snapshot_json->'fact'->'source_chart_object_id' = to_jsonb(source_chart_object_id)
                AND fact_snapshot_json->'fact'->'target_chart_object_id' = to_jsonb(target_chart_object_id)
                AND fact_snapshot_json->'fact'->'aspect_id' = to_jsonb(aspect_id)
                AND fact_snapshot_json->'fact'->'orb_deg' = to_jsonb(orb_deg)
                AND fact_snapshot_json->'fact'->'phase_state' = to_jsonb(phase_state)
                AND fact_snapshot_json->'fact'->'is_applying' IS NOT DISTINCT FROM coalesce(to_jsonb(is_applying), 'null'::jsonb)
                AND fact_snapshot_json->'fact'->'is_exact' = to_jsonb(is_exact)
                AND fact_snapshot_json->'fact'->'strength_score' IS NOT DISTINCT FROM coalesce(to_jsonb(strength_score), 'null'::jsonb)
            ) IS TRUE
        ));
    END IF;
END $constraints$;

CREATE UNIQUE INDEX IF NOT EXISTS uq_position_fact_ordinal
    ON public.astral_calculated_chart_object_positions (chart_calculation_id, (fact_snapshot_json->>'ordinal'))
    WHERE fact_snapshot_json IS NOT NULL;
CREATE UNIQUE INDEX IF NOT EXISTS uq_aspect_fact_ordinal
    ON public.astral_calculated_aspects (chart_calculation_id, (fact_snapshot_json->>'ordinal'))
    WHERE fact_snapshot_json IS NOT NULL;

CREATE OR REPLACE FUNCTION public.astral_projection_binding_ready()
RETURNS boolean LANGUAGE sql STABLE AS $$
    SELECT EXISTS (
        SELECT 1 FROM public.astral_calculation_projection_references r
        JOIN public.astral_reference_versions v ON v.id = r.calculation_reference_version_id
        WHERE v.version = 'calculation_2026_v1'
          AND public.astral_projection_catalog_complete(r.projection_reference_version_id)
          AND r.projection_catalog_snapshot_json =
              public.astral_projection_catalog_snapshot(r.projection_reference_version_id)
    );
$$;

-- Check the binding when the catalogue is checked, without changing historical facts.
DO $rename$
BEGIN
    IF to_regprocedure('public.astral_calculation_catalog_ready_v4()') IS NULL THEN
        ALTER FUNCTION public.astral_calculation_catalog_ready() RENAME TO astral_calculation_catalog_ready_v4;
    END IF;
END $rename$;
CREATE OR REPLACE FUNCTION public.astral_calculation_catalog_ready()
RETURNS boolean LANGUAGE sql STABLE AS $$
    SELECT public.astral_calculation_catalog_ready_v4() AND public.astral_projection_binding_ready();
$$;
