#[derive(Clone, Copy, Debug)]
struct V {
    x: i32,
    y: i32,
}
// Adapted from FreeType 2.13.2 `FT_Outline_EmboldenXY` (src/base/ftoutln.c).
// Integer arithmetic follows the upstream algorithm; see
// `TITLE_EMBOLDEN_PROVENANCE.md` for source and license details.
fn msb(x: u32) -> i32 {
    31 - x.leading_zeros() as i32
}
fn mulfix(a: i32, b: i32) -> i32 {
    let n = (a as i64) * (b as i64);
    ((n + 0x8000 + (if n < 0 { -1 } else { 0 })) >> 16) as i32
}
fn muldiv(a: i32, b: i32, c: i32) -> i32 {
    if c == 0 {
        return i32::MAX;
    }
    let neg = (a < 0) ^ (b < 0) ^ (c < 0);
    let (a, b, c) = (
        a.unsigned_abs() as u64,
        b.unsigned_abs() as u64,
        c.unsigned_abs() as u64,
    );
    let q = (a * b + (c >> 1)) / c;
    if neg { -(q as i32) } else { q as i32 }
}
fn norm(v: &mut V) -> u32 {
    let (mut x, mut y) = (v.x.unsigned_abs(), v.y.unsigned_abs());
    let (sx, sy) = (if v.x < 0 { -1 } else { 1 }, if v.y < 0 { -1 } else { 1 });
    if x == 0 {
        if y > 0 {
            v.y = sy * 65536
        }
        return y;
    }
    if y == 0 {
        v.x = sx * 65536;
        return x;
    }
    let mut l = if x > y {
        x.wrapping_add(y >> 1)
    } else {
        y.wrapping_add(x >> 1)
    };
    let mut shift = 31 - msb(l);
    shift -= 15 + ((l >= (0xaaaa_aaaau32 >> shift)) as i32);
    if shift > 0 {
        x = x.wrapping_shl(shift as u32);
        y = y.wrapping_shl(shift as u32);
        l = if x > y {
            x.wrapping_add(y >> 1)
        } else {
            y.wrapping_add(x >> 1)
        }
    } else {
        x >>= -shift;
        y >>= -shift;
        l >>= -shift
    }
    let mut b = 0x10000u32.wrapping_sub(l) as i32;
    let (xi, yi) = (x as i32, y as i32);
    let (mut u, mut vv, mut z);
    loop {
        u = xi.wrapping_add(xi.wrapping_mul(b) >> 16) as u32;
        vv = yi.wrapping_add(yi.wrapping_mul(b) >> 16) as u32;
        let sq = u.wrapping_mul(u).wrapping_add(vv.wrapping_mul(vv));
        z = (-(sq as i32)) / 0x200;
        z = z.wrapping_mul((0x10000i32.wrapping_add(b)) >> 8) / 0x10000;
        b = b.wrapping_add(z);
        if z <= 0 {
            break;
        }
    }
    v.x = if sx < 0 { -(u as i32) } else { u as i32 };
    v.y = if sy < 0 { -(vv as i32) } else { vv as i32 };
    let sum = u.wrapping_mul(x).wrapping_add(vv.wrapping_mul(y));
    l = (0x10000i32.wrapping_add(sum as i32) / 0x10000) as u32;
    if shift > 0 {
        l = l.wrapping_add(1u32 << (shift - 1)) >> shift
    } else {
        l = l.wrapping_shl((-shift) as u32)
    }
    l
}
fn orientation(points: &[V], ends: &[usize]) -> i32 {
    let xmin = points.iter().map(|p| p.x).min().unwrap_or(0);
    let xmax = points.iter().map(|p| p.x).max().unwrap_or(0);
    let ymin = points.iter().map(|p| p.y).min().unwrap_or(0);
    let ymax = points.iter().map(|p| p.y).max().unwrap_or(0);
    if xmin == xmax || ymin == ymax {
        return 0;
    }
    let xs = (msb(xmax.unsigned_abs() | xmin.unsigned_abs()) - 14).max(0) as u32;
    let ys = (msb((ymax - ymin) as u32) - 14).max(0) as u32;
    let mut area = 0i64;
    let mut first = 0;
    for &last in ends {
        let mut prev = V {
            x: points[last].x >> xs,
            y: points[last].y >> ys,
        };
        for cur0 in &points[first..=last] {
            let cur = V {
                x: cur0.x >> xs,
                y: cur0.y >> ys,
            };
            area += (cur.y - prev.y) as i64 * (cur.x + prev.x) as i64;
            prev = cur;
        }
        first = last + 1;
    }
    if area > 0 {
        1
    } else if area < 0 {
        -1
    } else {
        0
    }
}
fn embolden(points: &mut [V], ends: &[usize], mut xs: i32, mut ys: i32) -> bool {
    xs /= 2;
    ys /= 2;
    if xs == 0 && ys == 0 {
        return true;
    }
    let orient = orientation(points, ends);
    if orient == 0 {
        return false;
    }
    let mut first = 0usize;
    for &last in ends {
        let mut inn = V { x: 0, y: 0 };
        let mut anchor = V { x: 0, y: 0 };
        let (mut lin, mut lanchor) = (0i32, 0i32);
        let (mut i, mut j, mut k) = (last, first, -1isize);
        while j != i && i as isize != k {
            let (out, lout) = if j as isize != k {
                let mut o = V {
                    x: points[j].x - points[i].x,
                    y: points[j].y - points[i].y,
                };
                let l = norm(&mut o) as i32;
                if l == 0 {
                    j = if j < last { j + 1 } else { first };
                    continue;
                }
                (o, l)
            } else {
                (anchor, lanchor)
            };
            if lin != 0 {
                if k < 0 {
                    k = i as isize;
                    anchor = inn;
                    lanchor = lin
                }
                let mut d = mulfix(inn.x, out.x) + mulfix(inn.y, out.y);
                let (mut sx, mut sy) = (0, 0);
                if d > -0xf000 {
                    d += 0x10000;
                    sx = inn.y + out.y;
                    sy = inn.x + out.x;
                    if orient < 0 {
                        sx = -sx
                    } else {
                        sy = -sy
                    }
                    let mut q = mulfix(out.x, inn.y) - mulfix(out.y, inn.x);
                    if orient < 0 {
                        q = -q
                    }
                    let l = lin.min(lout);
                    sx = if mulfix(xs, q) <= mulfix(l, d) {
                        muldiv(sx, xs, d)
                    } else {
                        muldiv(sx, l, q)
                    };
                    sy = if mulfix(ys, q) <= mulfix(l, d) {
                        muldiv(sy, ys, d)
                    } else {
                        muldiv(sy, l, q)
                    };
                }
                while i != j {
                    points[i].x += xs + sx;
                    points[i].y += ys + sy;
                    i = if i < last { i + 1 } else { first }
                }
            } else {
                i = j
            }
            inn = out;
            lin = lout;
            j = if j < last { j + 1 } else { first };
        }
        first = last + 1;
    }
    true
}

