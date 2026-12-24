//! The print: a small mirrored picture drawn from what is inside a package.

use sha2::{Digest, Sha256};

pub type Grid = [[u8; 5]; 5]; // 0 empty, 1 lit, 2 highlight

pub fn grid(content: &str) -> Grid {
    for round in 0u32.. {
        let bytes = Sha256::digest(format!("{content}#{round}"));
        let mut g = [[0u8; 5]; 5];
        for y in 0..5 {
            for x in 0..3 {
                let lit = u8::from(bytes[y * 3 + x] > 115);
                g[y][x] = lit;
                g[y][4 - x] = lit;
            }
        }
        let count = g.iter().flatten().filter(|v| **v == 1).count();
        let lit: Vec<(usize, usize)> = (0..5).flat_map(|y| (0..2).map(move |x| (x, y))).filter(|(x, y)| g[*y][*x] == 1).collect();
        if !(11..=18).contains(&count) || lit.is_empty() || reads_as_cross(&g) {
            continue;
        }
        let (x, y) = lit[bytes[20] as usize % lit.len()];
        g[y][x] = 2;
        g[y][4 - x] = 2;
        return g;
    }
    unreachable!()
}

fn reads_as_cross(g: &Grid) -> bool {
    for y in 1..4 {
        for x in 1..4 {
            let v = g[y][x];
            let arms = g[y - 1][x] == v && g[y + 1][x] == v && g[y][x - 1] == v && g[y][x + 1] == v;
            let corners = [(y - 1, x - 1), (y - 1, x + 1), (y + 1, x - 1), (y + 1, x + 1)];
            if arms && corners.iter().filter(|(b, a)| g[*b][*a] == v).count() < 3 {
                return true;
            }
        }
    }
    (0..3).any(|y| {
        [true, false].iter().any(|down| {
            let row = |n: usize| if *down { g[y + n] } else { g[4 - y - n] };
            let (a, b, c) = (row(0), row(1), row(2));
            a[1] == 1 && a[2] == 1 && b[2] == 1 && b[1] == 0 && c[2] == 1 && c[1] == 0
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_mirrored_and_never_a_cross() {
        assert_eq!(grid("a"), grid("a"));
        assert_ne!(grid("a"), grid("b"));
        for n in 0..500 {
            let g = grid(&n.to_string());
            assert!(g.iter().all(|r| r[0] == r[4] && r[1] == r[3]));
            let plain = g.map(|r| r.map(|v| v.min(1)));
            assert!(!reads_as_cross(&plain));
        }
    }
}
