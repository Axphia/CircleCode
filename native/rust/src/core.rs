use serde::{Deserialize, Serialize};

pub const DISC_R: f32 = 190.0;
pub const CENTER_R: f32 = 42.0;
pub const R_START: f32 = 55.0;
pub const R_END: f32 = 157.0;
pub const DASH_OFF: f32 = 0.28;
pub const DASH_LEN: f32 = 0.44;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ScanResult {
    pub ok: bool,
    pub text: Option<String>,
    pub bytes: Option<Vec<u8>>,
    pub len: usize,
    pub chk: u8,
    pub rings: usize,
    pub density: f32,
    pub rot: f32,
    pub sep: f32,
    pub fixed: usize,
    pub reason: Option<String>,
}

#[derive(Clone, Debug)]
struct ParsedBits {
    text: String,
    bytes: Vec<u8>,
    len: usize,
    chk: u8,
}

// =============================================================================
// Deterministic PRNG & Encoder (100% bit-identical to circle-code.js)
// =============================================================================

pub(crate) fn xmur3_seed(s: &str) -> u32 {
    let utf16: Vec<u16> = s.encode_utf16().collect();
    let mut h: u32 = 1779033703u32 ^ (utf16.len() as u32);
    for &ch in &utf16 {
        h = (h ^ (ch as u32)).wrapping_mul(3432918353);
        h = h.rotate_left(13);
    }
    h = (h ^ (h >> 16)).wrapping_mul(2246822507);
    h = (h ^ (h >> 13)).wrapping_mul(3266489909);
    h ^ (h >> 16)
}

pub(crate) struct Mulberry32 {
    a: u32,
}

impl Mulberry32 {
    pub(crate) fn new(seed: u32) -> Self {
        Self { a: seed }
    }

    pub(crate) fn next_f64(&mut self) -> f64 {
        self.a = self.a.wrapping_add(0x6D2B79F5);
        let mut t = (self.a ^ (self.a >> 15)).wrapping_mul(1 | self.a);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        ((t ^ (t >> 14)) as f64) / 4294967296.0
    }
}

/// Verifies that deterministic `#pad` bits after the checksum match `Mulberry32(xmur3(text + "#pad"))`.
/// Eliminates 1-byte / short-payload checksum collisions (e.g. `"0"`) when subsampling higher-ring codes.
fn verify_pad_bits(bits: &[u8], len: usize, text: &str) -> bool {
    let used = 16 + len * 8 + 8;
    if bits.len() <= used {
        return true;
    }
    let pad_total = bits.len() - used;
    if pad_total < 8 {
        return true;
    }
    let check_count = pad_total.min(96);
    let mut rng = Mulberry32::new(xmur3_seed(&format!("{}#pad", text)));
    let mut matches = 0usize;
    for i in 0..check_count {
        let expected = if rng.next_f64() > 0.5 { 1u8 } else { 0u8 };
        if bits[used + i] == expected {
            matches += 1;
        }
    }
    // Random false-positive matches ~50%; genuine codes match ~85-100% even under camera noise
    (matches as f32) >= (check_count as f32) * 0.72
}

fn escape_xml(val: &str) -> String {
    let mut out = String::with_capacity(val.len());
    for c in val.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            '\u{0000}'..='\u{0008}'
            | '\u{000B}'
            | '\u{000C}'
            | '\u{000E}'..='\u{001F}'
            | '\u{FFFE}'
            | '\u{FFFF}' => out.push('\u{FFFD}'),
            _ => out.push(c),
        }
    }
    out
}

#[derive(Clone, Debug)]
pub struct ArcRun {
    pub start: usize,
    pub len: usize,
    pub full: bool,
}

pub fn get_runs(bits: &[u8]) -> Vec<ArcRun> {
    let n = bits.len();
    if bits.iter().all(|&b| b == 1) {
        return vec![ArcRun { start: 0, len: n, full: true }];
    }
    let mut first_zero = 0;
    while first_zero < n && bits[first_zero] == 1 {
        first_zero += 1;
    }
    let mut runs = Vec::new();
    let mut i = 0;
    while i < n {
        let idx = (first_zero + i) % n;
        if bits[idx] == 1 {
            let run_start = idx;
            let mut len = 0;
            while i < n && bits[(first_zero + i) % n] == 1 {
                len += 1;
                i += 1;
            }
            runs.push(ArcRun { start: run_start, len, full: false });
        } else {
            i += 1;
        }
    }
    runs
}

