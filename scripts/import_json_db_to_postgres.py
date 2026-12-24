#!/usr/bin/env python3
"""Create and populate PostgreSQL tables from json_db/*.json.

The script creates typed columns where the source data is clear, stores nested
objects/lists as jsonb, and materializes valid primary/unique/foreign-key
constraints so database tools can display table relationships.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import subprocess
from pathlib import Path
from typing import Any


ROOT = Path(__file__).resolve().parents[1]
DEFAULT_JSON_DIR = ROOT / "json_db"
METADATA_KEYS = {
    "constraints",
    "table_role",
    "unique_key",
    "versioning",
    "schema_version",
    "resolution_order",
}
EXTERNAL_FOREIGN_KEY_TARGETS = {
    ("llm_interpretation_profiles", ("profile_code",)),
}
IDENTITY_TABLES = {
    "astral_chart_calculations",
    "astral_calculated_house_cusps",
    "astral_calculated_chart_object_positions",
    "astral_calculated_aspects",
    "astral_interpretation_signals",
    "astral_interpretation_generation_payloads",
}


def quote_ident(identifier: str) -> str:
    if not re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*", identifier):
        raise ValueError(f"Unsafe SQL identifier: {identifier!r}")
    return f'"{identifier}"'


def quote_literal(value: str) -> str:
    return "'" + value.replace("'", "''") + "'"


def load_json_table(path: Path) -> dict[str, Any]:
    obj = json.loads(path.read_text(encoding="utf-8"))
    name = obj.get("name")
    if not isinstance(name, str):
        raise ValueError(f"{path}: missing string field 'name'")
    if not re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*", name):
        raise ValueError(f"{path}: unsafe table name {name!r}")
    if path.stem != name:
        raise ValueError(f"{path}: file name must match table name {name!r}")
    return obj


def rows_from_data(data: Any) -> list[dict[str, Any]]:
    if isinstance(data, list):
        rows = data
    elif isinstance(data, dict):
        rows = [data]
    elif data is None:
        rows = []
    else:
        raise ValueError(f"Unsupported data type: {type(data).__name__}")

    normalized: list[dict[str, Any]] = []
    for row in rows:
        if not isinstance(row, dict):
            raise ValueError(f"Rows must be JSON objects, got {type(row).__name__}")
        normalized.append(row)
    return normalized


def descriptor_for(structure: Any, column: str) -> str:
    if isinstance(structure, dict):
        value = structure.get(column)
        if isinstance(value, str):
            return value
        columns = structure.get("columns")
        if isinstance(columns, dict):
            nested = columns.get(column)
            if isinstance(nested, str):
                return nested
    return ""


def columns_from_structure(structure: Any) -> list[str]:
    if not isinstance(structure, dict):
        return []

    columns = structure.get("columns")
    if isinstance(columns, dict):
        return [
            key
            for key, value in columns.items()
            if isinstance(value, str) and key not in METADATA_KEYS
        ]

    result: list[str] = []
    for key, value in structure.items():
        if key in METADATA_KEYS or key.startswith("_"):
            continue
        if isinstance(value, str):
            result.append(key)
    return result


def columns_for_table(rows: list[dict[str, Any]], structure: Any) -> list[str]:
    columns: list[str] = []
    seen: set[str] = set()
    for row in rows:
        for key in row:
            if key not in seen:
                columns.append(key)
                seen.add(key)

    for key in columns_from_structure(structure):
        if key not in seen:
            columns.append(key)
            seen.add(key)

    for column in columns:
        if not re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*", column):
            raise ValueError(f"Unsafe column name: {column!r}")
    return columns


def infer_type(column: str, descriptor: str, values: list[Any]) -> str:
    desc = descriptor.lower()
    non_null = [value for value in values if value is not None]

    if (
        column.endswith("_json")
        or "json" in desc
        or "array" in desc
        or desc.startswith("object")
        or any(isinstance(value, (dict, list)) for value in non_null)
    ):
        return "jsonb"
    if "datetime" in desc or "timestamp" in desc:
        return "timestamp with time zone"
    if "boolean" in desc:
        return "boolean"
    if "decimal" in desc or "float" in desc or "number" in desc:
        return "numeric"
    if "integer" in desc:
        return "integer"

    if non_null and all(isinstance(value, bool) for value in non_null):
        return "boolean"
    if non_null and all(isinstance(value, int) and not isinstance(value, bool) for value in non_null):
        return "integer"
    if non_null and all(
        isinstance(value, (int, float)) and not isinstance(value, bool)
        for value in non_null
    ):
        return "numeric"
    return "text"


def sql_value(value: Any, postgres_type: str) -> str:
    if value is None:
        return "NULL"
    if postgres_type == "jsonb":
        return quote_literal(json.dumps(value, ensure_ascii=False, separators=(",", ":"))) + "::jsonb"
    if postgres_type == "boolean":
        if isinstance(value, bool):
            return "TRUE" if value else "FALSE"
        if isinstance(value, int):
            return "TRUE" if value else "FALSE"
        return quote_literal(str(value))
    if postgres_type in {"integer", "numeric"}:
        return str(value)
    return quote_literal(str(value))


def constraint_name(prefix: str, parts: list[str]) -> str:
    raw = "_".join([prefix, *parts])
    safe = re.sub(r"[^A-Za-z0-9_]", "_", raw).lower()
    if len(safe) <= 60:
        return safe
    digest = hashlib.sha1(safe.encode("utf-8")).hexdigest()[:8]
    return f"{safe[:51]}_{digest}"


def value_tuple(row: dict[str, Any], columns: tuple[str, ...]) -> tuple[Any, ...]:
    return tuple(row.get(column) for column in columns)


def unique_non_null(rows: list[dict[str, Any]], columns: tuple[str, ...]) -> bool:
    seen: set[tuple[Any, ...]] = set()
    for row in rows:
        values = value_tuple(row, columns)
        if any(value is None for value in values):
            continue
        marker = tuple(json.dumps(value, sort_keys=True) if isinstance(value, (dict, list)) else value for value in values)
        if marker in seen:
            return False
        seen.add(marker)
    return True


def unique_nulls_not_distinct(rows: list[dict[str, Any]], columns: tuple[str, ...]) -> bool:
    seen: set[tuple[Any, ...]] = set()
    for row in rows:
        values = value_tuple(row, columns)
        marker = tuple(json.dumps(value, sort_keys=True) if isinstance(value, (dict, list)) else value for value in values)
        if marker in seen:
            return False
        seen.add(marker)
    return True


def complete_non_null(rows: list[dict[str, Any]], columns: tuple[str, ...]) -> bool:
    return all(all(row.get(column) is not None for column in columns) for row in rows)


def extract_foreign_keys(table: dict[str, Any], columns: list[str]) -> list[tuple[tuple[str, ...], str, tuple[str, ...]]]:
    table_name = table["name"]
    structure = table.get("structure")
    refs: list[tuple[tuple[str, ...], str, tuple[str, ...]]] = []

    def add(source_columns: tuple[str, ...], target_table: str, target_columns: tuple[str, ...]) -> None:
        if not source_columns or not target_columns or len(source_columns) != len(target_columns):
            return
        if any(column not in columns for column in source_columns):
            return
        refs.append((source_columns, target_table, target_columns))

    if not isinstance(structure, dict):
        return refs

    descriptors: list[tuple[str, str]] = [
        (key, value) for key, value in structure.items() if isinstance(value, str)
    ]
    nested_columns = structure.get("columns")
    if isinstance(nested_columns, dict):
        descriptors.extend(
            (key, value) for key, value in nested_columns.items() if isinstance(value, str)
        )

    for column, descriptor in descriptors:
        for target_table, target_column in re.findall(
            r"FK\s*->\s*([A-Za-z0-9_]+)\.([A-Za-z0-9_]+)",
            descriptor,
        ):
            add((column,), target_table, (target_column,))
        for target_table, target_column in re.findall(
            r"foreign_key:([A-Za-z0-9_]+)\.([A-Za-z0-9_]+)",
            descriptor,
        ):
            add((column,), target_table, (target_column,))

    constraints = structure.get("constraints")
    if isinstance(constraints, dict):
        for foreign_key in constraints.get("foreign_keys", []):
            if not isinstance(foreign_key, dict):
                continue
            source_columns = tuple(foreign_key.get("columns", []))
            reference = foreign_key.get("references")
            if not isinstance(reference, str):
                continue
            match = re.fullmatch(r"([A-Za-z0-9_]+)\(([A-Za-z0-9_,\s]+)\)", reference)
            if not match:
                continue
            target_columns = tuple(column.strip() for column in match.group(2).split(","))
            add(source_columns, match.group(1), target_columns)

    # Stable de-duplication while preserving order.
    deduped: list[tuple[tuple[str, ...], str, tuple[str, ...]]] = []
    seen: set[tuple[tuple[str, ...], str, tuple[str, ...]]] = set()
    for foreign_key in refs:
        if foreign_key not in seen:
            deduped.append(foreign_key)
            seen.add(foreign_key)
    return deduped


def extract_check_constraints(table: dict[str, Any]) -> list[tuple[str, str]]:
    structure = table.get("structure")
    if not isinstance(structure, dict):
        return []

    checks: list[tuple[str, str]] = []
    constraints = structure.get("constraints")
    declared_checks = constraints.get("checks", []) if isinstance(constraints, dict) else []
    for index, check in enumerate(declared_checks, start=1):
        if isinstance(check, str):
            name = f"rule_{index}"
            expression = check
        elif isinstance(check, dict):
            name = check.get("name")
            expression = check.get("expression")
        else:
            continue
        if not isinstance(name, str) or not isinstance(expression, str):
            continue
        if not re.fullmatch(r"[A-Za-z_][A-Za-z0-9_]*", name):
            raise ValueError(f"{table['name']}: unsafe check constraint name {name!r}")
        if ";" in expression or "--" in expression or "/*" in expression or "*/" in expression:
            raise ValueError(f"{table['name']}: unsafe check expression {expression!r}")
        checks.append((name, expression))

    descriptors: list[tuple[str, str]] = [
        (key, value) for key, value in structure.items() if isinstance(value, str)
    ]
    nested_columns = structure.get("columns")
    if isinstance(nested_columns, dict):
        descriptors.extend(
            (key, value) for key, value in nested_columns.items() if isinstance(value, str)
        )

    for column, descriptor in descriptors:
        existing_names = {name for name, _ in checks}
        if re.search(r"\bsnake_case\b", descriptor, re.IGNORECASE):
            name = f"{column}_snake_case"
            if name not in existing_names:
                checks.append(
                    (
                        name,
                        f"{quote_ident(column)} ~ '^[a-z][a-z0-9_]*$'",
                    )
                )
        enum_match = re.search(r"\benum:([A-Za-z0-9_|]+)", descriptor, re.IGNORECASE)
        if enum_match:
            values = enum_match.group(1).split("|")
            allowed = ", ".join(quote_literal(value) for value in values)
            name = f"{column}_enum"
            if name not in existing_names:
                checks.append((name, f"{quote_ident(column)} IN ({allowed})"))
    return checks


def extract_indexes(table: dict[str, Any], columns: list[str]) -> list[tuple[str, ...]]:
    structure = table.get("structure")
    if not isinstance(structure, dict):
        return []

    constraints = structure.get("constraints")
    if not isinstance(constraints, dict):
        return []

    indexes: list[tuple[str, ...]] = []
    for index in constraints.get("indexes", []):
        if not isinstance(index, list) or not index or not all(isinstance(column, str) for column in index):
            continue
        index_columns = tuple(index)
        if any(column not in columns for column in index_columns):
            continue
        indexes.append(index_columns)
    return list(dict.fromkeys(indexes))


def extract_unique_constraints(table: dict[str, Any], columns: list[str]) -> list[tuple[str, ...]]:
    structure = table.get("structure")
    if not isinstance(structure, dict):
        return []

    candidates: list[Any] = [structure.get("unique_key")]
    descriptors: list[tuple[str, str]] = [
        (key, value) for key, value in structure.items() if isinstance(value, str)
    ]
    nested_columns = structure.get("columns")
    if isinstance(nested_columns, dict):
        descriptors.extend(
            (key, value) for key, value in nested_columns.items() if isinstance(value, str)
        )
    candidates.extend([[column] for column, descriptor in descriptors if re.search(r"\bunique\b", descriptor, re.IGNORECASE)])
    constraints = structure.get("constraints")
    if isinstance(constraints, dict):
        candidates.extend([constraints.get("unique_key"), constraints.get("unique")])

    unique_constraints: list[tuple[str, ...]] = []
    for candidate in candidates:
        if not isinstance(candidate, list) or not candidate:
            continue
        groups = [candidate] if all(isinstance(value, str) for value in candidate) else candidate
        for group in groups:
            if not isinstance(group, list) or not group or not all(isinstance(value, str) for value in group):
                continue
            constraint_columns = tuple(group)
            if any(column not in columns for column in constraint_columns):
                continue
            unique_constraints.append(constraint_columns)

    return list(dict.fromkeys(unique_constraints))


def foreign_key_is_valid(
    source_rows: list[dict[str, Any]],
    source_columns: tuple[str, ...],
    target_rows: list[dict[str, Any]],
    target_columns: tuple[str, ...],
) -> bool:
    target_values = {
        value_tuple(row, target_columns)
        for row in target_rows
        if all(row.get(column) is not None for column in target_columns)
    }
    for row in source_rows:
        values = value_tuple(row, source_columns)
        if any(value is None for value in values):
            continue
        if values not in target_values:
            return False
    return True


def build_sql(json_dir: Path, schema: str) -> tuple[str, int, int, int, int]:
    paths = [
        path for path in sorted(json_dir.glob("*.json"))
        if path.stem != "astral_calculation_windows"
    ]
    if not paths:
        raise RuntimeError(f"No JSON files found in {json_dir}")

    tables = [load_json_table(path) for path in paths]
    table_defs: dict[str, dict[str, Any]] = {}
    for table in tables:
        if table["name"] in table_defs:
            raise ValueError(f"Duplicate table name: {table['name']!r}")
        rows = rows_from_data(table.get("data"))
        columns = columns_for_table(rows, table.get("structure"))
        column_types: dict[str, str] = {}
        for column in columns:
            values = [row.get(column) for row in rows]
            column_types[column] = infer_type(
                column,
                descriptor_for(table.get("structure"), column),
                values,
            )
        table_defs[table["name"]] = {
            "table": table,
            "rows": rows,
            "columns": columns,
            "column_types": column_types,
        }

    q_schema = quote_ident(schema)
    lines = [f"CREATE SCHEMA IF NOT EXISTS {q_schema};"]

    total_rows = 0
    primary_keys: set[tuple[str, tuple[str, ...]]] = set()
    unique_keys: set[tuple[str, tuple[str, ...]]] = set()
    foreign_keys: list[tuple[str, tuple[str, ...], str, tuple[str, ...]]] = []
    skipped_foreign_keys = 0

    for table in tables:
        table_def = table_defs[table["name"]]
        rows = table_def["rows"]
        columns = table_def["columns"]
        column_types = table_def["column_types"]

        create_columns = [
            f"  {quote_ident(column)} {'integer generated by default as identity' if table['name'] in IDENTITY_TABLES and column == 'id' else column_types[column]}"
            for column in columns
        ]
        lines.append("")
        lines.append(f"CREATE TABLE {q_schema}.{quote_ident(table['name'])} (")
        lines.append(",\n".join(create_columns))
        lines.append(");")

        for row in rows:
            total_rows += 1
            col_sql = ", ".join(quote_ident(column) for column in columns)
            values_sql = ", ".join(sql_value(row.get(column), column_types[column]) for column in columns)
            lines.append(
                f"INSERT INTO {q_schema}.{quote_ident(table['name'])} ({col_sql}) VALUES ({values_sql});"
            )

        id_columns = ("id",)
        if "id" in columns and unique_non_null(rows, id_columns) and complete_non_null(rows, id_columns):
            primary_keys.add((table["name"], id_columns))

    for table_name, table_def in table_defs.items():
        for columns in extract_unique_constraints(table_def["table"], table_def["columns"]):
            if not unique_nulls_not_distinct(table_def["rows"], columns):
                raise ValueError(f"{table_name}: declared unique constraint is violated for columns {columns!r}")
            if (table_name, columns) not in primary_keys:
                unique_keys.add((table_name, columns))

    for source_name, source_def in table_defs.items():
        for source_columns, target_name, target_columns in extract_foreign_keys(
            source_def["table"],
            source_def["columns"],
        ):
            target_def = table_defs.get(target_name)
            if not target_def:
                if (target_name, target_columns) in EXTERNAL_FOREIGN_KEY_TARGETS:
                    foreign_keys.append((source_name, source_columns, target_name, target_columns))
                    continue
                skipped_foreign_keys += 1
                continue
            if any(column not in target_def["columns"] for column in target_columns):
                skipped_foreign_keys += 1
                continue
            if not unique_non_null(target_def["rows"], target_columns):
                skipped_foreign_keys += 1
                continue
            if not foreign_key_is_valid(
                source_def["rows"],
                source_columns,
                target_def["rows"],
                target_columns,
            ):
                skipped_foreign_keys += 1
                continue
            if (target_name, target_columns) not in primary_keys:
                unique_keys.add((target_name, target_columns))
            foreign_keys.append((source_name, source_columns, target_name, target_columns))

    for table_name, columns in sorted(primary_keys):
        name = constraint_name("pk", [table_name, *columns])
        col_sql = ", ".join(quote_ident(column) for column in columns)
        lines.append(
            f"ALTER TABLE {q_schema}.{quote_ident(table_name)} "
            f"ADD CONSTRAINT {quote_ident(name)} PRIMARY KEY ({col_sql});"
        )

    for table_name, columns in sorted(unique_keys):
        name = constraint_name("uq", [table_name, *columns])
        col_sql = ", ".join(quote_ident(column) for column in columns)
        lines.append(
            f"ALTER TABLE {q_schema}.{quote_ident(table_name)} "
            f"ADD CONSTRAINT {quote_ident(name)} UNIQUE NULLS NOT DISTINCT ({col_sql});"
        )

    for table_name, table_def in sorted(table_defs.items()):
        for check_name, expression in extract_check_constraints(table_def["table"]):
            name = constraint_name("ck", [table_name, check_name])
            lines.append(
                f"ALTER TABLE {q_schema}.{quote_ident(table_name)} "
                f"ADD CONSTRAINT {quote_ident(name)} CHECK ({expression});"
            )

        for columns in extract_indexes(table_def["table"], table_def["columns"]):
            name = constraint_name("idx", [table_name, *columns])
            col_sql = ", ".join(quote_ident(column) for column in columns)
            lines.append(
                f"CREATE INDEX IF NOT EXISTS {quote_ident(name)} "
                f"ON {q_schema}.{quote_ident(table_name)} ({col_sql});"
            )

    for source_name, source_columns, target_name, target_columns in foreign_keys:
        name = constraint_name("fk", [source_name, *source_columns, target_name, *target_columns])
        source_col_sql = ", ".join(quote_ident(column) for column in source_columns)
        target_col_sql = ", ".join(quote_ident(column) for column in target_columns)
        lines.append(
            f"ALTER TABLE {q_schema}.{quote_ident(source_name)} "
            f"ADD CONSTRAINT {quote_ident(name)} FOREIGN KEY ({source_col_sql}) "
            f"REFERENCES {q_schema}.{quote_ident(target_name)} ({target_col_sql});"
        )

        index_name = constraint_name("idx", [source_name, *source_columns])
        lines.append(
            f"CREATE INDEX IF NOT EXISTS {quote_ident(index_name)} "
            f"ON {q_schema}.{quote_ident(source_name)} ({source_col_sql});"
        )

    lines += [""]
    return "\n".join(lines), len(tables), total_rows, len(foreign_keys), skipped_foreign_keys



BASE_REVISION = "001"
MIGRATIONS_DIR = ROOT / "astral_calculator/src/infra/db/migrations"
JOB_SCOPE_MIGRATION = ROOT / "astral_llm/crates/astral_llm_infra/sql/007_calculation_job_scope.sql"
JOB_LEASE_MIGRATION = JOB_SCOPE_MIGRATION.with_name("008_calculation_job_lease.sql")
ADMISSION_MIGRATION = MIGRATIONS_DIR / "009_calculation_admission.sql"
GENERATION_SCHEMA = JOB_SCOPE_MIGRATION.with_name("llm_generation_runs.sql")
SERVICE_CATALOG = ROOT / "json_db/llm_integration_services.json"
PROFILE_DIR = ROOT / "config/natal_interpretation_profiles"
PROFILE_SCHEMA = ROOT / "astral_llm/crates/astral_llm_infra/sql/llm_interpretation_profiles.sql"
REVISION_TABLE = "astral_calculation_schema_revisions"
REQUIRED_PROFILES = {
    "natal_basic", "natal_light", "natal_premium", "natal_premium_plus", "natal_simplified",
}


def migration_files() -> list[tuple[str, Path]]:
    files = []
    for path in sorted(MIGRATIONS_DIR.glob("*.sql")):
        if path == ADMISSION_MIGRATION:
            continue
        match = re.fullmatch(r"(\d{3})_[a-z0-9_]+\.sql", path.name)
        if not match:
            raise ValueError(f"Nom de migration invalide : {path.name}")
        files.append((match.group(1), path))
    expected = [f"{number:03}" for number in range(2, 2 + len(files))]
    if [revision for revision, _ in files] != expected:
        raise ValueError("Les migrations doivent être uniques et consécutives depuis 002.")
    if JOB_SCOPE_MIGRATION.exists():
        if not files or files[-1][0] != "006":
            raise ValueError("La migration des jobs exige la révision 006.")
        files.append(("007", JOB_SCOPE_MIGRATION))
    if JOB_LEASE_MIGRATION.exists():
        if not files or files[-1][0] != "007":
            raise ValueError("La migration des prises exige la révision 007.")
        files.append(("008", JOB_LEASE_MIGRATION))
    if ADMISSION_MIGRATION.exists():
        if not files or files[-1][0] != "008":
            raise ValueError("La migration d'admission exige la révision 008.")
        files.append(("009", ADMISSION_MIGRATION))
    return files


def admission_prerequisites() -> str:
    directory = GENERATION_SCHEMA.parent
    scripts = ("llm_canonical.sql", "llm_provider_catalog.sql",
               "llm_i18n_canonical.sql", "llm_audit_extensions.sql")
    parts = [generation_prerequisites()]
    for filename in scripts:
        contents = (directory / filename).read_text(encoding="utf-8")
        tables = re.findall(r"^CREATE TABLE IF NOT EXISTS (\w+)", contents, re.MULTILINE)
        if not tables:
            raise ValueError(f"Tables introuvables dans {filename}.")
        names = ", ".join(quote_literal("public." + table) for table in tables)
        script = quote_literal(contents)
        parts.append(f"""
        DO $prerequisite$ DECLARE present integer; BEGIN
            SELECT count(*) INTO present FROM unnest(ARRAY[{names}]) AS name
                WHERE to_regclass(name) IS NOT NULL;
            IF present = 0 THEN
                EXECUTE {script};
            ELSIF present <> {len(tables)} THEN
                RAISE EXCEPTION 'Prérequis LLM partiels : %', {quote_literal(filename)};
            END IF;
        END $prerequisite$;
        """)
    return "\n".join(parts)


def job_catalog() -> tuple[list[dict[str, Any]], list[str], list[str]]:
    table = load_json_table(SERVICE_CATALOG)
    rows = rows_from_data(table["data"])
    protected = [row["service_code"] for row in rows
                 if row["orchestration_mode"] != "interpretation_only"]
    supplied = [row["service_code"] for row in rows
                if row["orchestration_mode"] == "interpretation_only"]
    if len(set(protected)) != 11 or len(set(supplied)) != 5 or len(rows) != 16:
        raise ValueError("Catalogue des jobs incomplet ou ambigu.")
    if any(row["supports_mercure"] for row in rows if row["service_code"] in protected):
        raise ValueError("Les jobs de calcul ne doivent pas publier sur Mercure.")
    return rows, protected, supplied


def job_catalog_migration() -> str:
    rows, protected, _ = job_catalog()
    codes = ", ".join(quote_literal(code) for code in protected)
    statements = [f"""
    INSERT INTO public.llm_protected_run_ids (run_id)
    SELECT run_id FROM public.llm_jobs WHERE service_code IN ({codes})
    UNION
    SELECT generation_run_id FROM public.llm_jobs
    WHERE service_code IN ({codes}) AND generation_run_id IS NOT NULL
    ON CONFLICT DO NOTHING;
    """]
    columns = list(rows[0])
    fields = ", ".join(quote_ident(column) for column in columns)
    for row in rows:
        if row["service_code"] not in protected:
            continue
        value = quote_literal(json.dumps(row, ensure_ascii=False))
        code = quote_literal(row["service_code"])
        statements.append(
            f"UPDATE public.llm_integration_services SET ({fields}) = "
            f"(SELECT {fields} FROM jsonb_populate_record(NULL::public.llm_integration_services, {value}::jsonb)) "
            f"WHERE service_code = {code};"
        )
    return "\n".join(statements)


def generation_prerequisites() -> str:
    tables = ("llm_generation_runs", "llm_generation_payloads", "llm_generation_prompt_traces",
              "llm_natal_fact_explanations", "llm_natal_explanation_facts",
              "llm_natal_explanation_translations")
    missing = " OR ".join(f"to_regclass('public.{table}') IS NULL" for table in tables)
    # This versioned script contains ordinary statements without quoted semicolons.
    statements = [part.strip() for part in GENERATION_SCHEMA.read_text(encoding="utf-8").split(";")
                  if part.strip()]
    commands = "\n".join(f"EXECUTE {quote_literal(statement)};" for statement in statements)
    return f"""
    DO $prerequisites$ BEGIN
        IF {missing} THEN
            {commands}
        END IF;
    END $prerequisites$;
    """


def job_schema_checks() -> tuple[str, str]:
    rows, protected, _ = job_catalog()
    expected = quote_literal(json.dumps(rows, ensure_ascii=False))
    codes = ", ".join(quote_literal(code) for code in protected)
    columns = ", ".join(quote_literal(column) for column in rows[0])
    temporary = """
    CREATE TEMP TABLE expected_job_scope (
        job_contract_version text, resume_secret_hash text,
        CONSTRAINT chk_llm_jobs_scope CHECK (
            (job_contract_version IS NULL AND resume_secret_hash IS NULL)
            OR (job_contract_version IS NOT NULL
                AND job_contract_version = 'integration_job_request_v2'
                AND resume_secret_hash IS NOT NULL
                AND resume_secret_hash ~ '^[0-9a-f]{64}$'))
    ) ON COMMIT DROP;
    """
    checks = f"""
    IF to_regclass('public.llm_jobs') IS NULL OR to_regclass('public.llm_generation_runs') IS NULL
       OR to_regclass('public.llm_protected_run_ids') IS NULL THEN
        RAISE EXCEPTION 'Prérequis des jobs absents';
    END IF;
    IF NOT EXISTS (
        SELECT 1 FROM pg_constraint WHERE conrelid = 'public.llm_jobs'::regclass
          AND conname = 'chk_llm_jobs_scope' AND convalidated
          AND pg_get_constraintdef(oid) = (
              SELECT pg_get_constraintdef(oid) FROM pg_constraint
              WHERE conrelid = 'pg_temp.expected_job_scope'::regclass AND conname = 'chk_llm_jobs_scope')
    ) OR EXISTS (
        SELECT 1 FROM (VALUES
            ('uq_llm_jobs_legacy_scope', ARRAY['tenant_id','idempotency_key'],
             '(job_contract_version IS NULL)'),
            ('uq_llm_jobs_protected_scope', ARRAY['tenant_id','api_key_id','resume_secret_hash','idempotency_key'],
             '(job_contract_version IS NOT NULL)')
        ) expected(name, columns, predicate)
        WHERE NOT EXISTS (
            SELECT 1 FROM pg_index i JOIN pg_class c ON c.oid = i.indexrelid
            WHERE i.indrelid = 'public.llm_jobs'::regclass AND c.relname = expected.name
              AND i.indisvalid AND i.indisunique AND i.indexprs IS NULL
              AND pg_get_expr(i.indpred, i.indrelid) = expected.predicate
              AND ARRAY(SELECT pg_get_indexdef(i.indexrelid, n, true)
                        FROM generate_series(1, i.indnkeyatts) n) = expected.columns
        )
    ) OR EXISTS (
        SELECT 1 FROM pg_constraint WHERE conrelid = 'public.llm_jobs'::regclass
          AND conname = 'llm_jobs_tenant_id_idempotency_key_key'
    ) OR EXISTS (
        SELECT 1 FROM pg_index i
        WHERE i.indrelid = 'public.llm_jobs'::regclass AND i.indisunique
          AND i.indpred IS NULL AND i.indnkeyatts = 2 AND i.indexprs IS NULL
          AND ARRAY(SELECT pg_get_indexdef(i.indexrelid, n, true)
                    FROM generate_series(1, i.indnkeyatts) n ORDER BY 1)
              = ARRAY['idempotency_key','tenant_id']
    ) THEN
        RAISE EXCEPTION 'Contraintes de portée des jobs invalides';
    END IF;
    IF NOT EXISTS (
        SELECT 1 FROM pg_constraint c
        JOIN pg_attribute a ON a.attrelid = c.conrelid AND a.attname = 'run_id'
        WHERE c.conrelid = 'public.llm_protected_run_ids'::regclass
          AND c.contype = 'p' AND c.conkey = ARRAY[a.attnum]::smallint[]
          AND a.atttypid = 'uuid'::regtype
    ) OR (SELECT count(*) FROM pg_attribute
          WHERE attrelid = 'public.llm_protected_run_ids'::regclass
            AND attnum > 0 AND NOT attisdropped) <> 1
      OR EXISTS (SELECT 1 FROM pg_constraint
                 WHERE conrelid = 'public.llm_protected_run_ids'::regclass AND contype = 'f')
    THEN RAISE EXCEPTION 'Table de réservation des identifiants invalide'; END IF;
    IF (SELECT count(*) FROM public.llm_integration_services) <> {len(rows)}
       OR EXISTS (
        SELECT 1 FROM jsonb_array_elements({expected}::jsonb) expected(row)
        LEFT JOIN public.llm_integration_services s ON s.service_code = expected.row->>'service_code'
        WHERE s.service_code IS NULL OR
          (SELECT jsonb_object_agg(k, to_jsonb(s)->k) FROM unnest(ARRAY[{columns}]) k)
              IS DISTINCT FROM expected.row
    ) THEN RAISE EXCEPTION 'Catalogue des jobs différent de la source'; END IF;
    IF EXISTS (
        SELECT 1 FROM public.llm_jobs j
        WHERE j.service_code IN ({codes}) AND (
            NOT EXISTS (SELECT 1 FROM public.llm_protected_run_ids p WHERE p.run_id = j.run_id)
            OR (j.generation_run_id IS NOT NULL AND NOT EXISTS (
                SELECT 1 FROM public.llm_protected_run_ids p WHERE p.run_id = j.generation_run_id))
        )
    ) THEN RAISE EXCEPTION 'Réservations des identifiants protégés incomplètes'; END IF;
    """
    return temporary, checks


def job_lease_checks() -> tuple[str, str]:
    migration = JOB_LEASE_MIGRATION.read_text(encoding="utf-8")
    constraints = []
    for statement in migration.split(";"):
        match = re.search(r"ADD CONSTRAINT (chk_llm_jobs_(?:lease_token|lease|progress)) (CHECK[\s\S]*)", statement)
        if match:
            constraints.append(f"CONSTRAINT {match.group(1)} {match.group(2).strip()}")
    if len(constraints) != 3:
        raise ValueError("Contraintes de possession introuvables dans la migration 008.")
    temporary = """
    CREATE TEMP TABLE expected_job_lease (
        status text, stale_after timestamptz, lease_token bigint NOT NULL DEFAULT 0,
        lease_owner text, lease_run_id uuid, progress_json jsonb,
        """ + ",\n".join(constraints) + """
    ) ON COMMIT DROP;
    """
    checks = """
    IF EXISTS (
        SELECT 1 FROM pg_attribute expected
        LEFT JOIN pg_attribute actual ON actual.attrelid = 'public.llm_jobs'::regclass
            AND actual.attname = expected.attname AND actual.attnum > 0 AND NOT actual.attisdropped
        LEFT JOIN pg_attrdef ed ON ed.adrelid = expected.attrelid AND ed.adnum = expected.attnum
        LEFT JOIN pg_attrdef ad ON ad.adrelid = actual.attrelid AND ad.adnum = actual.attnum
        WHERE expected.attrelid = 'pg_temp.expected_job_lease'::regclass
          AND expected.attname IN ('lease_token', 'lease_owner', 'lease_run_id', 'progress_json')
          AND (actual.attnum IS NULL OR actual.atttypid <> expected.atttypid
               OR actual.attnotnull <> expected.attnotnull
               OR pg_get_expr(ad.adbin, ad.adrelid) IS DISTINCT FROM pg_get_expr(ed.adbin, ed.adrelid))
    ) OR EXISTS (
        SELECT 1 FROM pg_constraint expected
        WHERE expected.conrelid = 'pg_temp.expected_job_lease'::regclass AND expected.contype = 'c'
          AND NOT EXISTS (
              SELECT 1 FROM pg_constraint actual WHERE actual.conrelid = 'public.llm_jobs'::regclass
                AND actual.conname = expected.conname AND actual.convalidated
                AND pg_get_constraintdef(actual.oid) = pg_get_constraintdef(expected.oid))
    ) THEN RAISE EXCEPTION 'Schéma de possession des jobs invalide'; END IF;
    IF EXISTS (
        SELECT 1 FROM public.llm_jobs j WHERE j.status = 'running'
          AND j.job_contract_version = 'integration_job_request_v2'
          AND NOT EXISTS (SELECT 1 FROM public.llm_protected_run_ids p WHERE p.run_id = j.lease_run_id)
    ) THEN RAISE EXCEPTION 'Identifiant de prise protégé non réservé'; END IF;
    """
    return temporary, checks


def profile_sql(profile_dir: Path = PROFILE_DIR) -> str:
    profiles = [json.loads(path.read_text(encoding="utf-8")) for path in sorted(profile_dir.glob("*.json"))]
    codes = [profile.get("profile_code") for profile in profiles]
    if len(codes) != len(REQUIRED_PROFILES) or set(codes) != REQUIRED_PROFILES:
        raise ValueError("Les cinq profils d'interprétation requis doivent être présents une seule fois.")
    statements = [PROFILE_SCHEMA.read_text(encoding="utf-8")]
    for profile in profiles:
        if profile.get("product_code") != "natal_prompter" or not profile.get("schema_version"):
            raise ValueError(f"Profil invalide : {profile.get('profile_code')}")
        values = [
            quote_literal(profile["profile_code"]),
            quote_literal(profile["product_code"]),
            quote_literal(profile["schema_version"]),
            quote_literal(json.dumps(profile, ensure_ascii=False)) + "::jsonb",
        ]
        statements.append(
            "INSERT INTO public.llm_interpretation_profiles "
            "(profile_code, product_code, schema_version, profile_json) VALUES ("
            + ", ".join(values) + ");"
        )
    return "\n".join(statements)


def target_psql(container: str, database: str, user: str, sql: str) -> str:
    if not all(re.fullmatch(r"[A-Za-z0-9_][A-Za-z0-9_.-]*", value) for value in (container, database, user)):
        raise ValueError("Conteneur, base et utilisateur explicites requis.")
    if container == "isolated-recette-direct":
        if os.environ.get("ASTRAL_CALCULATION_BOOTSTRAP_TEST_HOST") != "astral-calcul-p5-pg" or user != "postgres":
            raise ValueError("Transport PostgreSQL de recette non autorisé.")
        command = ["psql", "-h", "astral-calcul-p5-pg", "-p", "5432"]
    else:
        command = [
            "docker", "exec", "-i", container, "env", "-i",
            "PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin", "LC_ALL=C.UTF-8",
            "psql", "-h", "/var/run/postgresql", "-p", "5432",
        ]
    command += ["-X", "-q", "-t", "-A", "-v", "ON_ERROR_STOP=1", "-U", user, "-d", database]
    result = subprocess.run(command, input=sql.encode("utf-8"), capture_output=True)
    if result.returncode:
        raise RuntimeError(result.stderr.decode("utf-8", errors="replace").strip())
    return result.stdout.decode("utf-8").strip()


def window_schema_checks() -> tuple[str, str]:
    migration = (MIGRATIONS_DIR / "006_calculation_windows.sql").read_text(encoding="utf-8")
    definition = migration.split("CREATE TABLE IF NOT EXISTS public.astral_calculation_windows (", 1)[1]
    definition = definition.split("\n);", 1)[0]
    temporary = "CREATE TEMP TABLE expected_calculation_windows (" + definition + "\n) ON COMMIT DROP;"
    checks = """
    IF (SELECT count(DISTINCT jsonb_build_array(
        (SELECT jsonb_agg(jsonb_build_array(a.attname, format_type(a.atttypid, a.atttypmod),
                    a.attnotnull, a.attidentity, pg_get_expr(d.adbin, d.adrelid)) ORDER BY a.attname)
         FROM pg_attribute a LEFT JOIN pg_attrdef d ON d.adrelid = a.attrelid AND d.adnum = a.attnum
         WHERE a.attrelid = t.oid AND a.attnum > 0 AND NOT a.attisdropped),
        (SELECT jsonb_agg(pg_get_constraintdef(c.oid) ORDER BY pg_get_constraintdef(c.oid))
         FROM pg_constraint c WHERE c.conrelid = t.oid)
    )) FROM (VALUES ('public.astral_calculation_windows'::regclass),
                    ('pg_temp.expected_calculation_windows'::regclass)) t(oid)) <> 1 OR EXISTS (
        SELECT 1 FROM (VALUES
            ('ix_calculation_windows_expiry', ARRAY['expires_at', 'id']),
            ('ix_calculation_windows_purge', ARRAY['purge_at', 'id']),
            ('ix_calculation_windows_scope', ARRAY['scope_hash'])
        ) expected(name, columns)
        WHERE NOT EXISTS (
            SELECT 1 FROM pg_index i JOIN pg_class c ON c.oid = i.indexrelid
            WHERE i.indrelid = 'public.astral_calculation_windows'::regclass
              AND c.relname = expected.name AND i.indisvalid AND NOT i.indisunique
              AND i.indpred IS NULL AND i.indexprs IS NULL
              AND ARRAY(SELECT pg_get_indexdef(i.indexrelid, n, true)
                        FROM generate_series(1, i.indnkeyatts) n) = expected.columns
        )
    ) THEN
        RAISE EXCEPTION 'Schéma des fenêtres de calcul incomplet ou modifié';
    END IF;
