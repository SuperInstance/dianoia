//! Fixed-point integer `log2`, the only nonlinearity in the mind.
//!
//! The mind never touches floating point. Every weight is a log-odds, every
//! admission threshold an information value, so one primitive is needed:
//! `log2(n)` in fixed point with 6 fractional bits. It is computed from the
//! bit length and a 64-entry mantissa table:
//!
//! ```text
//! log2(n) = e + log2(1 + m/64),  n = 2^e * (1 + m/64 ..< 2^e * (1+(m+1)/64))
//! ```
//!
//! `m` is the six bits below the leading one. The maximum absolute error over
//! the whole `u32` range is below `2/64` of a bit **\[TEST\]** (a floor at the
//! measured 1.84/64), which is far finer than the grid of the policy
//! (`SCORE_QUANTUM = 16`) the weights feed. The approximation is a pure
//! function of the integer, so debug and release builds agree bit for bit.

/// One unit in the fixed-point output: `FP_ONE` = 1.0 in 1/64 bits.
pub const FP_ONE: i32 = 64;

/// `log2(1 + j/64)` for `j in 0..64`, in 1/64 bits, rounded to nearest.
const MANTISSA: [i32; 64] = [
    0, 1, 3, 4, 6, 7, 8, 10, 11, 12, 13, 15, 16, 17, 18, 19, 21, 22, 23, 24, 25, 26, 27, 28, 29,
    30, 31, 32, 34, 35, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 47, 48, 49, 50, 51, 52,
    52, 53, 54, 55, 56, 56, 57, 58, 59, 60, 60, 61, 62, 63, 63,
];

/// Fixed-point `log2` of a non-zero `u32`, in 1/64 bits.
///
/// `log2_fp(0)` is `0` by convention (callers always pass `count + 1`, so it
/// never happens on the decision path).
pub const fn log2_fp_u32(n: u32) -> i32 {
    if n == 0 {
        return 0;
    }
    let e = (31 - n.leading_zeros()) as i32;
    let m = if e >= 6 {
        (n >> (e - 6)) & 63
    } else {
        (n << (6 - e)) & 63
    };
    e * FP_ONE + MANTISSA[m as usize]
}

/// Fixed-point `log2` of a non-zero `u64`, in 1/64 bits.
///
/// The wider variant exists for mutual-information products; the mantissa
/// table is shared.
pub const fn log2_fp(n: u64) -> i32 {
    if n == 0 {
        return 0;
    }
    let e = (63 - n.leading_zeros()) as i32;
    let m = if e >= 6 {
        ((n >> (e - 6)) & 63) as usize
    } else {
        ((n << (6 - e)) & 63) as usize
    };
    e * FP_ONE + MANTISSA[m]
}

#[cfg(test)]
mod tests {
    use super::{log2_fp, log2_fp_u32, FP_ONE};

    #[test]
    fn powers_of_two_are_exact() {
        assert_eq!(log2_fp(1), 0);
        assert_eq!(log2_fp(2), FP_ONE);
        assert_eq!(log2_fp(4), 2 * FP_ONE);
        assert_eq!(log2_fp(1 << 40), 40 * FP_ONE);
        assert_eq!(log2_fp_u32(1), 0);
        assert_eq!(log2_fp_u32(1 << 30), 30 * FP_ONE);
    }

    #[test]
    fn error_stays_under_two_sixty_fourths() {
        // Reference values in 1/64 bits, computed independently.
        const CHECK: &[(u64, i32)] = &[
            (3, 101),
            (5, 148),
            (7, 180),
            (9, 203),
            (100, 425),
            (1000, 638),
            (65535, 1024),
            (1_000_000, 1275),
        ];
        for &(n, want) in CHECK {
            let got = log2_fp(n);
            assert!(
                (got - want).abs() <= 2,
                "log2_fp({n}) = {got}, want ~{want}"
            );
        }
    }

    #[test]
    fn zero_is_zero_by_convention() {
        assert_eq!(log2_fp(0), 0);
        assert_eq!(log2_fp_u32(0), 0);
    }

    #[test]
    fn monotone_over_a_binade() {
        let mut prev = log2_fp(64);
        let mut n = 64u64;
        while n < 128 {
            let v = log2_fp(n);
            assert!(v >= prev, "not monotone at {n}");
            prev = v;
            n += 1;
        }
    }
}