/// Encodes a UTF-8 payload into a scalable CircleCode SVG string (Circle or LonCle mode).
pub fn encode_svg(
    payload: &str,
    rings_count: usize,
    density: f32,
    loncle: bool,
    center_text: &str,
) -> Result<String, String> {
    let k = if rings_count == 0 { 5 } else { rings_count };
    let d = if density <= 0.0 { 0.35 } else { density };
    let bytes = payload.as_bytes();
    let rs = radii(k);
    let ns: Vec<usize> = rs.iter().map(|&r| slot_count(r, d)).collect();
    let cap: usize = ns.iter().map(|&n| n.saturating_sub(1)).sum();
    let need = 16 + bytes.len() * 8 + 8;
    if need > cap {
        return Err(format!(
            "Payload too long: need {} bits, capacity {}. Shorten text or add rings.",
            need, cap
        ));
    }

    let mut checksum: u8 = 0;
    for &b in bytes {
        checksum = checksum.wrapping_add(b);
    }

    let mut seq: Vec<u8> = Vec::with_capacity(cap);
    for i in (0..16).rev() {
        seq.push(((bytes.len() >> i) & 1) as u8);
    }
    for &b in bytes {
        for i in (0..8).rev() {
            seq.push(((b >> i) & 1) as u8);
        }
    }
    for i in (0..8).rev() {
        seq.push(((checksum >> i) & 1) as u8);
    }

    let mut rng = Mulberry32::new(xmur3_seed(&format!("{}#pad", payload)));
    while seq.len() < cap {
        seq.push(if rng.next_f64() > 0.5 { 1 } else { 0 });
    }

    let safe_payload = escape_xml(payload);
    let safe_center = escape_xml(if center_text.is_empty() { "Pay" } else { center_text });
    let mode_label = if loncle { "LonCle" } else { "Circle" };

    let mut h = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" role=\"img\" aria-label=\"CircleCode barcode: {}\" viewBox=\"0 0 400 400\">",
        safe_payload
    );
    h.push_str(&format!("<title>CircleCode Barcode: {}</title>", safe_payload));
    h.push_str(&format!(
        "<desc>Circular barcode in {} mode containing {} data rings encoding {} bytes of UTF-8 payload.</desc>",
        mode_label,
        k,
        bytes.len()
    ));
    h.push_str("<circle cx=\"200\" cy=\"200\" r=\"190\" fill=\"#ffffff\"/>");

    let cx = 200.0f32;
    let cy = 200.0f32;
    let mut bit_idx = 0usize;

    for (ri, &r) in rs.iter().enumerate() {
        let n = ns[ri];
        let slot = (std::f32::consts::PI * 2.0) / (n as f32);
        let mut ring_bits = Vec::with_capacity(n);
        for j in 0..n {
            if j == 0 {
                ring_bits.push(1u8);
            } else {
                ring_bits.push(seq[bit_idx]);
                bit_idx += 1;
            }
        }

        if loncle {
            for run in get_runs(&ring_bits) {
                if run.full {
                    h.push_str(&format!(
                        "<circle cx=\"200\" cy=\"200\" r=\"{}\" stroke=\"#000000\" stroke-width=\"7.5\" fill=\"none\"/>",
                        r
                    ));
                } else {
                    let a0 = (run.start as f32 / n as f32) * std::f32::consts::PI * 2.0 + slot * DASH_OFF;
                    let a1 = a0 + ((run.len - 1) as f32) * slot + slot * DASH_LEN;
                    let p0 = (cx + r * a0.cos(), cy + r * a0.sin());
                    let p1 = (cx + r * a1.cos(), cy + r * a1.sin());
                    let large_arc = if (a1 - a0) > std::f32::consts::PI { 1 } else { 0 };
                    h.push_str(&format!(
                        "<path d=\"M {:.2} {:.2} A {} {} 0 {} 1 {:.2} {:.2}\" stroke=\"#000000\" stroke-width=\"7.5\" stroke-linecap=\"round\" fill=\"none\"/>",
                        p0.0, p0.1, r, r, large_arc, p1.0, p1.1
                    ));
                }
            }
        } else {
            for (j, &bit) in ring_bits.iter().enumerate() {
                let col = if bit == 1 { "#000000" } else { "#8e8e93" };
                let a0 = (j as f32 / n as f32) * std::f32::consts::PI * 2.0 + slot * DASH_OFF;
                let a1 = a0 + slot * DASH_LEN;
                let p0 = (cx + r * a0.cos(), cy + r * a0.sin());
                let p1 = (cx + r * a1.cos(), cy + r * a1.sin());
                h.push_str(&format!(
                    "<path d=\"M {:.2} {:.2} A {} {} 0 0 1 {:.2} {:.2}\" stroke=\"{}\" stroke-width=\"7.5\" stroke-linecap=\"round\" fill=\"none\"/>",
                    p0.0, p0.1, r, r, p1.0, p1.1, col
                ));
            }
        }
    }

    h.push_str("<circle cx=\"200\" cy=\"200\" r=\"42\" fill=\"#000000\"/>");
    h.push_str(&format!(
        "<text x=\"200\" y=\"200\" fill=\"#ffffff\" font-family=\"system-ui,Segoe UI,Arial,sans-serif\" font-size=\"19\" font-weight=\"bold\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text></svg>",
        safe_center
    ));

    Ok(h)
}

#[inline(always)]
pub fn radii(k: usize) -> Vec<f32> {
    if k == 1 {
        return vec![110.0];
    }
    let mut out = Vec::with_capacity(k);
    for i in 0..k {
        out.push(R_START + (R_END - R_START) * (i as f32) / ((k - 1) as f32));
    }
    out
}

#[inline(always)]
pub fn slot_count(r: f32, density: f32) -> usize {
    12.max((r * density).floor() as usize)
}

#[inline(always)]
pub fn sample(
    g: &[f32],
    w: usize,
    h: usize,
    cx: f32,
    cy: f32,
    r: f32,
    ang: f32,
    aspect: f32,
    tilt: f32,
) -> f32 {
    let mut xr = 0.0;
    let mut yr = 0.0;
    if r != 0.0 {
        xr = r * ang.cos();
        yr = r * ang.sin();
        if aspect != 1.0 {
            let cos_t = tilt.cos();
            let sin_t = tilt.sin();
            let u = xr * cos_t + yr * sin_t;
            let v = (-xr * sin_t + yr * cos_t) * aspect;
            xr = u * cos_t - v * sin_t;
            yr = u * sin_t + v * cos_t;
        }
    }

    let x = (cx + xr).round() as isize;
    let y = (cy + yr).round() as isize;

    if x >= 1 && y >= 1 && (x as usize) < w.saturating_sub(1) && (y as usize) < h.saturating_sub(1) {
        let ux = x as usize;
        let uy = y as usize;
        let r0 = (uy - 1) * w + (ux - 1);
        let r1 = uy * w + (ux - 1);
        let r2 = (uy + 1) * w + (ux - 1);
        return (g[r0] + g[r0 + 1] + g[r0 + 2]
            + g[r1] + g[r1 + 1] + g[r1 + 2]
            + g[r2] + g[r2 + 1] + g[r2 + 2])
            / 9.0;
    }

    let mut sum = 0.0;
    let mut count = 0;

    for dy in -1..=1 {
        for dx in -1..=1 {
            let xi = x + dx;
            let yi = y + dy;
            if xi >= 0 && yi >= 0 && (xi as usize) < w && (yi as usize) < h {
                sum += g[(yi as usize) * w + (xi as usize)];
                count += 1;
            }
        }
    }

    if count > 0 {
        sum / (count as f32)
    } else {
        255.0
    }
}