"""
    return temporary, checks


def reference_checks(strict: bool = True, read_only: bool = False) -> str:
    names = [load_json_table(path)["name"] for path in sorted(DEFAULT_JSON_DIR.glob("*.json"))]
    has_windows = any(revision == "006" for revision, _ in migration_files())
    if not has_windows:
        names = [name for name in names if name != "astral_calculation_windows"]
    if not strict:
        # These tables are introduced by migration 003 on an existing installation.
        names = [name for name in names if name not in {
            "astral_calculation_profiles", "astral_calculation_profile_aspects",
            "astral_calculation_windows",
        }]
    if not names:
        raise ValueError("Référentiel JSON absent.")
    required = names + ["llm_interpretation_profiles"]
    missing = " OR ".join(f"to_regclass({quote_literal('public.' + name)}) IS NULL" for name in required)
    profiles = ", ".join(quote_literal(code) for code in sorted(REQUIRED_PROFILES))
    row_checks = ""
    temporary = ""
    if strict:
        has_admission = any(revision == "009" for revision, _ in migration_files())
        temporary, window_checks = window_schema_checks() if has_windows and not (read_only and has_admission) else ("", "")
        has_jobs = any(revision == "007" for revision, _ in migration_files())
        job_temporary, job_checks = job_schema_checks() if has_jobs and not (read_only and has_admission) else ("", "")
        temporary += job_temporary
        has_leases = any(revision == "008" for revision, _ in migration_files())
        lease_temporary, lease_checks = job_lease_checks() if has_leases and not (read_only and has_admission) else ("", "")
        temporary += lease_temporary
        expected_catalog = quote_literal(json.dumps(job_catalog()[0], ensure_ascii=False)) if has_admission else "null"
        admission_checks = f"""
    IF EXISTS (
        SELECT 1 FROM public.llm_jobs j WHERE j.status = 'running'
          AND j.job_contract_version = 'integration_job_request_v2'
          AND NOT EXISTS (SELECT 1 FROM public.llm_protected_run_ids p WHERE p.run_id = j.lease_run_id)
    ) THEN RAISE EXCEPTION 'Identifiant de prise protégé non réservé'; END IF;
    IF NOT public.astral_calculation_admission_ready({expected_catalog}::jsonb) THEN
        RAISE EXCEPTION 'Admission de calcul incompatible';
    END IF;
    IF to_regclass('public.astral_calculation_id_reservations') IS NULL OR NOT EXISTS (
        SELECT 1 FROM pg_trigger WHERE tgrelid = 'public.astral_chart_calculations'::regclass
          AND tgname = 'astral_chart_id_reservation_guard' AND tgenabled = 'O'
    ) THEN RAISE EXCEPTION 'Réservation des identifiants absente'; END IF;
    IF (SELECT count(*) FROM public.astral_calculation_id_reservations
        WHERE singleton AND high_water BETWEEN 0 AND 2147483646) <> 1 THEN
        RAISE EXCEPTION 'Réservation des identifiants invalide';
    END IF;
    IF to_regclass('public.llm_model_characteristics') IS NULL
       OR to_regclass('public.llm_generation_steps') IS NULL
       OR to_regclass('public.llm_generation_prompt_traces') IS NULL
       OR to_regclass('public.llm_natal_explanation_translations') IS NULL THEN
        RAISE EXCEPTION 'Prérequis de lecture LLM incomplets';
    END IF;
    """ if has_admission else ""
        counts = []
        for path in sorted(DEFAULT_JSON_DIR.glob("*.json")):
            table = load_json_table(path)
            if table["name"] not in names:
                continue
            count = len(rows_from_data(table.get("data")))
            counts.append(f"({quote_literal(table['name'])}, {count})")
        values = ", ".join(counts)
        sql, _, _, _, skipped = build_sql(DEFAULT_JSON_DIR, "public")
        if skipped:
            raise ValueError("Reference constraints could not be generated.")
        constraints = re.findall(r'ADD CONSTRAINT "([^"]+)" (?:PRIMARY KEY|UNIQUE|CHECK|FOREIGN KEY)', sql)
        expected_constraints = ", ".join(quote_literal(name) for name in constraints)
        row_checks = f"""
    IF NOT EXISTS (
        SELECT 1 FROM pg_constraint WHERE conrelid = 'public.llm_integration_services'::regclass
          AND contype = 'p' AND conkey = ARRAY[(SELECT attnum FROM pg_attribute
              WHERE attrelid = 'public.llm_integration_services'::regclass
                AND attname = 'service_code')]::smallint[]
    ) OR NOT EXISTS (
        SELECT 1 FROM information_schema.columns WHERE table_schema = 'public'
          AND table_name = 'llm_integration_services' AND column_name = 'updated_at'
    ) THEN
        RAISE EXCEPTION 'Catalogue des services incomplet';
    END IF;
    {window_checks}
    {job_checks}
    {lease_checks}
    {admission_checks}
    IF NOT public.astral_projection_catalog_ready() THEN
        RAISE EXCEPTION 'Catalogue de projection incomplet';
    END IF;
    IF NOT public.astral_calculation_catalog_ready() THEN
        RAISE EXCEPTION 'Catalogue de calcul incomplet ou ambigu';
    END IF;
    FOR item IN SELECT * FROM (VALUES {values}) AS expected(name, minimum)
    LOOP
        EXECUTE format('SELECT count(*) FROM public.%I', item.name) INTO actual;
        IF actual < item.minimum THEN
            RAISE EXCEPTION 'Données de référence incomplètes pour %', item.name;
        END IF;
    END LOOP;
    IF EXISTS (
        SELECT 1 FROM unnest(ARRAY[{expected_constraints}]) AS expected(name)
        WHERE NOT EXISTS (
            SELECT 1 FROM pg_constraint c
            JOIN pg_namespace n ON n.oid = c.connamespace
            WHERE n.nspname = 'public' AND c.conname = expected.name AND c.convalidated
        )
    ) THEN
        RAISE EXCEPTION 'Contraintes de reference incompletes';
    END IF;"""
    return f"""
