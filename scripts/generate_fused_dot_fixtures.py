#!/usr/bin/env python3
"""Generate the exact-rational fixtures for `RealElement::fused_dot` (#316).

Every expected encoding is derived from `fractions.Fraction`: each operand is
decoded from its bit pattern into an exact rational, the products and their
sum are exact, and the sum is rounded once to the destination format by
comparing the scaled remainder with one half. No floating-point arithmetic
and no code of the crate is involved. The output is
`crates/eunomia/tests/fused_dot/fixtures.rs`; run from the repository root:

    python3 scripts/generate_fused_dot_fixtures.py

The generator is deterministic (fixed seed), so a rerun reproduces the file
byte for byte; `--check` exits non-zero when the checked-in file differs.
"""

from __future__ import annotations

import random
import struct
import sys
from fractions import Fraction
from pathlib import Path

OUTPUT = Path("crates/eunomia/tests/fused_dot/fixtures.rs")


class Format:
    def __init__(self, name: str, exponent: int, fraction: int, infinity: bool):
        self.name = name
        self.e = exponent
        self.m = fraction
        self.infinity = infinity
        self.bias = (1 << (exponent - 1)) - 1
        self.qmin = 1 - self.bias - fraction
        self.width = 1 + exponent + fraction

    # --- decoding -----------------------------------------------------------

    def decode(self, bits: int):
        """Return ('nan',), ('inf', negative) or ('finite', negative, Fraction)."""
        negative = (bits >> (self.e + self.m)) & 1 == 1
        field = (bits >> self.m) & ((1 << self.e) - 1)
        fraction = bits & ((1 << self.m) - 1)
        if field == (1 << self.e) - 1:
            if self.infinity and fraction == 0:
                return ("inf", negative)
            return ("nan",)
        if field == 0:
            value = Fraction(fraction) * Fraction(2) ** self.qmin
        else:
            value = Fraction((1 << self.m) | fraction) * Fraction(2) ** (
                field - 1 + self.qmin
            )
        return ("finite", negative, -value if negative else value)

    # --- encoding -----------------------------------------------------------

    def max_finite(self, negative: bool) -> int:
        return (
            (int(negative) << (self.e + self.m))
            | (((1 << self.e) - 2) << self.m)
            | ((1 << self.m) - 1)
        )

    def infinity_bits(self, negative: bool) -> int:
        if not self.infinity:
            return self.max_finite(negative)
        return (int(negative) << (self.e + self.m)) | (((1 << self.e) - 1) << self.m)

    def nan_bits(self) -> int:
        payload = 1 << (self.m - 1) if self.infinity else (1 << self.m) - 1
        return (((1 << self.e) - 1) << self.m) | payload

    def round(self, value: Fraction, negative_zero: bool) -> int:
        """Round an exact rational once, to nearest with ties to even."""
        sign = int(value < 0 or (value == 0 and negative_zero))
        magnitude = abs(value)
        if magnitude == 0:
            return sign << (self.e + self.m)
        # 2^top <= magnitude < 2^(top + 1)
        top = magnitude.numerator.bit_length() - magnitude.denominator.bit_length()
        if Fraction(2) ** top > magnitude:
            top -= 1
        quantum = max(top - self.m, self.qmin)
        scaled = magnitude / Fraction(2) ** quantum
        integer = scaled.numerator // scaled.denominator
        remainder = scaled - integer
        if remainder > Fraction(1, 2) or (remainder == Fraction(1, 2) and integer & 1):
            integer += 1
        if integer == 1 << (self.m + 1):
            integer >>= 1
            quantum += 1
        if integer == 0:
            return sign << (self.e + self.m)
        if integer >= 1 << self.m:
            field = quantum - self.qmin + 1
            if field > (1 << self.e) - 2:
                return self.infinity_bits(bool(sign))
            return (
                (sign << (self.e + self.m))
                | (field << self.m)
                | (integer - (1 << self.m))
            )
        assert quantum == self.qmin
        return (sign << (self.e + self.m)) | integer

    # --- the contract -------------------------------------------------------

    def dot(self, left: list[int], right: list[int]) -> int:
        """IEEE dot product rounded once: special values, then the exact sum."""
        nan = False
        infinities = set()
        total = Fraction(0)
        all_negative = len(left) > 0
        for a, b in zip(left, right, strict=True):
            x, y = self.decode(a), self.decode(b)
            negative = (a ^ b) >> (self.e + self.m) & 1 == 1
            all_negative = all_negative and negative
            if x[0] == "nan" or y[0] == "nan":
                nan = True
                continue
            if x[0] == "inf" or y[0] == "inf":
                other = y if x[0] == "inf" else x
                if other[0] == "finite" and other[2] == 0:
                    nan = True
                else:
                    infinities.add(negative)
                continue
            total += x[2] * y[2]
        if nan or len(infinities) == 2:
            return self.nan_bits()
        if infinities:
            return self.infinity_bits(infinities.pop())
        return self.round(total, all_negative)

    def sum(self, values: list[int]) -> int:
        one = self.round(Fraction(1), False)
        return self.dot(values, [one] * len(values))

    # --- helpers ------------------------------------------------------------

    def encode_value(self, value: Fraction) -> int:
        return self.round(value, False)

    def max_value(self) -> Fraction:
        return self.decode(self.max_finite(False))[2]


