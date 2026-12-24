-- Preserve historical facts. The new coherence constraint applies to new or
-- updated rows without validating or rewriting previously stored facts.
ALTER TABLE public.astral_calculated_aspects
    ALTER COLUMN is_applying DROP NOT NULL,
    DROP CONSTRAINT ck_astral_calculated_aspects_phase_state_enum;

ALTER TABLE public.astral_calculated_aspects
    ADD CONSTRAINT ck_astral_calculated_aspects_phase_state_enum
        CHECK (phase_state IN ('applying', 'exact', 'separating', 'out_of_orb', 'indeterminate')),
    ADD CONSTRAINT ck_calculated_aspect_phase_coherence CHECK (phase_state IS NOT NULL AND (
        (phase_state = 'applying' AND is_applying IS TRUE AND is_exact IS FALSE) OR
        (phase_state = 'separating' AND is_applying IS FALSE AND is_exact IS FALSE) OR
        (phase_state = 'exact' AND is_applying IS NULL AND is_exact IS TRUE) OR
        (phase_state = 'indeterminate' AND is_applying IS NULL AND is_exact IS FALSE)
    )) NOT VALID;

INSERT INTO public.astral_projection_label_definitions
    (label_family, label_code, label_template_en, is_active, sort_order)
VALUES ('phase', 'indeterminate', 'Indeterminate', true, 40)
ON CONFLICT (label_family, label_code) DO UPDATE SET
    label_template_en = EXCLUDED.label_template_en,
    is_active = EXCLUDED.is_active,
    sort_order = EXCLUDED.sort_order;

DO $check$
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM public.astral_projection_label_definitions
        WHERE label_family = 'phase' AND label_code = 'indeterminate' AND is_active
    ) THEN
        RAISE EXCEPTION 'Missing indeterminate phase label';
    END IF;
END $check$;

-- Keep the existing catalogue checks and extend readiness for this revision.
ALTER FUNCTION public.astral_projection_catalog_ready()
    RENAME TO astral_projection_catalog_ready_v3;

CREATE FUNCTION public.astral_projection_catalog_ready()
RETURNS boolean LANGUAGE sql STABLE AS $catalog$
    SELECT public.astral_projection_catalog_ready_v3()
       AND EXISTS (
           SELECT 1 FROM public.astral_projection_label_definitions
           WHERE label_family = 'phase' AND label_code = 'indeterminate'
             AND is_active AND btrim(label_template_en) <> ''
       )
       AND EXISTS (
           SELECT 1 FROM pg_constraint
           WHERE conrelid = 'public.astral_calculated_aspects'::regclass
             AND conname = 'ck_calculated_aspect_phase_coherence' AND contype = 'c'
       )
       AND EXISTS (
           SELECT 1 FROM pg_attribute
           WHERE attrelid = 'public.astral_calculated_aspects'::regclass
             AND attname = 'is_applying' AND NOT attnotnull AND NOT attisdropped
       );
$catalog$;