DO $checks$
DECLARE item record; actual bigint;
BEGIN
    IF {missing} THEN
        RAISE EXCEPTION 'Schéma de référence incomplet';
    END IF;
    IF (SELECT count(*) FROM public.llm_interpretation_profiles
        WHERE profile_code IN ({profiles}) AND product_code = 'natal_prompter'
          AND is_active AND profile_json->>'profile_code' = profile_code) <> {len(REQUIRED_PROFILES)} THEN
        RAISE EXCEPTION 'Profils d''interprétation incomplets';
    END IF;
    {temporary}{row_checks}
END $checks$;
"""


def installation_sql(current: str | None, expected: str, from_revision: str | None = None, admission_closed: bool = False) -> str:
    migrations = migration_files()
    latest = migrations[-1][0] if migrations else BASE_REVISION
    if expected != latest:
        raise ValueError(f"Révision attendue {expected}, sources disponibles {latest}.")
    versions = [BASE_REVISION] + [revision for revision, _ in migrations]
    if current is not None and current not in versions:
        raise ValueError(f"Révision de départ inconnue : {current}.")
    if from_revision is not None and (current is not None or from_revision != BASE_REVISION):
        raise ValueError("La reprise sans marqueur exige explicitement la révision 001.")
    parts = [
        "BEGIN;",
        "SET LOCAL search_path = public, pg_catalog;",
        "SELECT pg_advisory_xact_lock(846293701);",
        """DO $guard$ BEGIN
        IF current_schema() <> 'public' THEN RAISE EXCEPTION 'Schéma inattendu'; END IF;
        END $guard$;""",
    ]
    upgrading = from_revision is not None or (current is not None and current != expected)
    if upgrading:
        if not admission_closed:
            raise ValueError("Fermer l'admission et drainer les services avant une migration (--admission-closed).")
        parts.append("""DO $drain$ DECLARE active_jobs bigint; BEGIN
        IF to_regclass('public.llm_jobs') IS NOT NULL THEN
            EXECUTE 'SELECT count(*) FROM public.llm_jobs WHERE status IN (''queued'', ''running'')'
                INTO active_jobs;
            IF active_jobs > 0 THEN
                RAISE EXCEPTION 'Jobs en attente ou en cours, migration refusée';
            END IF;
        END IF;
        IF EXISTS (SELECT 1 FROM pg_stat_activity
            WHERE datname = current_database() AND pid <> pg_backend_pid()
              AND backend_type IS DISTINCT FROM 'autovacuum worker') THEN
            RAISE EXCEPTION 'Connexions encore présentes, migration refusée';
        END IF;
        END $drain$;""")
    if current is None and from_revision is None:
        parts.append("""DO $guard$ BEGIN
        IF EXISTS (SELECT 1 FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace
            WHERE n.nspname = 'public' AND c.relkind IN ('r','p','v','m','S','f')) THEN
            RAISE EXCEPTION 'Base non vide sans révision, import refusé';
        END IF;
        END $guard$;""")
        reference_sql, _, _, _, skipped = build_sql(DEFAULT_JSON_DIR, "public")
        if skipped:
            raise ValueError(f"Import refusé : {skipped} clés étrangères ignorées.")
        parts.extend([profile_sql(), reference_sql])
        current = BASE_REVISION
        parts.append(f"CREATE TABLE public.{REVISION_TABLE} (revision text PRIMARY KEY);")
        parts.append(f"INSERT INTO public.{REVISION_TABLE} VALUES ({quote_literal(current)});")
    elif from_revision:
        parts.append(f"""DO $guard$ BEGIN
        IF to_regclass('public.{REVISION_TABLE}') IS NOT NULL THEN
            RAISE EXCEPTION 'Révision déjà présente';
        END IF;
        END $guard$;""")
        parts.append(reference_checks(strict=False))
        current = from_revision
        parts.append(f"CREATE TABLE public.{REVISION_TABLE} (revision text PRIMARY KEY);")
        parts.append(f"INSERT INTO public.{REVISION_TABLE} VALUES ({quote_literal(current)});")
    else:
        parts.append(f"""DO $guard$ BEGIN
        IF (SELECT count(*) FROM public.{REVISION_TABLE}) <> 1
           OR NOT EXISTS (SELECT 1 FROM public.{REVISION_TABLE} WHERE revision = {quote_literal(current or '')}) THEN
            RAISE EXCEPTION 'Révision modifiée pendant la préparation';
        END IF;
        END $guard$;""")
        parts.append(reference_checks(strict=False))
    for revision, path in migrations:
        if versions.index(revision) > versions.index(current):
            parts.extend([
                generation_prerequisites() if revision == "007" else "",
                admission_prerequisites() if revision == "009" else "",
                path.read_text(encoding="utf-8"),
                job_catalog_migration() if revision == "007" else "",
                f"UPDATE public.{REVISION_TABLE} SET revision = {quote_literal(revision)};",
            ])
    parts.extend([reference_checks(), "COMMIT;"])
    return "\n".join(parts)


def chart_sequence_guard_sql() -> str:
    return """
    DO $sequence$ DECLARE seq regclass; BEGIN
        seq := pg_get_serial_sequence('public.astral_chart_calculations', 'id')::regclass;
        IF seq IS NULL OR NOT has_sequence_privilege(seq, 'SELECT') OR NOT EXISTS (
            SELECT 1 FROM pg_sequence WHERE seqrelid = seq AND seqtypid = 'integer'::regtype
                AND seqincrement = 1 AND seqmin = 1 AND seqmax = 2147483647 AND NOT seqcycle
        ) THEN RAISE EXCEPTION 'Séquence de chartes non contrôlable'; END IF;
    END $sequence$;
    """


def chart_id_high_water_sql(has_reservation: bool) -> str:
    prior = "(SELECT high_water FROM public.astral_calculation_id_reservations WHERE singleton)" if has_reservation else "0"
    return f"""
    BEGIN;
    {chart_drain_sql()}
    LOCK TABLE public.astral_chart_calculations IN SHARE MODE NOWAIT;
    {chart_sequence_guard_sql()}
    SELECT GREATEST(
        COALESCE((SELECT max(id)::bigint FROM public.astral_chart_calculations), 0),
        COALESCE(pg_sequence_last_value(
            pg_get_serial_sequence('public.astral_chart_calculations', 'id')::regclass), 0),
        COALESCE({prior}, 0)
    );
    COMMIT;
    """


def chart_drain_sql() -> str:
    return """
    DO $drain$ DECLARE active_jobs bigint; BEGIN
        IF EXISTS (SELECT 1 FROM pg_stat_activity
            WHERE datname = current_database() AND pid <> pg_backend_pid()
              AND backend_type IS DISTINCT FROM 'autovacuum worker') THEN
            RAISE EXCEPTION 'Connexions encore présentes, réservation refusée';
        END IF;
        IF to_regclass('public.llm_jobs') IS NOT NULL THEN
            EXECUTE 'SELECT count(*) FROM public.llm_jobs WHERE status IN (''queued'', ''running'')'
                INTO active_jobs;
            IF active_jobs > 0 THEN RAISE EXCEPTION 'Jobs non drainés'; END IF;
        END IF;
    END $drain$;
    """


def reserve_chart_ids_sql(high_water: int) -> str:
    if not 0 <= high_water < 2147483647:
        raise ValueError("Borne des identifiants hors de la plage integer.")
    guard = ADMISSION_MIGRATION.read_text(encoding="utf-8")
    return f"""
    BEGIN;
    SELECT pg_advisory_xact_lock(846293701);
    {chart_drain_sql()}
    LOCK TABLE public.astral_chart_calculations IN ACCESS EXCLUSIVE MODE NOWAIT;
    {chart_sequence_guard_sql()}
    {guard}
    DO $reserve$
    DECLARE seq regclass; seq_high bigint; chart_high bigint; prior_high bigint; ceiling bigint;
    BEGIN
        seq := pg_get_serial_sequence('public.astral_chart_calculations', 'id')::regclass;
        IF seq IS NULL THEN RAISE EXCEPTION 'Séquence de chartes absente'; END IF;
        seq_high := COALESCE(pg_sequence_last_value(seq), 0);
        SELECT COALESCE(max(id)::bigint, 0) INTO chart_high FROM public.astral_chart_calculations;
        SELECT high_water INTO STRICT prior_high FROM public.astral_calculation_id_reservations
            WHERE singleton FOR UPDATE;
        ceiling := GREATEST({high_water}::bigint, seq_high, chart_high, prior_high);
        IF ceiling >= 2147483647 THEN RAISE EXCEPTION 'Plage integer épuisée'; END IF;
        UPDATE public.astral_calculation_id_reservations SET high_water = ceiling WHERE singleton;
        EXECUTE format('ALTER SEQUENCE %s RESTART WITH %s', seq, ceiling + 1);
    END $reserve$;
    COMMIT;
    """


def main() -> None:
    parser = argparse.ArgumentParser(description="Initialiser ou mettre à niveau une cible PostgreSQL explicite.")
    parser.add_argument("--print-revision", action="store_true")
    parser.add_argument("--container")
    parser.add_argument("--database")
    parser.add_argument("--user")
    parser.add_argument("--expected-revision")
    parser.add_argument("--from-revision", help="Adopter explicitement une base historique complète sans marqueur.")
    parser.add_argument("--admission-closed", action="store_true", help="Confirmer la fermeture de l'admission et le drainage avant mise a niveau.")
    parser.add_argument("--verify-only", action="store_true")
    parser.add_argument("--dry-run", action="store_true", help="Afficher les comptes de référence sans connexion.")
    operations = parser.add_mutually_exclusive_group()
    operations.add_argument("--read-chart-id-high-water", action="store_true")
    operations.add_argument("--reserve-chart-ids", type=int, metavar="HIGH_WATER")
    args = parser.parse_args()
    if args.print_revision:
        migrations = migration_files()
        print(migrations[-1][0] if migrations else BASE_REVISION)
        return
    if args.dry_run:
        _, tables, rows, keys, skipped = build_sql(DEFAULT_JSON_DIR, "public")
        profile_sql()
        print(f"{tables} tables, {rows} lignes, {keys} clés étrangères, {skipped} ignorées.")
        return
    if not all((args.container, args.database, args.user)):
        parser.error("--container, --database et --user sont obligatoires")
    def execute(sql: str) -> str:
        return target_psql(args.container, args.database, args.user, sql)
    identity = execute("SELECT current_database() || '|' || current_schema() || '|' || current_user;")
    if identity != f"{args.database}|public|{args.user}":
        raise RuntimeError(f"Identité de cible inattendue : {identity}")
    if args.read_chart_id_high_water:
        if not args.admission_closed:
            parser.error("Fermer l'admission et déconnecter les producteurs (--admission-closed).")
        installed = execute("SELECT to_regclass('public.astral_calculation_id_reservations') IS NOT NULL")
        print(execute(chart_id_high_water_sql(installed == "t")))
        return
    if args.reserve_chart_ids is not None:
        if not args.admission_closed:
            parser.error("Fermer l'admission et déconnecter les producteurs (--admission-closed).")
        execute(reserve_chart_ids_sql(args.reserve_chart_ids))
        print(f"{args.database}: identifiants réservés jusqu'à {args.reserve_chart_ids}.")
        return
    if not args.expected_revision:
        parser.error("--expected-revision est obligatoire")
    marker = execute(f"SELECT coalesce(to_regclass('public.{REVISION_TABLE}')::text, '');")
    current = execute(f"SELECT revision FROM public.{REVISION_TABLE};") if marker else None
    if args.verify_only:
        if current != args.expected_revision or args.from_revision:
            raise RuntimeError(f"Révision attendue {args.expected_revision}, trouvée {current}.")
        latest = migration_files()
        if args.expected_revision != (latest[-1][0] if latest else BASE_REVISION):
            raise RuntimeError("Révision attendue incompatible avec les sources.")
        execute("BEGIN READ ONLY;\n" + reference_checks(read_only=True) + "\nCOMMIT;")
    else:
        execute(installation_sql(current, args.expected_revision, args.from_revision, args.admission_closed))
    print(f"{args.database}: révision {args.expected_revision} vérifiée.")


if __name__ == "__main__":
    main()