BINARY64 = Format("BINARY64", 11, 52, True)
BINARY32 = Format("BINARY32", 8, 23, True)
BFLOAT16 = Format("BFLOAT16", 8, 7, True)
HALF = Format("HALF", 5, 10, True)
FLOAT8 = Format("FLOAT8", 4, 3, False)


def f64_bits(value: float) -> int:
    return struct.unpack("<Q", struct.pack("<d", value))[0]


def power(fmt: Format, exponent: int, negative: bool = False) -> int:
    value = Fraction(2) ** exponent
    return fmt.encode_value(-value if negative else value)


def random_value(fmt: Format, rng: random.Random, low: int, high: int) -> int:
    """A random finite value with an exponent in [low, high]."""
    exponent = rng.randint(low, high)
    significand = rng.getrandbits(fmt.m) | (1 << fmt.m)
    value = Fraction(significand) * Fraction(2) ** (exponent - fmt.m)
    if rng.random() < 0.5:
        value = -value
    return fmt.encode_value(value)


def gen_dot(fmt: Format, rng: random.Random, n: int, log2_condition: int):
    """Ogita, Rump and Oishi's GenDot (SIAM J. Sci. Comput. 2005, Alg. 6.1)."""
    half = n // 2
    b = log2_condition
    exponents = [rng.randint(0, b // 2) for _ in range(half)]
    exponents[0] = b // 2 + 1
    exponents[-1] = 0
    left, right = [], []

    def uniform(exponent: int) -> Fraction:
        # (2·rand - 1)·2^exponent with a format-width random significand.
        numerator = rng.randint(-(1 << fmt.m), 1 << fmt.m)
        return Fraction(numerator, 1 << fmt.m) * Fraction(2) ** exponent

    for exponent in exponents:
        left.append(fmt.encode_value(uniform(exponent)))
        right.append(fmt.encode_value(uniform(exponent)))
    tail = n - half
    for index in range(tail):
        exponent = round(b / 2 * (tail - 1 - index) / max(tail - 1, 1))
        x = uniform(exponent)
        if x == 0:
            x = Fraction(2) ** exponent
        left.append(fmt.encode_value(x))
        partial = sum(
            (fmt.decode(a)[2] * fmt.decode(c)[2] for a, c in zip(left, right)),
            Fraction(0),
        )
        target = uniform(exponent) - partial
        right.append(fmt.encode_value(target / fmt.decode(left[-1])[2]))
    order = list(range(n))
    rng.shuffle(order)
    return [left[i] for i in order], [right[i] for i in order]


def dot_cases(fmt: Format, rng: random.Random) -> list[tuple[list[int], list[int]]]:
    one = power(fmt, 0)
    cases: list[tuple[list[int], list[int]]] = []
    big = fmt.m + 1
    # #316: sequential accumulation loses the 1.
    cases.append(([power(fmt, big), one, power(fmt, big, True)], [one, one, one]))
    # A 2×2 determinant (cross product) that cancels to -1:
    # (2^h + 1)(2^h - 1) - 2^h·2^h.
    h = (fmt.m + 1) // 2
    above = fmt.encode_value(Fraction(2) ** h + 1)
    below = fmt.encode_value(Fraction(2) ** h - 1)
    cases.append(([above, power(fmt, h)], [below, power(fmt, h, True)]))
    # Gram entries of J = [[2^big, 1, -2^big], [1, 1, 1]]: (J Jᵀ)₀₁ = 1 and
    # (J Jᵀ)₀₀ = 2^(2·big+1) + 1.
    row0 = [power(fmt, big), one, power(fmt, big, True)]
    cases.append((row0, row0))
    # Ties: 1 + 2^-(m+1) is a midpoint (to even), and just above it.
    half_ulp = power(fmt, -(fmt.m + 1))
    cases.append(([one, half_ulp], [one, one]))
    cases.append(([one, half_ulp, half_ulp], [one, one, power(fmt, -(fmt.m + 2))]))
    three = fmt.encode_value(Fraction(3))
    cases.append(([three, half_ulp], [one, one]))
    # Products that overflow alone but cancel, leaving a small residual.
    maximum = fmt.max_finite(False)
    two = power(fmt, 1)
    half = power(fmt, -1)
    cases.append(([maximum, maximum | (1 << (fmt.e + fmt.m)), half], [two, two, three]))
    # A total that overflows, and one that rounds back below the threshold.
    cases.append(([maximum, maximum], [one, one]))
    cases.append(
        ([maximum, power(fmt, fmt.bias - fmt.m - 1)], [one, one])
    )
    # Subnormal totals: products far below the least normal value cancel.
    tiny = fmt.round(Fraction(2) ** fmt.qmin, False)
    k = (1 - fmt.bias) // 2 - 2
    small = power(fmt, k)
    cases.append(([small, small | (1 << (fmt.e + fmt.m)), tiny], [small, small, three]))
    # (1 + 2^-m)²·2^(2k) lands in the subnormal range with bits to round off.
    odd = fmt.encode_value((1 + Fraction(1, 1 << fmt.m)) * Fraction(2) ** k)
    cases.append(([odd, tiny], [odd, three]))
    cases.append(([odd, odd | (1 << (fmt.e + fmt.m))], [odd, small]))
    cases.append(([tiny, tiny, tiny], [half, half, half]))
    # Huge dynamic range: 2^k·2^-k terms with a cancelling pair.
    k = fmt.bias - 2
    cases.append(
        (
            [power(fmt, k), power(fmt, -k), power(fmt, k, True), one],
            [power(fmt, -k), power(fmt, k), power(fmt, -k), power(fmt, -fmt.m - 3)],
        )
    )
    # Signed zeros.
    zero, negative_zero = 0, 1 << (fmt.e + fmt.m)
    cases.append(([negative_zero, zero], [one, negative_zero]))
    cases.append(([negative_zero, zero], [one, one]))
    cases.append(([one, one], [one, fmt.encode_value(Fraction(-1))]))
    # Special values.
    if fmt.infinity:
        infinity = fmt.infinity_bits(False)
        cases.append(([infinity, one], [one, power(fmt, fmt.bias)]))
        cases.append(([infinity, infinity], [one, fmt.encode_value(Fraction(-1))]))
        cases.append(([infinity, zero], [zero, one]))
    cases.append(([fmt.nan_bits(), one], [one, one]))
    # Random well-scaled data and wide exponent ranges.
    spread = min(fmt.bias - 2, 40)
    for n in (1, 2, 3, 5, 8, 13, 16):
        left = [random_value(fmt, rng, -4, 4) for _ in range(n)]
        right = [random_value(fmt, rng, -4, 4) for _ in range(n)]
        cases.append((left, right))
        left = [random_value(fmt, rng, -spread, spread) for _ in range(n)]
        right = [random_value(fmt, rng, -spread, spread) for _ in range(n)]
        cases.append((left, right))
    # Ill-conditioned GenDot data.
    if fmt.m >= 10:
        conditions = (8, 30, 60, 100) if fmt.m >= 23 else (6, 12)
        if fmt.m >= 52:
            conditions = (20, 60, 120, 200)
        for log2_condition in conditions:
            for n in (6, 24, 64):
                cases.append(gen_dot(fmt, rng, n, log2_condition))
    return cases


def sum_cases(fmt: Format, rng: random.Random) -> list[list[int]]:
    one = power(fmt, 0)
    maximum = fmt.max_finite(False)
    tiny = fmt.round(Fraction(2) ** fmt.qmin, False)
    cases = [
        [],
        [power(fmt, fmt.m + 1), one, power(fmt, fmt.m + 1, True)],
        [maximum, maximum, maximum | (1 << (fmt.e + fmt.m))],
        [tiny, tiny | (1 << (fmt.e + fmt.m)), tiny, tiny],
        [1 << (fmt.e + fmt.m), 1 << (fmt.e + fmt.m)],
        [one, power(fmt, -(fmt.m + 1))],
    ]
    for n in (1, 4, 7, 16, 33):
        cases.append([random_value(fmt, rng, -30, 30) for _ in range(n)])
    return cases


def hexes(values: list[int], width: int) -> str:
    digits = (width + 3) // 4

    def literal(value: int) -> str:
        text = f"{value:0{digits}X}"
        if digits > 4:
            # Group by four digits, as Clippy's `unreadable_literal` asks.
            text = "_".join(text[i : i + 4] for i in range(0, digits, 4))
        return f"0x{text}"

    return ", ".join(literal(v) for v in values)


def render() -> str:
    rng = random.Random(316)
    out = [
        "//! Exact-rational fixtures for `fused_dot` and `fused_sum` (#316).",
        "//!",
        "//! Generated by `scripts/generate_fused_dot_fixtures.py` from",
        "//! `fractions.Fraction`; do not edit by hand. Each dot row is",
        "//! `(left, right, expected)` and each sum row `(values, expected)`, all",
        "//! as encodings of the table's format.",
        "",
    ]
    for fmt in (BINARY64, BINARY32, BFLOAT16, HALF, FLOAT8):
        kind = (
            "u64"
            if fmt.width > 32
            else ("u32" if fmt.width > 16 else ("u16" if fmt.width > 8 else "u8"))
        )
        out.append(f"/// `{fmt.name}` dot products.")
        out.append("#[rustfmt::skip]")
        out.append(f"pub(crate) const {fmt.name}_DOT: &[(&[{kind}], &[{kind}], {kind})] = &[")
        for left, right in dot_cases(fmt, rng):
            expected = fmt.dot(left, right)
            out.append(
                f"    (&[{hexes(left, fmt.width)}], &[{hexes(right, fmt.width)}], "
                f"{hexes([expected], fmt.width)}),"
            )
        out.append("];")
        out.append("")
        out.append(f"/// `{fmt.name}` sums.")
        out.append("#[rustfmt::skip]")
        out.append(f"pub(crate) const {fmt.name}_SUM: &[(&[{kind}], {kind})] = &[")
        for values in sum_cases(fmt, rng):
            expected = fmt.sum(values)
            out.append(f"    (&[{hexes(values, fmt.width)}], {hexes([expected], fmt.width)}),")
        out.append("];")
        out.append("")
    return "\n".join(out)


def self_check() -> None:
    """The rational rounding agrees with CPython's correctly rounded division."""
    rng = random.Random(1)
    for _ in range(2000):
        numerator = rng.getrandbits(rng.randint(1, 200)) * rng.choice((-1, 1))
        denominator = rng.getrandbits(rng.randint(1, 200)) or 1
        value = Fraction(numerator, denominator) * Fraction(2) ** rng.randint(-1100, 1000)
        try:
            expected = f64_bits(value.numerator / value.denominator)
        except OverflowError:
            continue
        got = BINARY64.round(value, False)
        if value == 0:
            continue
        assert got == expected, (value, hex(got), hex(expected))


def main() -> int:
    self_check()
    text = render()
    if "--check" in sys.argv:
        if OUTPUT.read_text() != text:
            print(f"{OUTPUT} is out of date", file=sys.stderr)
            return 1
        return 0
    OUTPUT.parent.mkdir(parents=True, exist_ok=True)
    OUTPUT.write_text(text)
    return 0


if __name__ == "__main__":
    sys.exit(main())
