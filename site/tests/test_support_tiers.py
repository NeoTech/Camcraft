"""Provenance: shipped post support-tier table and validation rules from issue #5162 and crates/app/src/posting_files.rs."""

import hashlib
from pathlib import Path
import re
import tomllib
import unittest


ROOT = Path(__file__).resolve().parents[2]
SITE = Path(__file__).resolve().parents[1]
POSTING_FILES = ROOT / "crates/app/src/posting_files.rs"
POSTING_AGIE = ROOT / "crates/app/src/posting_agie.rs"
POSTS_DIR = ROOT / "assets/posts"
SUPPORT_TOML = SITE / "data/support.toml"

VALID_FEATURES = (
    "3-axis-contour",
    "3d",
    "drill",
    "tap",
    "probe",
    "4-axis",
    "5-axis",
    "turning",
    "wire-2-axis",
    "wire-taper",
    "plasma",
    "other",
)
TIER_ORDER = ("Borked", "Bronze", "Silver", "Gold", "Platinum", "Native")
VALID_TIERS = ("Pending",) + TIER_ORDER
VALID_EVIDENCE = ("simulator", "air-cut", "measured-part")
REQUIRED_FIELDS = (
    "post",
    "machine",
    "control_model",
    "nc_software",
    "feature",
    "tier",
    "evidence",
    "release",
    "cps_sha256",
    "tester",
    "notes",
)
NON_EMPTY_FIELDS = ("post", "control_model", "nc_software", "release", "tester")
ALLOWED_FIELDS = set(REQUIRED_FIELDS) | {"older"}


def parse_builtins() -> list[tuple[str, str]]:
    """Return ordered (post_name, script_filename) pairs from BUILTINS."""
    files_src = POSTING_FILES.read_text(encoding="utf-8")
    agie_src = POSTING_AGIE.read_text(encoding="utf-8")

    agie_match = re.search(r'pub const POST:\s*&str\s*=\s*"([^"]+)";', agie_src)
    if not agie_match:
        raise AssertionError("Could not find POST constant in posting_agie.rs")
    agie_post = agie_match.group(1)

    block_match = re.search(
        r"pub const BUILTINS:\s*&\[\(&str,\s*AssetFile\)\]\s*=\s*&\[(.*?)\];",
        files_src,
        re.DOTALL,
    )
    if not block_match:
        raise AssertionError("Could not find BUILTINS array in posting_files.rs")

    entries: list[tuple[str, str]] = []
    entry_re = re.compile(r'\(\s*("[^"]+"|super::agie::POST)\s*,\s*AssetFile\("([^"]+)"\)\s*\)')
    for line in block_match.group(1).splitlines():
        stripped = line.strip()
        if not stripped or stripped.startswith("//"):
            continue
        match = entry_re.search(stripped)
        if not match:
            raise AssertionError(f"Unrecognized BUILTINS entry line: {stripped}")
        raw_name, script = match.groups()
        name = agie_post if raw_name == "super::agie::POST" else raw_name.strip('"')
        entries.append((name, script))

    if not entries:
        raise AssertionError("Parsed empty BUILTINS list")
    return entries


def cps_sha256(script: str) -> str:
    return hashlib.sha256((POSTS_DIR / script).read_bytes()).hexdigest()


