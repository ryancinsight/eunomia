"""Check complex quotient fixtures using exact Python Fractions.

Run from any directory. The independent oracle searches the monotonic encoding
space and compares exact rational values to adjacent representable midpoints.
It uses neither the Rust significand accumulator nor its quotient algorithm.
"""
from fractions import Fraction
from pathlib import Path
import re

FORMATS = (
    ("F64", 11, 52, True), ("F32", 8, 23, True),
    ("F16", 5, 10, True), ("BF16", 8, 7, True),
    ("BF8", 5, 2, True), ("F8", 4, 3, False),
    ("BF4", 2, 1, False), ("F4", 3, 0, False),
)


def check_format(source, name, exp_bits, frac_bits, ieee):
    sign = 1 << (exp_bits + frac_bits)
    exp_mask = (1 << exp_bits) - 1
    frac_mask = (1 << frac_bits) - 1
    maximum = ((exp_mask - 1) << frac_bits) | frac_mask
    bias = (1 << (exp_bits - 1)) - 1

    def positive(bits):
        exponent = (bits >> frac_bits) & exp_mask
        mantissa = bits & frac_mask
        assert exponent != exp_mask
        if exponent:
            return Fraction((1 << frac_bits) | mantissa) * (
                Fraction(2) ** (exponent - bias - frac_bits)
            )
        return Fraction(mantissa) * Fraction(2) ** (1 - bias - frac_bits)

    def decode(bits):
        return -positive(bits) if bits & sign else positive(bits)

    def encode(value, negative_zero):
        negative = value < 0 or (value == 0 and negative_zero)
        value = abs(value)
        lo, hi = 0, maximum
        while lo < hi:
            mid = (lo + hi + 1) // 2
            if positive(mid) <= value:
                lo = mid
            else:
                hi = mid - 1
        if lo < maximum:
            midpoint = (positive(lo) + positive(lo + 1)) / 2
            if value > midpoint or (value == midpoint and lo & 1):
                lo += 1
        elif ieee:
            midpoint = (3 * positive(maximum) - positive(maximum - 1)) / 2
            if value >= midpoint:
                lo = exp_mask << frac_bits
        return lo | (sign if negative else 0)

    table = re.search(rf"const {name}_CASES:.*?= \[(.*?)\n\];", source, re.S)
    assert table is not None, name
    words = [int(word.replace("_", ""), 16)
             for word in re.findall(r"0x([0-9a-f_]+)", table[1])]
    assert len(words) % 6 == 0
    for index in range(0, len(words), 6):
        ar, ai, br, bi, expected_re, expected_im = words[index:index + 6]
        a, b, c, d = map(decode, (ar, ai, br, bi))
        sa, sb, sc, sd = (bool(word & sign) for word in (ar, ai, br, bi))
        denominator = c*c + d*d
        assert denominator != 0
        real_zero = a*c == b*d == 0 and sa != sc and sb != sd
        imag_zero = b*c == a*d == 0 and sb != sc and sa == sd
        actual = (encode((a*c + b*d) / denominator, real_zero),
                  encode((b*c - a*d) / denominator, imag_zero))
        assert actual == (expected_re, expected_im), (name, index // 6, actual)
    print(f"{name}: {len(words) // 6} exact reference fixtures")
    return len(words) // 6


if __name__ == "__main__":
    tests = Path(__file__).resolve().parents[1] / "crates/eunomia/tests"
    # The test target's fixture tables live in its submodule tree.
    paths = [tests / "complex_quotient_exact.rs",
             *sorted((tests / "complex_quotient_exact").glob("*.rs"))]
    text = "\n".join(path.read_text(encoding="utf-8") for path in paths)
    total = sum(check_format(text, *fmt) for fmt in FORMATS)
    print(f"{total} exact fixtures verified")