-- The accidental rules used by the calculation are shared catalog entries.
-- Protect their complete set once a calculation revision is published.
CREATE FUNCTION public.astral_calculation_accidental_catalog_valid()
RETURNS boolean LANGUAGE sql STABLE AS $$
    WITH required(family, source, angle, code, condition_family, strength, delta) AS (VALUES
      ('house_modality','angular',NULL,'angular_house','house_modality',0.75,0.25),
      ('house_modality','succedent',NULL,'succedent_house','house_modality',0.45,0.05),
      ('house_modality','cadent',NULL,'cadent_house','house_modality',0.35,-0.12),
      ('angle_proximity',NULL,'ascendant','near_ascendant','angle_proximity',0.82,0.22),
      ('angle_proximity',NULL,'descendant','near_descendant','angle_proximity',0.82,0.22),
      ('angle_proximity',NULL,'mc','near_mc','angle_proximity',0.82,0.22),
      ('angle_proximity',NULL,'ic','near_ic','angle_proximity',0.82,0.22),
      ('motion_state','retrograde',NULL,'retrograde_motion','motion',0.45,-0.1),
      ('motion_state','stationary',NULL,'stationary_motion','motion',0.7,0.1),
      ('horizon_position','above_horizon',NULL,'above_horizon','horizon',0.45,0.05),
      ('horizon_position','below_horizon',NULL,'below_horizon','horizon',0.35,0.0),
      ('horizon_position','on_horizon',NULL,'on_horizon','horizon',0.75,0.2),
      ('sect_match',NULL,NULL,'sect_affinity_match','sect',0.45,0.08),
      ('sect_mismatch',NULL,NULL,'sect_affinity_mismatch','sect',0.35,-0.06),
      ('sect_variable',NULL,NULL,'sect_affinity_variable_unresolved','sect',0.2,0.0)
    ), affinities(object_code, affinity, variable) AS (VALUES
      ('sun','day',false), ('jupiter','day',false), ('saturn','day',false),
      ('moon','night',false), ('venus','night',false), ('mars','night',false),
      ('mercury','variable',true)
    )
    SELECT
      (SELECT count(*) FROM public.astral_accidental_condition_triggers WHERE is_active) = 15
      AND (SELECT count(*) FROM public.astral_accidental_dignity_condition_definitions WHERE is_active) = 15
      AND (SELECT count(*) FROM public.astral_object_sect_affinities WHERE is_active) = 7
      AND NOT EXISTS (
        SELECT 1 FROM required r WHERE NOT EXISTS (
          SELECT 1 FROM public.astral_accidental_condition_triggers t
          JOIN public.astral_accidental_dignity_condition_definitions d
            ON d.condition_code = t.condition_code
          WHERE t.is_active AND d.is_active AND t.trigger_family = r.family
            AND t.source_code IS NOT DISTINCT FROM r.source
            AND t.angle_object_code IS NOT DISTINCT FROM r.angle
            AND t.condition_code = r.code AND d.condition_family = r.condition_family
            AND d.strength_score = r.strength AND d.score_delta = r.delta
            AND public.astral_calculation_f64_valid(d.strength_score)
            AND public.astral_calculation_f64_valid(d.score_delta)
        )
      )
      AND NOT EXISTS (
        SELECT 1 FROM affinities a WHERE NOT EXISTS (
          SELECT 1 FROM public.astral_object_sect_affinities s WHERE s.is_active
            AND s.object_code = a.object_code AND s.sect_affinity_code = a.affinity
            AND s.is_variable = a.variable
        )
      );
$$;

ALTER FUNCTION public.astral_calculation_publication_valid(integer)
    RENAME TO astral_calculation_publication_valid_v3;
CREATE FUNCTION public.astral_calculation_publication_valid(v integer)
RETURNS boolean LANGUAGE sql STABLE AS $$
    SELECT public.astral_calculation_publication_valid_v3(v)
       AND public.astral_calculation_accidental_catalog_valid();
$$;

CREATE FUNCTION public.astral_calculation_guard_accidental_catalog()
RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF EXISTS (SELECT 1 FROM public.astral_calculation_profiles p
        JOIN public.astral_reference_versions v ON v.id = p.reference_version_id
        WHERE v.is_locked AND v.status = 'published') THEN
        RAISE EXCEPTION 'Published calculation accidental catalog is immutable';
    END IF;
    IF TG_OP = 'DELETE' THEN RETURN OLD; END IF;
    RETURN NEW;
END $$;

DO $guards$
DECLARE tab text;
BEGIN
    FOREACH tab IN ARRAY ARRAY[
      'astral_accidental_condition_triggers',
      'astral_accidental_dignity_condition_definitions',
      'astral_object_sect_affinities'
    ] LOOP
      EXECUTE format('CREATE TRIGGER calculation_accidental_guard BEFORE INSERT OR UPDATE OR DELETE
          ON public.%I FOR EACH ROW EXECUTE FUNCTION public.astral_calculation_guard_accidental_catalog()', tab);
      EXECUTE format('CREATE TRIGGER calculation_accidental_truncate_guard BEFORE TRUNCATE
          ON public.%I FOR EACH STATEMENT EXECUTE FUNCTION public.astral_calculation_guard_accidental_catalog()', tab);
    END LOOP;
END $guards$;

DO $check$
BEGIN
    IF NOT public.astral_calculation_accidental_catalog_valid() THEN
        RAISE EXCEPTION 'Incomplete published calculation accidental catalog';
    END IF;
END $check$;
