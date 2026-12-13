+++
title = "Post support tiers"
description = "Accepted support tier for each shipped post processor, rendered from support.toml."
weight = 40
template = "support-tiers.html"

[extra]
posts = [
  "Fanuc",
  "Haas",
  "Siemens 840D",
  "Siemens 810M",
  "Heidenhain",
  "Mazak",
  "Tormach PathPilot",
  "grblHAL",
  "TinyG",
  "LinuxCNC",
  "Grbl 1.1",
  "FluidNC",
  "Doosan DNM",
  "Makera Carvera",
  "Mach4",
  "RichAuto DSP A11",
  "Mach3",
  "Centroid CNC12 Mill",
  "Heidenhain Klartext",
  "Fanuc Lathe",
  "Haas Lathe",
  "Tormach PathPilot Lathe",
  "Centroid CNC12 Lathe",
  "Tormach PathPilot Plasma",
  "Generic ISO Wire EDM",
  "Sodick Wire EDM (Mark 21)",
  "Sodick Wire EDM (LN2W)",
  "Agie Wire EDM (AgieVision)",
  "G-EDM Wire EDM",
  "Sinker EDM (ISO)",
  "Grbl 1.1 Laser",
]
+++

This page renders the accepted support tier for each shipped post processor directly from `site/data/support.toml`. A maintainer adds accepted rows only in a pull request; an open GitHub issue does not change a tier or this page.

> **Important:** A golden test is a software check; it does not raise the tier. A support tier is not a safety certificate.

Tiers from worse to better are **Borked**, **Bronze**, **Silver**, **Gold**, **Platinum**, and **Native**. A shipped post with no current accepted row defaults to **Pending**. When current rows for the same post disagree, the table shows the worse tier and lists every current row below. When a post script changes, existing rows are marked as older (`older = true`); older rows stay visible in the report list and do not set the current tier. See [Posting](@/guide/check-and-post/posting.md) for the list of post processors and their `.cps` scripts.