#[inline(always)]
pub fn sample_radial_min(
    g: &[f32],
    w: usize,
    h: usize,
    cx: f32,
    cy: f32,
    r: f32,
    ang: f32,
    scale: f32,
    aspect: f32,
    tilt: f32,
) -> f32 {
    let dr = 2.2 * 0.6f32.max(scale);
    let s0 = sample(g, w, h, cx, cy, r, ang, aspect, tilt);
    let s1 = sample(g, w, h, cx, cy, r - dr, ang, aspect, tilt);
    let s2 = sample(g, w, h, cx, cy, r + dr, ang, aspect, tilt);
    s0.min(s1).min(s2)
}

#[inline(always)]
pub fn median3(
    g: &[f32],
    w: usize,
    h: usize,
    cx: f32,
    cy: f32,
    r: f32,
    ang: f32,
    slot: f32,
    scale: f32,
    aspect: f32,
    tilt: f32,
) -> f32 {
    let off = slot * 0.14;
    let a0 = sample_radial_min(g, w, h, cx, cy, r, ang - off, scale, aspect, tilt);
    let a1 = sample_radial_min(g, w, h, cx, cy, r, ang, scale, aspect, tilt);
    let a2 = sample_radial_min(g, w, h, cx, cy, r, ang + off, scale, aspect, tilt);
    if a0 > a1 {
        if a1 > a2 {
            a1
        } else if a0 > a2 {
            a2
        } else {
            a0
        }
    } else if a0 > a2 {
        a0
    } else if a1 > a2 {
        a2
    } else {
        a1
    }
}

pub fn otsu_thr(vals: &[f32]) -> (f32, f32) {
    let mut hist = [0usize; 256];
    for &v in vals {
        let bin = (v.round().max(0.0) as usize).min(255);
        hist[bin] += 1;
    }
    let total = vals.len();
    let mut sum = 0.0;
    for (i, &c) in hist.iter().enumerate() {
        sum += (i as f32) * (c as f32);
    }

    let mut sum_b = 0.0;
    let mut w_b = 0;
    let mut best = -1.0;
    let mut thr = 128;

    for t in 0..256 {
        w_b += hist[t];
        if w_b == 0 {
            continue;
        }
        let w_f = total - w_b;
        if w_f == 0 {
            break;
        }
        sum_b += (t as f32) * (hist[t] as f32);
        let m_b = sum_b / (w_b as f32);
        let m_f = (sum - sum_b) / (w_f as f32);
        let between = (w_b as f32) * (w_f as f32) * (m_b - m_f) * (m_b - m_f);
        if between > best {
            best = between;
            thr = t;
        }
    }

    let mut s0 = 0.0;
    let mut n0 = 0;
    let mut s1 = 0.0;
    let mut n1 = 0;

    for &v in vals {
        if v <= (thr as f32) {
            s0 += v;
            n0 += 1;
        } else {
            s1 += v;
            n1 += 1;
        }
    }

    if n0 == 0 || n1 == 0 {
        return (thr as f32 + 0.5, 0.0);
    }

    let m0 = s0 / (n0 as f32);
    let m1 = s1 / (n1 as f32);
    ((m0 + m1) / 2.0, (m1 - m0).abs())
}

pub fn kmeans2(vals: &[f32]) -> (f32, f32) {
    if vals.is_empty() {
        return (128.0, 0.0);
    }
    let mut lo = vals[0];
    let mut hi = vals[0];
    for &v in vals {
        if v < lo {
            lo = v;
        }
        if v > hi {
            hi = v;
        }
    }
    if hi - lo < 8.0 {
        return ((lo + hi) / 2.0, hi - lo);
    }

    let mut c0 = lo;
    let mut c1 = hi;
    for _ in 0..12 {
        let mut s0 = 0.0;
        let mut n0 = 0;
        let mut s1 = 0.0;
        let mut n1 = 0;
        for &v in vals {
            if (v - c0).abs() < (v - c1).abs() {
                s0 += v;
                n0 += 1;
            } else {
                s1 += v;
                n1 += 1;
            }
        }
        if n0 == 0 || n1 == 0 {
            break;
        }
        let nc0 = s0 / (n0 as f32);
        let nc1 = s1 / (n1 as f32);
        if (nc0 - c0).abs() < 0.5 && (nc1 - c1).abs() < 0.5 {
            break;
        }
        c0 = nc0;
        c1 = nc1;
    }
    ((c0 + c1) / 2.0, (c1 - c0).abs())
}

fn is_plausible_text(text: &str) -> bool {
    if text.is_empty() {
        return false;
    }
    !text.chars().any(|c| {
        let u = c as u32;
        (u <= 0x08) || u == 0x0B || u == 0x0C || (0x0E..=0x1F).contains(&u) || u == 0x7F
    })
}

fn parse_bits_at(bits: &[u8], len: usize) -> Result<ParsedBits, bool> {
    let max_len = (bits.len().saturating_sub(24)) / 8;
    if len < 1 || len > max_len || 16 + len * 8 + 8 > bits.len() {
        return Err(false);
    }

    let mut bytes = Vec::with_capacity(len);
    for q in 0..len {
        let mut b = 0u8;
        for i in 0..8 {
            b = (b << 1) | bits[16 + q * 8 + i];
        }
        if (b < 32 && b != 9 && b != 10 && b != 13) || b == 127 {
            return Err(false);
        }
        bytes.push(b);
    }

    let mut chk = 0u8;
    for i in 0..8 {
        chk = (chk << 1) | bits[16 + len * 8 + i];
    }

    let mut sum = 0u8;
    for &b in &bytes {
        sum = sum.wrapping_add(b);
    }

    if sum != chk {
        return Err(true); // checksum mismatch -> candidate for error correction
    }

    if let Ok(text) = String::from_utf8(bytes.clone()) {
        if is_plausible_text(&text) && verify_pad_bits(bits, len, &text) {
            return Ok(ParsedBits {
                text,
                bytes,
                len,
                chk,
            });
        }
    }
    Err(false)
}

