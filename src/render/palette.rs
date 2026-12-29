//! Color ramps for interface neutrals. Bitmaps, video, SVGs and subtitle
//! colors bypass the ramps. Both themes start from the same UI tone numbers.

// Interpolate once at compile time. The frame loop needs only an array lookup.
const fn ramp(keys: &[(usize, u32)]) -> [u32; 256] {
    let mut colors = [0; 256];
    let mut i = 1;
    while i < keys.len() {
        let (lo, from) = keys[i - 1];
        let (hi, to) = keys[i];
        let mut p = lo;
        while p <= hi {
            let mut color = 0;
            let mut s = 0;
            while s <= 16 {
                let a = (from >> s) & 255;
                let b = (to >> s) & 255;
                let range = (hi - lo) as u32;
                let v = (a * (hi - p) as u32 + b * (p - lo) as u32 + range / 2) / range;
                color |= v << s;
                s += 8;
            }
            colors[p] = color;
            p += 1;
        }
        i += 1;
    }
    colors
}

const NIGHT: [u32; 256] = ramp(&[
    (0, 0x030916),
    (9, 0x071429),
    (14, 0x0b1c34),
    (21, 0x10243e),
    (27, 0x142c4b),
    (35, 0x1e3a5b),
    (48, 0x29496d),
    (70, 0x385c84),
    (110, 0x7895b6),
    (139, 0x99b3ce),
    (166, 0xb5cbe4),
    (195, 0xd0e1f5),
    (235, 0xf0f6ff),
    (255, 0xffffff),
]);
const DAY: [u32; 256] = ramp(&[
    (0, 0xffffff),
    (10, 0xf7fbff),
    (14, 0xeff6ff),
    (21, 0xe6f0fc),
    (27, 0xdceafb),
    (35, 0xcddff5),
    (48, 0xb3cce8),
    (70, 0x9ab8da),
    (110, 0x617f9f),
    (138, 0x4c698b),
    (166, 0x38587a),
    (195, 0x254466),
    (235, 0x122d50),
    (255, 0x071a33),
]);

pub(super) fn tone(rgb: u32, light: bool, contrast: bool) -> u32 {
    let n = rgb as u8 as usize;
    if rgb != n as u32 * 0x010101 {
        return rgb;
    }
    match (light, contrast, n) {
        (false, true, 0..=34) => 0x030916,
        (false, true, 111..) => 0xf4f9ff,
        (true, true, 111..) => 0x071a33,
        (true, _, _) => DAY[n],
        (false, _, _) => NIGHT[n],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn neutral_ramps_preserve_order_and_explicit_colors() {
        for pair in NIGHT.windows(2) {
            assert!(pair[0] <= pair[1]);
        }
        for pair in DAY.windows(2) {
            assert!(pair[0] >= pair[1]);
        }
        for light in [false, true] {
            for color in crate::settings::ACCENTS {
                if color != 0xc0c0c0 {
                    assert_eq!(tone(color, light, false), color);
                }
            }
        }
    }
}
