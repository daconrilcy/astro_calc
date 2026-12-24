-- Les maisons sélectionnées historiquement identifient la cohorte uniquement.
-- Le signe attendu se déduit de la longitude de la cuspide, par secteurs de 30°.
SELECT c.input_data_json->>'birth_datetime_utc' AS birth_utc, h.code AS house_system,
       (d.value->>'house_number')::integer AS house_number,
       cusp.longitude_deg AS cusp_longitude_deg,
       r.value->>'sign_code' AS historical_ruler_sign
FROM astral_chart_calculations c
JOIN astral_house_systems h ON h.id = (c.input_data_json->>'house_system_id')::integer
JOIN astral_interpretation_generation_payloads p ON p.chart_calculation_id = c.id
CROSS JOIN LATERAL jsonb_array_elements(p.payload_json::jsonb->'chart_emphasis'->'dominant_houses') d(value)
JOIN astral_houses house ON house.number = (d.value->>'house_number')::integer
JOIN astral_calculated_house_cusps cusp ON cusp.chart_calculation_id = c.id AND cusp.house_id = house.id
JOIN LATERAL jsonb_array_elements(p.payload_json::jsonb->'rulership_context'->'dominant_house_rulers') r(value)
  ON r.value->>'source_code' = 'house_' || house.number::text
WHERE c.chart_type = 'natal'
ORDER BY birth_utc, house_system, house_number;