fn correct_bits(
    bits: &[u8],
    conf: &[f32],
    len: usize,
    aggressive: bool,
    sep: f32,
    f_mean: f32,
) -> Option<(ParsedBits, usize)> {
    let max_len = (bits.len().saturating_sub(24)) / 8;
    if len < 2 || len > max_len || 16 + len * 8 + 8 > bits.len() || f_mean > 155.0 || sep < 8.0 {
        return None;
    }

    let end = 16 + len * 8 + 8;
    let mut order: Vec<usize> = (16..end.min(bits.len())).collect();
    order.sort_by(|&a, &b| conf[a].partial_cmp(&conf[b]).unwrap_or(std::cmp::Ordering::Equal));

    let mut bytes = Vec::with_capacity(len);
    for q in 0..len {
        let mut b = 0u8;
        for i in 0..8 {
            b = (b << 1) | bits[16 + q * 8 + i];
        }
        bytes.push(b);
    }

    let mut chk = 0u8;
    for i in 0..8 {
        chk = (chk << 1) | bits[16 + len * 8 + i];
    }

    let mut sum = 0u8;
    for &b in &bytes {
        sum = sum.wrapping_add(b);
    }

    // 1. Single-bit flip in the checksum byte itself
    let chk_diff = sum ^ chk;
    if chk_diff > 0 && (chk_diff & (chk_diff - 1)) == 0 {
        let has_ctrl = bytes
            .iter()
            .any(|&b| (b < 32 && b != 9 && b != 10 && b != 13) || b == 127);
        if !has_ctrl {
            if let Ok(text) = String::from_utf8(bytes.clone()) {
                if text.chars().count() >= 2
                    && is_plausible_text(&text)
                    && verify_pad_bits(bits, len, &text)
                {
                    return Some((
                        ParsedBits {
                            text,
                            bytes,
                            len,
                            chk: sum,
                        },
                        1,
                    ));
                }
            }
        }
    }

    // 2. Single-bit payload flip matching exact mathematical weight
    let diff_plus = sum.wrapping_sub(chk);
    let diff_minus = chk.wrapping_sub(sum);
    let weak = &order[..16.min(order.len())];

    for &i in weak {
        let bit_pos = 7 - ((i - 16) % 8);
        let weight = 1u8 << bit_pos;
        let cur_bit = bits[i];
        if (cur_bit == 1 && diff_plus == weight) || (cur_bit == 0 && diff_minus == weight) {
            let mut t = bits.to_vec();
            t[i] ^= 1;
            if let Ok(r) = parse_bits_at(&t, len) {
                return Some((r, 1));
            }
        }
    }

    // 3. Two-bit payload flips if aggressive & high contrast
    if aggressive && len >= 4 && sep > 12.0 && f_mean < 145.0 {
        let target_delta = (chk.wrapping_sub(sum)) as i32;
        let pool = &order[..8.min(order.len())];
        for a in 0..pool.len() {
            let ia = pool[a];
            let wa = (1i32 << (7 - ((ia - 16) % 8))) * (if bits[ia] == 0 { 1 } else { -1 });
            for b in (a + 1)..pool.len() {
                let ib = pool[b];
                let wb = (1i32 << (7 - ((ib - 16) % 8))) * (if bits[ib] == 0 { 1 } else { -1 });
                if ((wa + wb) as u8) == (target_delta as u8) {
                    let mut t = bits.to_vec();
                    t[ia] ^= 1;
                    t[ib] ^= 1;
                    if let Ok(r) = parse_bits_at(&t, len) {
                        return Some((r, 2));
                    }
                }
            }
        }
    }

    None
}

fn repair_lens(header16: &[u8], cap_bits: usize) -> Vec<usize> {
    let max = 120.min(cap_bits.saturating_sub(24) / 8);
    let mut out = Vec::new();
    let mut push = |l: usize| {
        if l >= 2 && l <= max && !out.contains(&l) {
            out.push(l);
        }
    };
    let mut base = 0usize;
    for i in 0..16 {
        base = (base << 1) | (header16[i] as usize);
    }
    push(base);
    for f in 0..16 {
        let mut l = 0usize;
        for i in 0..16 {
            let b = if i == f { header16[i] ^ 1 } else { header16[i] };
            l = (l << 1) | (b as usize);
        }
        push(l);
    }
    out
}

fn finish_bits(
    bits: &[u8],
    conf: &[f32],
    aggressive: bool,
    sep: f32,
    f_mean: f32,
) -> Option<(ParsedBits, usize)> {
    if bits.len() < 24 {
        return None;
    }
    let mut len = 0usize;
    for i in 0..16 {
        len = (len << 1) | (bits[i] as usize);
    }
    let max_len = (bits.len() - 24) / 8;
    if len >= 1 && len <= max_len && 16 + len * 8 + 8 <= bits.len() {
        match parse_bits_at(bits, len) {
            Ok(parsed) => return Some((parsed, 0)),
            Err(true) => {
                if let Some(res) = correct_bits(bits, conf, len, aggressive, sep, f_mean) {
                    return Some(res);
                }
            }
            Err(false) => {}
        }
    } else if aggressive && f_mean < 60.0 && sep > 35.0 {
        for cand_len in repair_lens(&bits[0..16], bits.len()) {
            if let Ok(parsed) = parse_bits_at(bits, cand_len) {
                return Some((parsed, 1));
            }
        }
    }
    None
}

pub fn finder_score(
    g: &[f32],
    w: usize,
    h: usize,
    cx: f32,
    cy: f32,
    scale: f32,
    k: usize,
    density: f32,
    rot: f32,
    aspect: f32,
    tilt: f32,
) -> f32 {
    let rs = radii(k);
    let mut s = 0.0;
    for &r in &rs {
        let n = slot_count(r, density);
        let mid = (std::f32::consts::PI * 2.0 / (n as f32)) * 0.5 + rot;
        s += sample(g, w, h, cx, cy, r * scale, mid, aspect, tilt);
    }
    s / (rs.len() as f32)
}

#[derive(Clone)]
struct CandidateHit {
    res: ScanResult,
    f_mean: f32,
}

pub fn try_config(
    g: &[f32],
    w: usize,
    h: usize,
    cx: f32,
    cy: f32,
    scale: f32,
    k: usize,
    density: f32,
    rot: f32,
    aggressive: bool,
    aspect: f32,
    tilt: f32,
) -> Option<ScanResult> {
    try_config_scored(g, w, h, cx, cy, scale, k, density, rot, aggressive, aspect, tilt)
        .map(|c| c.res)
}