def validate_support_toml(toml_text: str, builtins: dict[str, str]) -> list[dict]:
    data = tomllib.loads(toml_text)
    extra_top = set(data.keys()) - {"report"}
    if extra_top:
        raise ValueError(f"unexpected top-level TOML keys: {sorted(extra_top)}")

    rows = data.get("report", [])
    if not isinstance(rows, list):
        raise ValueError("'report' must be an array of [[report]] tables")

    for i, row in enumerate(rows):
        if not isinstance(row, dict):
            raise ValueError(f"row {i}: must be a table")
        missing = [k for k in REQUIRED_FIELDS if k not in row]
        if missing:
            raise ValueError(f"row {i}: missing required fields {missing}")
        unknown = sorted(set(row.keys()) - ALLOWED_FIELDS)
        if unknown:
            raise ValueError(f"row {i}: unknown fields {unknown}")

        for key in REQUIRED_FIELDS:
            if not isinstance(row[key], str):
                raise ValueError(f"row {i}: field '{key}' must be a string")
        for key in NON_EMPTY_FIELDS:
            if not row[key].strip():
                raise ValueError(f"row {i}: field '{key}' must not be blank")

        older = row.get("older", False)
        if not isinstance(older, bool):
            raise ValueError(f"row {i}: field 'older' must be a boolean")

        post = row["post"]
        if post not in builtins:
            raise ValueError(f"row {i}: unknown post '{post}'")

        feature = row["feature"]
        if feature not in VALID_FEATURES:
            raise ValueError(f"row {i}: unknown feature '{feature}'")

        tier = row["tier"]
        if tier not in VALID_TIERS:
            raise ValueError(f"row {i}: unknown tier '{tier}'")

        evidence = row["evidence"]
        if evidence not in VALID_EVIDENCE:
            raise ValueError(f"row {i}: unknown evidence '{evidence}'")

        digest = row["cps_sha256"]
        if not re.fullmatch(r"[0-9a-f]{64}", digest):
            raise ValueError(f"row {i}: cps_sha256 must be 64 lowercase hex chars, got '{digest}'")

        if tier in {"Platinum", "Gold", "Native"} and evidence != "measured-part":
            raise ValueError(f"row {i}: tier '{tier}' requires evidence 'measured-part', got '{evidence}'")
        if evidence in {"simulator", "air-cut"} and tier not in {"Pending", "Silver", "Bronze", "Borked"}:
            raise ValueError(f"row {i}: evidence '{evidence}' supports Silver at most, got '{tier}'")
        if tier == "Native":
            notes_lower = row["notes"].lower()
            if "maintainer" not in notes_lower or "measured" not in notes_lower:
                raise ValueError(
                    f"row {i}: tier 'Native' requires a note that the maintainers cut a measured part"
                )

        if not older:
            expected = cps_sha256(builtins[post])
            if digest != expected:
                raise ValueError(
                    f"row {i}: current row for '{post}' has stale cps_sha256 '{digest}' (current is '{expected}')"
                )

    return rows


def compute_current_tier(rows: list[dict], post: str) -> str:
    current = [r["tier"] for r in rows if r["post"] == post and not r.get("older", False)]
    if not current:
        return "Pending"
    for tier in TIER_ORDER:
        if tier in current:
            return tier
    return "Pending"


def format_report_toml(rows: list[dict]) -> str:
    chunks: list[str] = []
    for row in rows:
        lines = ["[[report]]"]
        for key, value in row.items():
            if isinstance(value, bool):
                lines.append(f"{key} = {'true' if value else 'false'}")
            else:
                escaped = value.replace("\\", "\\\\").replace('"', '\\"')
                lines.append(f'{key} = "{escaped}"')
        chunks.append("\n".join(lines))
    return "\n\n".join(chunks) + ("\n" if chunks else "")


def make_row(**overrides) -> dict:
    row = {
        "post": "LinuxCNC",
        "machine": "Tormach PCNC 1100",
        "control_model": "Mesa 7i76e",
        "nc_software": "LinuxCNC 2.9",
        "feature": "3-axis-contour",
        "tier": "Silver",
        "evidence": "air-cut",
        "release": "0.1.0",
        "cps_sha256": cps_sha256("linuxcnc.cps"),
        "tester": "@tester",
        "notes": "air cut above stock",
    }
    row.update(overrides)
    return row


class SupportTiersValidationTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.entries = parse_builtins()
        cls.builtins = dict(cls.entries)

    def test_builtins_posts_and_scripts_exist(self):
        self.assertEqual(len(self.entries), len(self.builtins), "duplicate post names in BUILTINS")
        self.assertGreaterEqual(len(self.entries), 31)
        self.assertEqual(self.builtins.get("Agie Wire EDM (AgieVision)"), "agie-native.cps")
        for name, script in self.entries:
            with self.subTest(post=name, script=script):
                self.assertTrue((POSTS_DIR / script).is_file(), f"missing post script {script}")

    def test_repo_support_toml_is_valid_and_appendable(self):
        text = SUPPORT_TOML.read_text(encoding="utf-8")
        rows = validate_support_toml(text, self.builtins)
        self.assertIsInstance(rows, list)

        appended = text + "\n" + format_report_toml([make_row()])
        appended_rows = validate_support_toml(appended, self.builtins)
        self.assertEqual(len(appended_rows), len(rows) + 1)

    def test_rejects_static_empty_report_array_with_table_array(self):
        broken = "report = []\n\n" + format_report_toml([make_row()])
        with self.assertRaises(tomllib.TOMLDecodeError):
            validate_support_toml(broken, self.builtins)

    def test_positive_valid_rows(self):
        rows = [
            make_row(tier="Silver", evidence="air-cut", machine=""),
            make_row(tier="Silver", evidence="simulator"),
            make_row(tier="Bronze", evidence="simulator"),
            make_row(tier="Borked", evidence="air-cut"),
            make_row(tier="Gold", evidence="measured-part"),
            make_row(tier="Platinum", evidence="measured-part"),
            make_row(
                tier="Native",
                evidence="measured-part",
                notes="maintainers cut a measured part on Haas VF-2",
            ),
            make_row(
                post="Haas",
                tier="Platinum",
                evidence="measured-part",
                cps_sha256="0" * 64,
                older=True,
            ),
        ]
        parsed = validate_support_toml(format_report_toml(rows), self.builtins)
        self.assertEqual(len(parsed), len(rows))

    def test_negative_missing_required_fields(self):
        for field in REQUIRED_FIELDS:
            with self.subTest(missing_field=field):
                row = make_row()
                del row[field]
                with self.assertRaisesRegex(ValueError, field):
                    validate_support_toml(format_report_toml([row]), self.builtins)

    def test_negative_blank_nonempty_fields_and_bad_types(self):
        for field in NON_EMPTY_FIELDS:
            with self.subTest(blank_field=field):
                row = make_row(**{field: "   "})
                with self.assertRaisesRegex(ValueError, field):
                    validate_support_toml(format_report_toml([row]), self.builtins)

        with self.subTest(case="older_string"):
            toml_text = format_report_toml([make_row()]) + 'older = "true"\n'
            with self.assertRaisesRegex(ValueError, "older"):
                validate_support_toml(toml_text, self.builtins)

        with self.subTest(case="unknown_row_key"):
            toml_text = format_report_toml([make_row(old=True)])
            with self.assertRaisesRegex(ValueError, "unknown fields"):
                validate_support_toml(toml_text, self.builtins)

        with self.subTest(case="unknown_top_level_key"):
            toml_text = 'extra = "bad"\n' + format_report_toml([make_row()])
            with self.assertRaisesRegex(ValueError, "unexpected top-level"):
                validate_support_toml(toml_text, self.builtins)

        with self.subTest(case="non_hex_sha256"):
            row = make_row(cps_sha256="not-a-sha256")
            with self.assertRaisesRegex(ValueError, "cps_sha256"):
                validate_support_toml(format_report_toml([row]), self.builtins)

    def test_negative_unknown_post_for_current_and_older_rows(self):
        for older in (False, True):
            with self.subTest(older=older):
                row = make_row(post="Nonexistent Control", cps_sha256="a" * 64, older=older)
                with self.assertRaisesRegex(ValueError, "unknown post"):
                    validate_support_toml(format_report_toml([row]), self.builtins)

    def test_negative_rules_and_stale_hash(self):
        cases = [
            ("unknown_feature", make_row(feature="5d"), "unknown feature"),
            ("unknown_tier", make_row(tier="Diamond"), "unknown tier"),
            ("unknown_evidence", make_row(evidence="bench"), "unknown evidence"),
            ("gold_air_cut", make_row(tier="Gold", evidence="air-cut"), "measured-part"),
            ("gold_simulator", make_row(tier="Gold", evidence="simulator"), "measured-part"),
            ("platinum_air_cut", make_row(tier="Platinum", evidence="air-cut"), "measured-part"),
            ("platinum_simulator", make_row(tier="Platinum", evidence="simulator"), "measured-part"),
            (
                "native_air_cut",
                make_row(
                    tier="Native",
                    evidence="air-cut",
                    notes="maintainers cut a measured part",
                ),
                "measured-part",
            ),
            (
                "native_missing_note",
                make_row(tier="Native", evidence="measured-part", notes="user part"),
                "Native",
            ),
            (
                "native_missing_maintainer",
                make_row(tier="Native", evidence="measured-part", notes="measured part by tester"),
                "Native",
            ),
            (
                "native_missing_measured",
                make_row(tier="Native", evidence="measured-part", notes="maintainer approved"),
                "Native",
            ),
            (
                "stale_hash_current",
                make_row(tier="Silver", evidence="air-cut", cps_sha256="b" * 64),
                "stale cps_sha256",
            ),
            (
                "stale_hash_older_false",
                make_row(tier="Silver", evidence="air-cut", cps_sha256="b" * 64, older=False),
                "stale cps_sha256",
            ),
        ]
        for label, row, pattern in cases:
            with self.subTest(case=label):
                with self.assertRaisesRegex(ValueError, pattern):
                    validate_support_toml(format_report_toml([row]), self.builtins)


if __name__ == "__main__":
    unittest.main()
