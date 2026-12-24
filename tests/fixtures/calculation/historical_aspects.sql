-- Témoins Placidus. Les codes et les mesures sont indépendants des identifiants de calcul.
-- Les anciens états de phase servent uniquement à mesurer le défaut historique.
SELECT c.input_data_json->>'birth_datetime_utc' AS birth_utc,
       s.code AS source, t.code AS target, a.code AS aspect, a.angle,
       s.is_physical_body AS source_is_body, t.is_physical_body AS target_is_body,
       f.orb_deg, f.is_exact, f.phase_state
FROM astral_chart_calculations c
JOIN astral_calculated_aspects f ON f.chart_calculation_id = c.id
JOIN astral_chart_objects s ON s.id = f.source_chart_object_id
JOIN astral_chart_objects t ON t.id = f.target_chart_object_id
JOIN astral_aspects a ON a.id = f.aspect_id
WHERE c.chart_type = 'natal'
  AND c.input_data_json->>'house_system_id' =
      (SELECT id::text FROM astral_house_systems WHERE code = 'placidus')
ORDER BY birth_utc, s.code, t.code, a.code;