fn try_config_scored(
    g: &[f32],
    w: usize,
    h: usize,
    cx: f32,
    cy: f32,
    scale: f32,
    k: usize,
    density: f32,
    rot: f32,
    aggressive: bool,
    aspect: f32,
    tilt: f32,
) -> Option<CandidateHit> {
    let rs = radii(k);
    let ns: Vec<usize> = rs.iter().map(|&r| slot_count(r, density)).collect();
    let mut finder_lum = Vec::with_capacity(k);
    let mut ring_lums = Vec::with_capacity(k);
    let mut flat = Vec::new();

    for (ri, &r) in rs.iter().enumerate() {
        let n = ns[ri];
        let slot = std::f32::consts::PI * 2.0 / (n as f32);
        let mut lums = Vec::with_capacity(n - 1);
        for j in 1..n {
            let mid = (j as f32 / n as f32) * std::f32::consts::PI * 2.0 + slot * 0.5 + rot;
            let val = median3(g, w, h, cx, cy, r * scale, mid, slot, scale, aspect, tilt);
            lums.push(val);
            flat.push(val);
        }
        let fmid = slot * 0.5 + rot;
        let fval = median3(g, w, h, cx, cy, r * scale, fmid, slot, scale, aspect, tilt);
        finder_lum.push(fval);
        flat.push(fval);
        ring_lums.push(lums);
    }

    let (km_thr, km_sep) = kmeans2(&flat);
    if km_sep < 10.0 {
        return None;
    }

    let f_mean = finder_lum.iter().sum::<f32>() / (finder_lum.len() as f32);
    if f_mean > 165.0 || f_mean > km_thr + 5.0 {
        return None;
    }
    let dark_finders = finder_lum.iter().filter(|&&v| v <= km_thr + 18.0).count();
    if dark_finders < 2.max(k.saturating_sub(1)) {
        return None;
    }

    let ring_thr: Vec<f32> = ring_lums
        .iter()
        .map(|lums| {
            let (othr, osep) = otsu_thr(lums);
            if osep >= 16.0 {
                othr * 0.7 + km_thr * 0.3
            } else {
                km_thr
            }
        })
        .collect();

    let mut bits = Vec::new();
    let mut conf = Vec::new();

    for (ri, lums) in ring_lums.iter().enumerate() {
        let thr = ring_thr[ri];
        for &v in lums {
            bits.push(if v < thr { 1u8 } else { 0u8 });
            conf.push((v - thr).abs());
        }
    }

    let (parsed, fixed) = finish_bits(&bits, &conf, aggressive, km_sep, f_mean)?;

    Some(CandidateHit {
        res: ScanResult {
            ok: true,
            text: Some(parsed.text),
            bytes: Some(parsed.bytes),
            len: parsed.len,
            chk: parsed.chk,
            rings: k,
            density,
            rot,
            sep: km_sep,
            fixed,
            reason: None,
        },
        f_mean,
    })
}

pub fn to_grayscale(rgba: &[u8], len: usize) -> Vec<f32> {
    to_channel_grayscale(rgba, len, 0)
}

/// mode: 0 = luminance, 1 = min(R,G,B) chroma contrast (turns pink/red/blue/green/orange ink dark!),
///       2 = green channel, 3 = red channel, 4 = blue channel
fn to_channel_grayscale(rgba: &[u8], len: usize, mode: u8) -> Vec<f32> {
    let mut g = Vec::with_capacity(len);
    for i in 0..len {
        let idx = i * 4;
        let a = rgba[idx + 3] as f32;
        if a == 0.0 {
            g.push(255.0);
        } else {
            let r = rgba[idx] as f32;
            let gr = rgba[idx + 1] as f32;
            let b = rgba[idx + 2] as f32;
            let v = match mode {
                1 => r.min(gr).min(b),
                2 => gr,
                3 => r,
                4 => b,
                _ => r * 0.299 + gr * 0.587 + b * 0.114,
            };
            if a < 255.0 {
                g.push((v * a + 255.0 * (255.0 - a)) / 255.0);
            } else {
                g.push(v);
            }
        }
    }
    g
}

fn has_color_saturation(rgba: &[u8]) -> bool {
    let step = 4 * (rgba.len() / (128 * 4)).max(1);
    let mut i = 0;
    while i + 3 < rgba.len() {
        let r = rgba[i] as i32;
        let g = rgba[i + 1] as i32;
        let b = rgba[i + 2] as i32;
        if (r - g).abs() > 25 || (r - b).abs() > 25 {
            return true;
        }
        i += step;
    }
    false
}

