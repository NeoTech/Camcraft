//! #5162: validate `site/data/support.toml` and `site/content/guide/check-and-post/support-tiers.md`.

use std::collections::BTreeMap;
use std::path::Path;

struct ReportRow {
    post: String,
    feature: String,
    tier: String,
    evidence: String,
    cps_sha256: String,
    notes: String,
    older: bool,
}

const VALID_FEATURES: &[&str] = &[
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
];

const VALID_TIERS: &[&str] = &["Pending", "Native", "Platinum", "Gold", "Silver", "Bronze", "Borked"];
const VALID_EVIDENCE: &[&str] = &["simulator", "air-cut", "measured-part"];

fn parse_support_toml(text: &str) -> Result<Vec<ReportRow>, String> {
    let mut rows = Vec::new();
    let mut cur: Option<BTreeMap<String, String>> = None;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line == "report = []" {
            continue;
        }
        if line == "[[report]]" {
            if let Some(map) = cur.take() {
                rows.push(row_from_map(&map)?);
            }
            cur = Some(BTreeMap::new());
            continue;
        }
        if let Some((k, v)) = line.split_once('=')
            && let Some(map) = cur.as_mut()
        {
            let val = v.trim().trim_matches('"').to_owned();
            map.insert(k.trim().to_owned(), val);
        }
    }
    if let Some(map) = cur.take() {
        rows.push(row_from_map(&map)?);
    }
    Ok(rows)
}

fn row_from_map(m: &BTreeMap<String, String>) -> Result<ReportRow, String> {
    let req = |k: &str| m.get(k).cloned().ok_or_else(|| format!("missing key '{k}'"));
    Ok(ReportRow {
        post: req("post")?,
        feature: req("feature")?,
        tier: req("tier")?,
        evidence: req("evidence")?,
        cps_sha256: req("cps_sha256")?,
        notes: m.get("notes").cloned().unwrap_or_default(),
        older: m.get("older").is_some_and(|v| v == "true"),
    })
}

fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64) * 8;
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[4 * i], chunk[4 * i + 1], chunk[4 * i + 2], chunk[4 * i + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (hv, v) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *hv = hv.wrapping_add(v);
        }
    }
    h.iter().map(|w| format!("{w:08x}")).collect()
}

fn validate_rows(rows: &[ReportRow]) -> Result<(), String> {
    let posts = camcraft_app::posting::shipped_posts().map_err(|e| e.to_string())?;
    for (i, r) in rows.iter().enumerate() {
        if !VALID_FEATURES.contains(&r.feature.as_str()) {
            return Err(format!("row {i}: unknown feature '{}'", r.feature));
        }
        if !VALID_TIERS.contains(&r.tier.as_str()) {
            return Err(format!("row {i}: unknown tier '{}'", r.tier));
        }
        if !VALID_EVIDENCE.contains(&r.evidence.as_str()) {
            return Err(format!("row {i}: unknown evidence '{}'", r.evidence));
        }
        if matches!(r.tier.as_str(), "Platinum" | "Gold" | "Native") && r.evidence != "measured-part" {
            return Err(format!(
                "row {i}: tier '{}' requires evidence 'measured-part', got '{}'",
                r.tier, r.evidence
            ));
        }
        if matches!(r.evidence.as_str(), "simulator" | "air-cut")
            && !matches!(r.tier.as_str(), "Pending" | "Silver" | "Bronze" | "Borked")
        {
            return Err(format!(
                "row {i}: evidence '{}' supports Silver at most, got '{}'",
                r.evidence, r.tier
            ));
        }
        if r.tier == "Native" && !r.notes.to_ascii_lowercase().contains("maintainer") {
            return Err(format!(
                "row {i}: tier 'Native' requires a note that the maintainers cut a measured part"
            ));
        }
        if !r.older {
            let Some((_, cps_text)) = posts.iter().find(|(name, _)| *name == r.post) else {
                return Err(format!("row {i}: unknown post '{}'", r.post));
            };
            let hash = sha256_hex(cps_text.as_bytes());
            if r.cps_sha256 != hash {
                return Err(format!(
                    "row {i}: current row for '{}' has stale cps_sha256 '{}' (current is '{hash}')",
                    r.post, r.cps_sha256
                ));
            }
        }
    }
    Ok(())
}

#[test]
fn support_tiers_page_lists_every_builtin_post_and_disclaimers() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let page = std::fs::read_to_string(root.join("site/content/guide/check-and-post/support-tiers.md"))
        .expect("support-tiers.md");
    assert!(page.contains("golden test is a software check"), "missing golden-test disclaimer");
    assert!(page.contains("not a safety certificate"), "missing safety disclaimer");
    let posts = camcraft_app::posting::shipped_posts().expect("shipped_posts");
    for (name, _) in posts {
        assert!(page.contains(name), "support-tiers.md is missing BUILTINS post '{name}'");
    }

    let toml_text = std::fs::read_to_string(root.join("site/data/support.toml")).expect("support.toml");
    let rows = parse_support_toml(&toml_text).expect("valid support.toml");
    validate_rows(&rows).expect("support.toml rows valid");
}

#[test]
fn support_tier_rules_reject_invalid_rows() {
    let bad_gold = ReportRow {
        post: "LinuxCNC".into(),
        feature: "3-axis-contour".into(),
        tier: "Gold".into(),
        evidence: "air-cut".into(),
        cps_sha256: "00".into(),
        notes: "".into(),
        older: true,
    };
    assert!(validate_rows(&[bad_gold]).is_err());

    let bad_hash = ReportRow {
        post: "LinuxCNC".into(),
        feature: "3-axis-contour".into(),
        tier: "Silver".into(),
        evidence: "air-cut".into(),
        cps_sha256: "deadbeef".into(),
        notes: "".into(),
        older: false,
    };
    assert!(validate_rows(&[bad_hash]).is_err());
}
