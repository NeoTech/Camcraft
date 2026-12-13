"""Provenance: Zola rendered-page checks for shipped post support tiers from issue #5162 and site/templates/support-tiers.html."""

from html.parser import HTMLParser
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

TESTS_DIR = Path(__file__).resolve().parent
if str(TESTS_DIR) not in sys.path:
    sys.path.insert(0, str(TESTS_DIR))

from test_support_tiers import (
    SITE,
    SUPPORT_TOML,
    compute_current_tier,
    cps_sha256,
    format_report_toml,
    make_row,
    parse_builtins,
    validate_support_toml,
)


BASE = "https://example.test/Camcraft"


class SupportTiersPage(HTMLParser):
    def __init__(self, source: str):
        super().__init__()
        self.in_article = False
        self.article_parts: list[str] = []
        self.table_id: str | None = None
        self.in_tbody = False
        self.in_row = False
        self.in_cell = False
        self.cell_parts: list[str] = []
        self.current_row: list[str] = []
        self.tables: dict[str, list[list[str]]] = {}
        self.links: list[str] = []
        self.feed(source)

    def handle_starttag(self, tag: str, attrs):
        attr_map = dict(attrs)
        if tag == "article":
            self.in_article = True
        if self.in_article and tag == "a" and "href" in attr_map:
            self.links.append(attr_map["href"])
        if tag == "table":
            self.table_id = attr_map.get("id")
            if self.table_id:
                self.tables.setdefault(self.table_id, [])
        elif self.table_id and tag == "tbody":
            self.in_tbody = True
        elif self.in_tbody and tag == "tr":
            self.in_row = True
            self.current_row = []
        elif self.in_row and tag in {"td", "th"}:
            self.in_cell = True
            self.cell_parts = []

    def handle_endtag(self, tag: str):
        if tag == "article":
            self.in_article = False
        elif tag == "table":
            self.table_id = None
            self.in_tbody = False
        elif tag == "tbody":
            self.in_tbody = False
        elif tag == "tr" and self.in_row:
            self.in_row = False
            if self.table_id and self.current_row:
                self.tables[self.table_id].append(self.current_row)
        elif tag in {"td", "th"} and self.in_cell:
            self.in_cell = False
            self.current_row.append(" ".join("".join(self.cell_parts).split()))

    def handle_data(self, data: str):
        if self.in_article:
            self.article_parts.append(data)
        if self.in_cell:
            self.cell_parts.append(data)

    @property
    def text(self) -> str:
        return " ".join(" ".join(self.article_parts).split())


def build_zola_site(site_dir: Path, out_dir: Path) -> None:
    result = subprocess.run(
        [os.environ.get("ZOLA", "zola"), "build", "--base-url", BASE, "--output-dir", str(out_dir)],
        cwd=site_dir,
        capture_output=True,
        text=True,
    )
    if result.returncode:
        raise RuntimeError(result.stdout + result.stderr)


class SupportTiersRenderedTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.entries = parse_builtins()
        cls.builtins = dict(cls.entries)
        cls.directory = tempfile.TemporaryDirectory()
        cls.addClassCleanup(cls.directory.cleanup)
        cls.output = Path(cls.directory.name) / "public"
        build_zola_site(SITE, cls.output)

    def read_page(self, rel_path: str) -> SupportTiersPage:
        page_file = self.output / rel_path / "index.html"
        self.assertTrue(page_file.is_file(), f"Missing built page: {rel_path}")
        return SupportTiersPage(page_file.read_text(encoding="utf-8"))

    def test_live_page_lists_every_builtin_post_disclaimers_and_nav_links(self):
        page = self.read_page("guide/check-and-post/support-tiers")
        text = page.text
        self.assertIn("golden test is a software check", text)
        self.assertIn("does not raise the tier", text)
        self.assertIn("not a safety certificate", text)
        self.assertIn("open GitHub issue does not change", text)

        rows = validate_support_toml(SUPPORT_TOML.read_text(encoding="utf-8"), self.builtins)
        shipped_rows = page.tables.get("shipped-posts-table", [])
        rendered_posts = [r[0] for r in shipped_rows]
        self.assertEqual(rendered_posts, [name for name, _ in self.entries])
        for row in shipped_rows:
            post_name, rendered_tier = row[0], row[1]
            with self.subTest(post=post_name):
                self.assertEqual(rendered_tier, compute_current_tier(rows, post_name))

        section = self.read_page("guide/check-and-post")
        self.assertTrue(
            any("support-tiers" in href for href in section.links),
            "check-and-post/_index.md must link to support-tiers",
        )
        posting = self.read_page("guide/check-and-post/posting")
        self.assertTrue(
            any("support-tiers" in href for href in posting.links),
            "check-and-post/posting.md must link to support-tiers",
        )

    def test_zola_renders_disagreeing_current_rows_and_older_rows(self):
        synthetic_rows = [
            # LinuxCNC: disagreeing current rows -> worse tier is Bronze; both rows rendered.
            make_row(
                post="LinuxCNC",
                machine="Tormach 1100",
                feature="3-axis-contour",
                tier="Platinum",
                evidence="measured-part",
                cps_sha256=cps_sha256("linuxcnc.cps"),
                notes="measured aluminum pocket",
            ),
            make_row(
                post="LinuxCNC",
                machine="Router",
                feature="probe",
                tier="Bronze",
                evidence="simulator",
                cps_sha256=cps_sha256("linuxcnc.cps"),
                notes="probe cycle drift",
            ),
            # Haas: Gold + control-only Borked -> worse tier is Borked; machine="" shows Control only.
            make_row(
                post="Haas",
                machine="Haas VF-2",
                control_model="NGC",
                nc_software="100.22",
                feature="3d",
                tier="Gold",
                evidence="measured-part",
                cps_sha256=cps_sha256("haas.cps"),
                notes="3+2 tested",
            ),
            make_row(
                post="Haas",
                machine="",
                control_model="Classic",
                nc_software="18.0",
                feature="tap",
                tier="Borked",
                evidence="air-cut",
                cps_sha256=cps_sha256("haas.cps"),
                notes="rigid tap mismatch",
            ),
            # Fanuc: Native + Silver -> worse tier is Silver.
            make_row(
                post="Fanuc",
                machine="Doosan",
                control_model="0i-MF",
                nc_software="v1",
                feature="3-axis-contour",
                tier="Native",
                evidence="measured-part",
                cps_sha256=cps_sha256("fanuc.cps"),
                notes="maintainers cut a measured part",
            ),
            make_row(
                post="Fanuc",
                machine="Robodrill",
                control_model="31i-B5",
                nc_software="v2",
                feature="5-axis",
                tier="Silver",
                evidence="air-cut",
                cps_sha256=cps_sha256("fanuc.cps"),
                notes="air cut",
            ),
            # Mazak: older Borked row stays visible and does not pull down current Gold.
            make_row(
                post="Mazak",
                machine="VCN-530C",
                control_model="SmoothG",
                nc_software="v3",
                feature="3-axis-contour",
                tier="Borked",
                evidence="air-cut",
                cps_sha256="1" * 64,
                notes="old post bug",
                older=True,
            ),
            make_row(
                post="Mazak",
                machine="VCN-530C",
                control_model="SmoothG",
                nc_software="v3",
                feature="3-axis-contour",
                tier="Gold",
                evidence="measured-part",
                cps_sha256=cps_sha256("mazak.cps"),
                notes="re-verified after fix",
            ),
            # Mach4: only an older Platinum row -> current tier must remain Pending, older row visible.
            make_row(
                post="Mach4",
                machine="Avid PRO4848",
                control_model="ESS",
                nc_software="4.2",
                feature="3d",
                tier="Platinum",
                evidence="measured-part",
                cps_sha256="2" * 64,
                notes="prior post snapshot",
                older=True,
            ),
        ]
        toml_text = format_report_toml(synthetic_rows)
        validated = validate_support_toml(toml_text, self.builtins)
        self.assertEqual(len(validated), len(synthetic_rows))

        with tempfile.TemporaryDirectory() as tmp:
            tmp_site = Path(tmp) / "site"
            shutil.copytree(SITE, tmp_site, ignore=shutil.ignore_patterns("public"))
            (tmp_site / "data/support.toml").write_text(toml_text, encoding="utf-8")
            tmp_out = Path(tmp) / "public"
            build_zola_site(tmp_site, tmp_out)

            page = SupportTiersPage((tmp_out / "guide/check-and-post/support-tiers/index.html").read_text(encoding="utf-8"))
            shipped = {r[0]: r for r in page.tables["shipped-posts-table"]}
            self.assertEqual(shipped["LinuxCNC"][1], "Bronze")
            self.assertEqual(shipped["Haas"][1], "Borked")
            self.assertEqual(shipped["Fanuc"][1], "Silver")
            self.assertEqual(shipped["Mazak"][1], "Gold")
            self.assertEqual(shipped["Mazak"][3], "1")
            self.assertEqual(shipped["Mach4"][1], "Pending")
            self.assertEqual(shipped["Mach4"][2], "0")
            self.assertEqual(shipped["Mach4"][3], "1")

            accepted = page.tables["accepted-reports-table"]
            self.assertEqual(len(accepted), len(synthetic_rows))
            statuses = [(r[0], r[1], r[2], r[3]) for r in accepted]
            self.assertIn(("LinuxCNC", "Current", "Platinum", "Tormach 1100"), statuses)
            self.assertIn(("LinuxCNC", "Current", "Bronze", "Router"), statuses)
            self.assertIn(("Haas", "Current", "Borked", "Control only"), statuses)
            self.assertIn(("Mazak", "Older", "Borked", "VCN-530C"), statuses)
            self.assertIn(("Mazak", "Current", "Gold", "VCN-530C"), statuses)
            self.assertIn(("Mach4", "Older", "Platinum", "Avid PRO4848"), statuses)


if __name__ == "__main__":
    unittest.main()