/// Finds the center black badge and refines `(cx, cy, r)` via 24-ray Kasa algebraic circle fitting
/// (immune to white text/icons inside the center badge and accurate to sub-pixel radius).
pub fn find_center(g: &[f32], w: usize, h: usize) -> Option<(f32, f32, f32)> {
    let mut best_score = -1.0f32;
    let mut best = None;

    let min_dim = w.min(h);
    if min_dim < 56 {
        return None;
    }
    let step = (min_dim / 80).clamp(4, 12);
    let min_badge_r = ((min_dim as f32 * 0.025).floor() as usize).max(10);
    let max_badge_r = (min_dim as f32 * 0.35).floor() as usize;

    for y in (24..h.saturating_sub(24)).step_by(step) {
        for x in (24..w.saturating_sub(24)).step_by(step) {
            let mut r_int = min_badge_r;
            while r_int <= max_badge_r {
                let r = r_int as f32;
                let gap_r = 1.15 * r;
                let x_f = x as f32;
                let y_f = y as f32;
                if x_f - gap_r >= 2.0
                    && y_f - gap_r >= 2.0
                    && x_f + gap_r < (w as f32) - 2.0
                    && y_f + gap_r < (h as f32) - 2.0
                {
                    let in4 = sample(g, w, h, x_f, y_f, 0.80 * r, 0.0, 1.0, 0.0)
                        + sample(g, w, h, x_f, y_f, 0.80 * r, std::f32::consts::FRAC_PI_2, 1.0, 0.0)
                        + sample(g, w, h, x_f, y_f, 0.80 * r, std::f32::consts::PI, 1.0, 0.0)
                        + sample(g, w, h, x_f, y_f, 0.80 * r, std::f32::consts::PI * 1.5, 1.0, 0.0);

                    if in4 <= 4.0 * 165.0 {
                        let mut in_sum = in4;
                        for a in [1, 3, 5, 7] {
                            let th = (a as f32) * std::f32::consts::PI / 4.0;
                            in_sum += sample(g, w, h, x_f, y_f, 0.80 * r, th, 1.0, 0.0);
                        }

                        let mut out_sum = 0.0;
                        for a in 0..8 {
                            let th = (a as f32) * std::f32::consts::PI / 4.0;
                            out_sum += sample(g, w, h, x_f, y_f, 1.12 * r, th, 1.0, 0.0);
                        }

                        let in_mean = in_sum / 8.0;
                        let out_mean = out_sum / 8.0;
                        let diff = out_mean - in_mean;

                        if diff > best_score && diff > 18.0 && out_mean > in_mean * 1.15 && in_mean < 165.0 {
                            best_score = diff;
                            best = Some((x_f, y_f, r));
                        }
                    }
                }
                r_int += 4;
            }
        }
    }

    if let Some((rough_x, rough_y, rough_r)) = best {
        let num_rays = 24usize;
        let r_start = rough_r * 0.72;
        let r_end = rough_r * 1.35;
        let r_step = 0.5f32.max(rough_r * 0.02);
        let mut edge_pts: Vec<(f64, f64)> = Vec::with_capacity(num_rays);

        for i in 0..num_rays {
            let ang = (i as f32) * 2.0 * std::f32::consts::PI / (num_rays as f32);
            let cos_a = ang.cos();
            let sin_a = ang.sin();
            let mut max_grad = -1.0f32;
            let mut best_r = rough_r;

            let mut r = r_start;
            while r <= r_end {
                let r_in = r - 2.0;
                let r_out = r + 2.0;
                let x_in = (rough_x + r_in * cos_a + 0.5).floor() as isize;
                let y_in = (rough_y + r_in * sin_a + 0.5).floor() as isize;
                let x_out = (rough_x + r_out * cos_a + 0.5).floor() as isize;
                let y_out = (rough_y + r_out * sin_a + 0.5).floor() as isize;

                if x_in >= 0
                    && y_in >= 0
                    && x_out >= 0
                    && y_out >= 0
                    && (x_in as usize) < w
                    && (y_in as usize) < h
                    && (x_out as usize) < w
                    && (y_out as usize) < h
                {
                    let grad = g[(y_out as usize) * w + (x_out as usize)]
                        - g[(y_in as usize) * w + (x_in as usize)];
                    if grad > max_grad {
                        max_grad = grad;
                        best_r = r;
                    }
                }
                r += r_step;
            }
            if max_grad > 20.0 {
                edge_pts.push((
                    (rough_x + best_r * cos_a) as f64,
                    (rough_y + best_r * sin_a) as f64,
                ));
            }
        }

        if edge_pts.len() >= 8 {
            let n = edge_pts.len() as f64;
            let (mut sx, mut sy, mut sx2, mut sy2, mut sxy, mut sz, mut sxz, mut syz) =
                (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
            for &(px, py) in &edge_pts {
                let pz = px * px + py * py;
                sx += px;
                sy += py;
                sx2 += px * px;
                sy2 += py * py;
                sxy += px * py;
                sz += pz;
                sxz += px * pz;
                syz += py * pz;
            }
            let a = sx2;
            let b = sxy;
            let c = sx;
            let d = sxy;
            let e = sy2;
            let f = sy;
            let g_ = sx;
            let h_ = sy;
            let i_ = n;
            let det = a * (e * i_ - f * h_) - b * (d * i_ - f * g_) + c * (d * h_ - e * g_);
            if det.abs() > 1e-5 {
                let inv00 = (e * i_ - f * h_) / det;
                let inv01 = (c * h_ - b * i_) / det;
                let inv02 = (b * f - c * e) / det;
                let inv10 = (f * g_ - d * i_) / det;
                let inv11 = (a * i_ - c * g_) / det;
                let inv12 = (c * d - a * f) / det;

                let fit_xc = ((inv00 * sxz + inv01 * syz + inv02 * sz) * 0.5) as f32;
                let fit_yc = ((inv10 * sxz + inv11 * syz + inv12 * sz) * 0.5) as f32;
                let mut r_sum = 0.0f32;
                for &(px, py) in &edge_pts {
                    r_sum += (px as f32 - fit_xc).hypot(py as f32 - fit_yc);
                }
                let fit_r = r_sum / (edge_pts.len() as f32);
                if (fit_xc - rough_x).hypot(fit_yc - rough_y) < rough_r * 0.35
                    && fit_r > 8.0
                    && fit_r < (min_dim as f32) * 0.4
                {
                    return Some((fit_xc, fit_yc, fit_r));
                }
            }
        }
    }

    best
}

fn estimate_disc(g: &[f32], w: usize, h: usize, cx: f32, cy: f32) -> Option<f32> {
    let max_r = ((w.min(h) / 2) as isize) - 2;
    if max_r <= 20 {
        return None;
    }
    let mut edges = Vec::with_capacity(8);
    for a in 0..8 {
        let th = (a as f32) * std::f32::consts::PI / 4.0;
        let mut prev: Option<f32> = None;
        let mut max_g = -1.0f32;
        let mut edge = -1.0f32;
        let mut r = max_r;
        while r >= 20 {
            let v = sample(g, w, h, cx, cy, r as f32, th, 1.0, 0.0);
            if let Some(pv) = prev {
                let gr = (v - pv).abs();
                if gr > max_g {
                    max_g = gr;
                    edge = r as f32;
                }
            }
            prev = Some(v);
            r -= 2;
        }
        if max_g > 50.0 {
            edges.push(edge);
        }
    }
    if edges.len() < 5 {
        return None;
    }
    edges.sort_by(|x, y| x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal));
    let med = edges[edges.len() / 2];
    if edges.iter().filter(|&&e| (e - med).abs() < med * 0.15).count() < 5 {
        return None;
    }
    Some(med / DISC_R)
}