pub(super) fn hook(
    points: &mut [skrifa::raw::types::Point<skrifa::raw::types::F26Dot6>],
    _flags: &[skrifa::raw::tables::glyf::PointFlags],
    contours: &[u16],
) {
    let mut coords: Vec<_> = points
        .iter()
        .map(|point| V {
            x: point.x.to_bits(),
            y: point.y.to_bits(),
        })
        .collect();
    let ends: Vec<_> = contours.iter().map(|end| usize::from(*end)).collect();
    if embolden(&mut coords, &ends, 95, 95) {
        for (point, coord) in points.iter_mut().zip(coords) {
            point.x = skrifa::raw::types::F26Dot6::from_bits(coord.x);
            point.y = skrifa::raw::types::F26Dot6::from_bits(coord.y);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::hook;
    use skrifa::raw::types::{F26Dot6, Point};

    #[test]
    fn glyph_51_matches_freetype_2_13_2_hint_point_fixture() {
        let before = [
            (407, 653),
            (407, 0),
            (198, 0),
            (198, 1664),
            (653, 1664),
            (1231, 1664),
            (1231, 1179),
            (1231, 932),
            (919, 653),
            (622, 653),
            (407, 832),
            (598, 832),
            (821, 832),
            (1014, 995),
            (1014, 1169),
            (1014, 1485),
            (633, 1485),
            (407, 1485),
        ];
        let expected = [
            (501, 653),
            (501, 0),
            (198, 0),
            (198, 1758),
            (700, 1758),
            (1325, 1758),
            (1325, 1226),
            (1325, 958),
            (984, 653),
            (669, 653),
            (501, 926),
            (645, 926),
            (851, 926),
            (1014, 1064),
            (1014, 1216),
            (1014, 1485),
            (680, 1485),
            (501, 1485),
        ];
        let mut points = before.map(|(x, y)| Point {
            x: F26Dot6::from_bits(x),
            y: F26Dot6::from_bits(y),
        });
        hook(&mut points, &[], &[9, 17]);
        let actual: Vec<_> = points
            .iter()
            .map(|p| (p.x.to_bits(), p.y.to_bits()))
            .collect();
        assert_eq!(actual, expected);
    }
}
#[test]
fn four_pinned_freetype_point_families() {
    let cases: &[(u32, &[(i32, i32, u8)], &[usize], &[(i32, i32, u8)])] = &[
        (
            51,
            &[
                (407, 653, 181),
                (407, 0, 25),
                (198, 0, 9),
                (198, 1664, 17),
                (653, 1664, 1),
                (1231, 1664, 0),
                (1231, 1179, 9),
                (1231, 932, 0),
                (919, 653, 0),
                (622, 653, 1),
                (407, 832, 25),
                (598, 832, 1),
                (821, 832, 0),
                (1014, 995, 0),
                (1014, 1169, 9),
                (1014, 1485, 0),
                (633, 1485, 1),
                (407, 1485, 17),
            ],
            &[9, 17],
            &[
                (501, 653, 181),
                (501, 0, 25),
                (198, 0, 9),
                (198, 1758, 17),
                (700, 1758, 1),
                (1325, 1758, 0),
                (1325, 1226, 9),
                (1325, 958, 0),
                (984, 653, 0),
                (669, 653, 1),
                (501, 926, 25),
                (645, 926, 1),
                (851, 926, 0),
                (1014, 1064, 0),
                (1014, 1216, 9),
                (1014, 1485, 0),
                (680, 1485, 1),
                (501, 1485, 17),
            ],
        ),
        (
            72,
            &[
                (1233, 534, 173),
                (362, 534, 25),
                (371, 179, 0),
                (749, 179, 17),
                (969, 179, 0),
                (1166, 265, 25),
                (1166, 85, 1),
                (979, 0, 0),
                (756, 0, 17),
                (481, 0, 0),
                (150, 319, 0),
                (150, 599, 9),
                (150, 884, 0),
                (455, 1216, 0),
                (710, 1216, 17),
                (948, 1216, 0),
                (1233, 913, 0),
                (1233, 662, 1),
                (367, 704, 25),
                (1011, 704, 9),
                (1011, 1046, 0),
                (705, 1046, 17),
                (396, 1046, 0),
            ],
            &[17, 22],
            &[
                (1327, 534, 173),
                (457, 534, 25),
                (464, 273, 0),
                (796, 273, 17),
                (1006, 273, 0),
                (1260, 384, 25),
                (1260, 102, 1),
                (1036, 0, 0),
                (803, 0, 17),
                (509, 0, 0),
                (150, 346, 0),
                (150, 646, 9),
                (150, 949, 0),
                (481, 1310, 0),
                (757, 1310, 17),
                (1015, 1310, 0),
                (1327, 979, 0),
                (1327, 709, 1),
                (465, 798, 25),
                (1011, 798, 9),
                (1011, 1046, 0),
                (752, 1046, 17),
                (486, 1046, 0),
            ],
        ),
        (
            85,
            &[
                (1191, 1165, 173),
                (1136, 978, 17),
                (998, 1037, 0),
                (884, 1037, 17),
                (701, 1037, 0),
                (502, 835, 0),
                (502, 645, 1),
                (502, 0, 25),
                (297, 0, 9),
                (297, 1216, 17),
                (463, 1216, 1),
                (488, 976, 25),
                (497, 976, 1),
                (582, 1105, 0),
                (778, 1216, 0),
                (921, 1216, 17),
                (1054, 1216, 0),
            ],
            &[16],
            &[
                (1295, 1241, 173),
                (1213, 961, 17),
                (1035, 1037, 0),
                (931, 1037, 17),
                (768, 1037, 0),
                (596, 863, 0),
                (596, 692, 1),
                (596, 0, 25),
                (297, 0, 9),
                (297, 1310, 17),
                (552, 1310, 1),
                (544, 1033, 25),
                (535, 1040, 1),
                (596, 1187, 0),
                (813, 1310, 0),
                (968, 1310, 17),
                (1109, 1310, 0),
            ],
        ),
        (
            82,
            &[
                (686, 0, 181),
                (443, 0, 0),
                (129, 332, 0),
                (129, 610, 9),
                (129, 891, 0),
                (434, 1216, 0),
                (693, 1216, 17),
                (938, 1216, 0),
                (1251, 885, 0),
                (1251, 610, 9),
                (1251, 327, 0),
                (943, 0, 0),
                (691, 170, 17),
                (1040, 170, 0),
                (1040, 610, 9),
                (1040, 1046, 0),
                (689, 1046, 17),
                (341, 1046, 0),
                (341, 610, 9),
                (341, 170, 0),
            ],
            &[11, 19],
            &[
                (733, 0, 181),
                (470, 0, 0),
                (129, 360, 0),
                (129, 657, 9),
                (129, 957, 0),
                (461, 1310, 0),
                (740, 1310, 17),
                (1005, 1310, 0),
                (1345, 951, 0),
                (1345, 657, 9),
                (1345, 355, 0),
                (1010, 0, 0),
                (738, 264, 17),
                (1040, 264, 0),
                (1040, 657, 9),
                (1040, 1046, 0),
                (736, 1046, 17),
                (435, 1046, 0),
                (435, 657, 9),
                (435, 264, 0),
            ],
        ),
    ];
    for &(id, before, ends, expected) in cases {
        let mut pts: Vec<V> = before.iter().map(|p| V { x: p.0, y: p.1 }).collect();
        assert!(embolden(&mut pts, ends, 95, 95), "orientation {id}");
        let actual: Vec<_> = pts
            .iter()
            .zip(before)
            .map(|(p, b)| (p.x, p.y, b.2))
            .collect();
        assert_eq!(&actual, expected, "glyph {id}");
        println!(
            "glyph {id}: exact {} points; FreeType reference advance delta +95/64 px (not mutated by this point hook)",
            actual.len()
        );
    }
}
