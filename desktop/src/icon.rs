/// Renders `assets/icon/senkron.svg` at the requested square pixel resolution (`size x size` RGBA).
///
/// Geometry (108x108 viewBox):
/// - Background squircle: x=4..104, y=4..104, rx=24, fill=#18181B
/// - Back note card: x=26..62, y=25..69, rx=7, fill=#F7F6F2
///   - Line 1: x=32..52, y=34..37.5, rx=1.75, fill=#71717A
///   - Line 2: x=32..46, y=42..45.5, rx=1.75, fill=#C8C4BA
/// - Front card: x=46..82, y=39..83, rx=7, fill=#C85A32
/// - Top sync arrow: (55,56)->(71,56) + head (67,51.5)->(71.5,56)->(67,60.5), stroke=4, #FFFFFF
/// - Bottom sync arrow: (73,68)->(57,68) + head (61,63.5)->(56.5,68)->(61,72.5), stroke=4, #FBF6EC
pub fn render_senkron_rgba(size: u32) -> Vec<u8> {
    let mut out = vec![0u8; (size * size * 4) as usize];
    let sub = 4u32;
    let inv_size = 108.0 / (size as f32);
    let inv_sub = 1.0 / (sub as f32);

    for py in 0..size {
        for px in 0..size {
            let mut acc_r = 0.0f32;
            let mut acc_g = 0.0f32;
            let mut acc_b = 0.0f32;
            let mut acc_a = 0.0f32;

            for sy in 0..sub {
                for sx in 0..sub {
                    let x = (px as f32 + (sx as f32 + 0.5) * inv_sub) * inv_size;
                    let y = (py as f32 + (sy as f32 + 0.5) * inv_sub) * inv_size;
                    let [r, g, b, a] = sample_svg(x, y);
                    acc_r += r * a;
                    acc_g += g * a;
                    acc_b += b * a;
                    acc_a += a;
                }
            }

            let samples = (sub * sub) as f32;
            let a = (acc_a / samples).clamp(0.0, 1.0);
            let (r, g, b) = if a > 0.0001 {
                (
                    (acc_r / acc_a).clamp(0.0, 255.0),
                    (acc_g / acc_a).clamp(0.0, 255.0),
                    (acc_b / acc_a).clamp(0.0, 255.0),
                )
            } else {
                (0.0, 0.0, 0.0)
            };

            let idx = ((py * size + px) * 4) as usize;
            out[idx] = r.round() as u8;
            out[idx + 1] = g.round() as u8;
            out[idx + 2] = b.round() as u8;
            out[idx + 3] = (a * 255.0).round() as u8;
        }
    }
    out
}

#[inline]
fn sample_svg(x: f32, y: f32) -> [f32; 4] {
    // Background squircle: rect(4, 4, 100, 100, rx=24) #18181B
    if !in_round_rect(x, y, 4.0, 4.0, 100.0, 100.0, 24.0) {
        return [0.0, 0.0, 0.0, 0.0];
    }

    let mut col = [24.0f32, 24.0, 27.0, 1.0];

    // Back note card: rect(26, 25, 36, 44, rx=7) #F7F6F2
    if in_round_rect(x, y, 26.0, 25.0, 36.0, 44.0, 7.0) {
        col = [247.0, 246.0, 242.0, 1.0];
        if in_round_rect(x, y, 32.0, 34.0, 20.0, 3.5, 1.75) {
            col = [113.0, 113.0, 122.0, 1.0]; // #71717A
        } else if in_round_rect(x, y, 32.0, 42.0, 14.0, 3.5, 1.75) {
            col = [200.0, 196.0, 186.0, 1.0]; // #C8C4BA
        }
    }

    // Front interlocking card: rect(46, 39, 36, 44, rx=7) #C85A32
    if in_round_rect(x, y, 46.0, 39.0, 36.0, 44.0, 7.0) {
        col = [200.0, 90.0, 50.0, 1.0];

        // Top arrow (#FFFFFF, stroke_width = 4 => half = 2.0)
        let d_top = dist_seg(x, y, 55.0, 56.0, 71.0, 56.0)
            .min(dist_seg(x, y, 67.0, 51.5, 71.5, 56.0))
            .min(dist_seg(x, y, 71.5, 56.0, 67.0, 60.5));
        if d_top <= 2.0 {
            return [255.0, 255.0, 255.0, 1.0];
        }

        // Bottom arrow (#FBF6EC, stroke_width = 4 => half = 2.0)
        let d_bot = dist_seg(x, y, 73.0, 68.0, 57.0, 68.0)
            .min(dist_seg(x, y, 61.0, 63.5, 56.5, 68.0))
            .min(dist_seg(x, y, 56.5, 68.0, 61.0, 72.5));
        if d_bot <= 2.0 {
            return [251.0, 246.0, 236.0, 1.0];
        }
    }

    col
}

#[inline]
fn in_round_rect(x: f32, y: f32, rx: f32, ry: f32, w: f32, h: f32, r: f32) -> bool {
    let cx = rx + w * 0.5;
    let cy = ry + h * 0.5;
    let bx = w * 0.5 - r;
    let by = h * 0.5 - r;
    let dx = (x - cx).abs() - bx;
    let dy = (y - cy).abs() - by;
    let ox = dx.max(0.0);
    let oy = dy.max(0.0);
    (ox * ox + oy * oy).sqrt() + dx.max(dy).min(0.0) <= r
}

#[inline]
fn dist_seg(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let vx = bx - ax;
    let vy = by - ay;
    let wx = px - ax;
    let wy = py - ay;
    let len_sq = vx * vx + vy * vy;
    let t = if len_sq > 0.0 {
        ((wx * vx + wy * vy) / len_sq).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let dx = px - (ax + t * vx);
    let dy = py - (ay + t * vy);
    (dx * dx + dy * dy).sqrt()
}