fn scan_grayscale_buffer(g: &[f32], w: usize, h: usize, aggressive: bool) -> Option<ScanResult> {
    let (cx, cy, scales): (f32, f32, Vec<f32>) = if let Some((bx, by, br)) = find_center(g, w, h) {
        let base = br / CENTER_R;
        (
            bx,
            by,
            [1.0, 0.98, 1.02, 0.95, 1.05, 0.91, 1.09, 0.85, 1.15]
                .iter()
                .map(|&f| base * f)
                .collect(),
        )
    } else {
        let cx0 = w as f32 / 2.0;
        let cy0 = h as f32 / 2.0;
        if let Some(est) = estimate_disc(g, w, h, cx0, cy0) {
            (
                cx0,
                cy0,
                [1.0, 0.98, 1.02, 0.94, 1.06, 0.88, 1.12]
                    .iter()
                    .map(|&f| est * f)
                    .collect(),
            )
        } else {
            let base = (w.min(h) as f32) / 400.0;
            (
                cx0,
                cy0,
                [1.0, 0.94, 1.06, 0.86, 1.14, 0.76, 1.24]
                    .iter()
                    .map(|&f| base * f)
                    .collect(),
            )
        }
    };

    let all_rings = [5usize, 6, 7, 8, 9, 10, 11, 12, 4, 13, 14, 3];
    let mut cfgs = Vec::with_capacity(scales.len() * all_rings.len() * 2);
    for &sc in &scales {
        for &k in &all_rings {
            cfgs.push((sc, k, 0.35f32));
        }
    }
    for &sc in &scales {
        for &k in &all_rings {
            cfgs.push((sc, k, 0.37f32));
        }
    }

    let mut best_clean: Option<CandidateHit> = None;
    let mut best_corrected: Option<CandidateHit> = None;

    const NUM_STEPS: usize = 200; // 1.8° step
    let step_rad = (std::f32::consts::PI * 2.0) / (NUM_STEPS as f32);
    let mut cands_rot = [0.0f32; NUM_STEPS];
    let mut cands_score = [0.0f32; NUM_STEPS];
    let mut cands_idx = [0usize; NUM_STEPS];

    for &(sc, k, d) in &cfgs {
        let mut best_local_s = 1e9f32;
        for step in 0..NUM_STEPS {
            let rot = (step as f32) * step_rad;
            let s = finder_score(g, w, h, cx, cy, sc, k, d, rot, 1.0, 0.0);
            cands_rot[step] = rot;
            cands_score[step] = s;
            cands_idx[step] = step;
            if s < best_local_s {
                best_local_s = s;
            }
        }

        if best_local_s > 195.0 {
            continue;
        }

        // Partial selection sort for top-4 finder candidates
        for top in 0..4 {
            let mut min_pos = top;
            let mut min_score = cands_score[cands_idx[top]];
            for scan in (top + 1)..NUM_STEPS {
                let sv = cands_score[cands_idx[scan]];
                if sv < min_score {
                    min_score = sv;
                    min_pos = scan;
                }
            }
            cands_idx.swap(top, min_pos);
        }

        for c_idx in 0..4 {
            let cand_rot = cands_rot[cands_idx[c_idx]];
            for off in [0.0f32, 0.6, -0.6, 1.2, -1.2] {
                let rot = cand_rot + off * (std::f32::consts::PI / 180.0);
                if let Some(hit) = try_config_scored(g, w, h, cx, cy, sc, k, d, rot, aggressive, 1.0, 0.0) {
                    let score = hit.res.sep - hit.f_mean;
                    if hit.res.fixed == 0 {
                        let replace = match &best_clean {
                            None => true,
                            Some(prev) => score > (prev.res.sep - prev.f_mean),
                        };
                        if replace {
                            best_clean = Some(hit);
                        }
                        break;
                    } else {
                        let replace = match &best_corrected {
                            None => true,
                            Some(prev) => score > (prev.res.sep - prev.f_mean),
                        };
                        if replace {
                            best_corrected = Some(hit);
                        }
                    }
                }
            }
            if best_clean.is_some() {
                break;
            }
        }
        if best_clean.is_some() {
            break;
        }
    }

    if let Some(clean) = best_clean {
        return Some(clean.res);
    }
    if let Some(corr) = best_corrected {
        return Some(corr.res);
    }

    // Perspective tilt recovery for angled mobile cameras (15° to 30° tilt)
    if aggressive {
        for aspect in [0.91f32, 0.84f32] {
            for tilt in [
                0.0f32,
                std::f32::consts::FRAC_PI_4,
                std::f32::consts::FRAC_PI_2,
                3.0 * std::f32::consts::FRAC_PI_4,
            ] {
                for &(sc, k, d) in cfgs.iter().take(12) {
                    let mut cands: Vec<(f32, f32)> = (0..100)
                        .map(|i| {
                            let rot = (i as f32) * 3.6 * std::f32::consts::PI / 180.0;
                            (rot, finder_score(g, w, h, cx, cy, sc, k, d, rot, aspect, tilt))
                        })
                        .collect();
                    cands.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
                    if cands[0].1 > 185.0 {
                        continue;
                    }
                    for &(rot, _) in cands.iter().take(2) {
                        if let Some(hit) =
                            try_config_scored(g, w, h, cx, cy, sc, k, d, rot, aggressive, aspect, tilt)
                        {
                            return Some(hit.res);
                        }
                    }
                }
            }
        }
    }

    None
}

/// Pure Rust scanner entrypoint shared by WebAssembly, C FFI, Swift, Flutter, and Android JNI.
pub fn scan_frame(rgba: &[u8], width: usize, height: usize, aggressive: bool) -> ScanResult {
    let total_pixels = width.saturating_mul(height);
    if total_pixels == 0 || rgba.len() < total_pixels * 4 {
        return ScanResult {
            ok: false,
            text: None,
            bytes: None,
            len: 0,
            chk: 0,
            rings: 0,
            density: 0.0,
            rot: 0.0,
            sep: 0.0,
            fixed: 0,
            reason: Some("Invalid buffer size".to_string()),
        };
    }

    // Downsample > 600px frames for 10x faster scanning and noise reduction (matches circle-scanner.js)
    let max_dim = 600usize;
    let (work_rgba, w, h): ( std::borrow::Cow<'_, [u8]>, usize, usize ) =
        if width > max_dim || height > max_dim {
            let sc = (max_dim as f32 / width as f32).min(max_dim as f32 / height as f32);
            let tw = ((width as f32 * sc).round() as usize).max(1);
            let th = ((height as f32 * sc).round() as usize).max(1);
            let inv_sc = 1.0 / sc;
            let mut down = vec![0u8; tw * th * 4];
            for dy in 0..th {
                let sy = ((dy as f32 * inv_sc).round() as usize).min(height - 1);
                let dst_row = dy * tw * 4;
                let src_row = sy * width * 4;
                for dx in 0..tw {
                    let sx = ((dx as f32 * inv_sc).round() as usize).min(width - 1);
                    let di = dst_row + dx * 4;
                    let si = src_row + sx * 4;
                    down[di..di + 4].copy_from_slice(&rgba[si..si + 4]);
                }
            }
            (std::borrow::Cow::Owned(down), tw, th)
        } else {
            (std::borrow::Cow::Borrowed(rgba), width, height)
        };

    let len = w * h;

    // 1. Primary standard luminance pass
    let g_lum = to_channel_grayscale(&work_rgba, len, 0);
    if let Some(res) = scan_grayscale_buffer(&g_lum, w, h, aggressive) {
        return res;
    }

    // 2. High-chroma color pass for Pink, Red, Magenta, Cyan, Emerald, Sunset, and Neon barcodes
    if has_color_saturation(&work_rgba) {
        for mode in [1u8, 2u8, 3u8, 4u8] {
            let g_col = to_channel_grayscale(&work_rgba, len, mode);
            if let Some(res) = scan_grayscale_buffer(&g_col, w, h, aggressive) {
                return res;
            }
        }
    }

    ScanResult {
        ok: false,
        text: None,
        bytes: None,
        len: 0,
        chk: 0,
        rings: 0,
        density: 0.0,
        rot: 0.0,
        sep: 0.0,
        fixed: 0,
        reason: Some("No valid circular barcode detected".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Renders a synthetic anti-aliased RGBA image in arbitrary ink color & rotation to test
    /// multi-ring pink/colored UTF-8 barcodes (`"code0000อึ๊ดึ๊аnこに"`).
    fn render_colored_loncle(payload: &str, rings: usize, ink_rgb: [u8; 3], size: usize, rot_rad: f32) -> Vec<u8> {
        let d = 0.35f32;
        let bytes = payload.as_bytes();
        let rs = radii(rings);
        let ns: Vec<usize> = rs.iter().map(|&r| slot_count(r, d)).collect();
        let cap: usize = ns.iter().map(|&n| n - 1).sum();
        let mut chk = 0u8;
        for &b in bytes {
            chk = chk.wrapping_add(b);
        }
        let mut seq = Vec::with_capacity(cap);
        for i in (0..16).rev() {
            seq.push(((bytes.len() >> i) & 1) as u8);
        }
        for &b in bytes {
            for i in (0..8).rev() {
                seq.push(((b >> i) & 1) as u8);
            }
        }
        for i in (0..8).rev() {
            seq.push(((chk >> i) & 1) as u8);
        }
        let mut rng = Mulberry32::new(xmur3_seed(&format!("{}#pad", payload)));
        while seq.len() < cap {
            seq.push(if rng.next_f64() > 0.5 { 1 } else { 0 });
        }

        let mut ring_runs = Vec::with_capacity(rings);
        let mut idx = 0;
        for &n in &ns {
            let mut rbits = Vec::with_capacity(n);
            for j in 0..n {
                if j == 0 {
                    rbits.push(1u8);
                } else {
                    rbits.push(seq[idx]);
                    idx += 1;
                }
            }
            ring_runs.push(get_runs(&rbits));
        }

        let mut rgba = vec![255u8; size * size * 4];
        let scale = size as f32 / 400.0;
        let cx = size as f32 * 0.5;
        let cy = size as f32 * 0.5;
        let two_pi = std::f32::consts::PI * 2.0;

        for y in 0..size {
            for x in 0..size {
                let dx = (x as f32 + 0.5 - cx) / scale;
                let dy = (y as f32 + 0.5 - cy) / scale;
                let dist = dx.hypot(dy);
                let off = (y * size + x) * 4;
                if dist <= CENTER_R {
                    rgba[off] = 0;
                    rgba[off + 1] = 0;
                    rgba[off + 2] = 0;
                    continue;
                }
                for (ri, &r) in rs.iter().enumerate() {
                    if (dist - r).abs() <= 3.75 {
                        let n = ns[ri] as f32;
                        let slot = two_pi / n;
                        let mut ang = dy.atan2(dx) - rot_rad;
                        while ang < 0.0 {
                            ang += two_pi;
                        }
                        while ang >= two_pi {
                            ang -= two_pi;
                        }
                        let mut hit = false;
                        for run in &ring_runs[ri] {
                            if run.full {
                                hit = true;
                                break;
                            }
                            let a0 = (run.start as f32) * slot + slot * DASH_OFF;
                            let a1 = a0 + ((run.len - 1) as f32) * slot + slot * DASH_LEN;
                            let mut check_a = ang;
                            if check_a < a0 {
                                check_a += two_pi;
                            }
                            if check_a >= a0 && check_a <= a1 {
                                hit = true;
                                break;
                            }
                        }
                        if hit {
                            rgba[off] = ink_rgb[0];
                            rgba[off + 1] = ink_rgb[1];
                            rgba[off + 2] = ink_rgb[2];
                        }
                        break;
                    }
                }
            }
        }
        rgba
    }

    #[test]
    fn decodes_pink_multiring_utf8_without_false_zero() {
        let payload = "code0000อึ๊ดึ๊аnこに";
        // Bright pink/rose theme (#e11d48 = [225, 29, 72]) on 9 rings (35 UTF-8 bytes)
        let img = render_colored_loncle(payload, 9, [225, 29, 72], 600, 0.73);
        let res = scan_frame(&img, 600, 600, true);
        assert!(res.ok, "Expected pink 9-ring barcode to decode, got: {:?}", res.reason);
        assert_eq!(res.text.as_deref(), Some(payload));
        assert_eq!(res.rings, 9);
    }
}
