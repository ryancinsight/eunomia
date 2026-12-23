"""Regenerate the independent small-format scaled-exp digest in this test.

Only Python's standard Decimal arbitrary-precision arithmetic and a nearest
encoding search are used (no Eunomia conversion or real transcendental).
Run with two different PREC values to check the oracle's rounding stability.
"""
from bisect import bisect_left
from decimal import Decimal, localcontext
import sys

FORMATS = [
    ("F4", 3, 0, False),
    ("Bf4", 2, 1, False),
    ("F8", 4, 3, False),
    ("Bf8", 5, 2, True),
]
PREC = int(sys.argv[1]) if len(sys.argv) > 1 else 200
MASK = (1 << 64) - 1


def digest(exponent_bits, mantissa_bits, ieee):
    count = 1 << (1 + exponent_bits + mantissa_bits)
    sign = count // 2
    top = (1 << exponent_bits) - 1
    bias = (1 << (exponent_bits - 1)) - 1
    top_code = top << mantissa_bits
    max_code = top_code - 1
    nan_code = 0xFF
    infinity = top_code if ieee else max_code

    def decode(code):
        negative = bool(code & sign)
        magnitude = code & (sign - 1)
        exponent = magnitude >> mantissa_bits
        mantissa = magnitude & ((1 << mantissa_bits) - 1)
        if exponent == top:
            if ieee and mantissa == 0:
                return Decimal("-Infinity" if negative else "Infinity")
            return Decimal("NaN")
        implicit = 0 if exponent == 0 else 1 << mantissa_bits
        shift = max(exponent, 1) - bias - mantissa_bits
        value = Decimal(implicit + mantissa) * (Decimal(2) ** shift)
        return value.copy_negate() if negative else value

    positives = [decode(code) for code in range(max_code + 1)]
    # A power of two just beyond the maximum finite value is the virtual
    # next encoding. At the midpoint IEEE overflow ties round to infinity.
    beyond = Decimal(2) ** (top - bias)
    overflow_midpoint = (positives[-1] + beyond) / 2
    encoded = [decode(i) for i in range(count)]
    powers = [
        x.exp() if x.is_finite() and abs(x) <= 700
        else Decimal("Infinity") if not x.is_nan() and x > 0
        else Decimal("NaN") if x.is_nan()
        else Decimal(0)
        for x in encoded
    ]

    def encode(a, x, p):
        if a.is_nan() or x.is_nan():
            return nan_code
        neg = sign if a.is_signed() else 0
        if x.is_infinite():
            if (a.is_zero() and x > 0) or (a.is_infinite() and x < 0):
                return nan_code
            return neg | (infinity if x > 0 else 0)
        if a.is_infinite():
            return neg | infinity
        if a.is_zero():
            return neg
        # A magnitude beyond exp(700) dominates all small-format input ranges.
        if p.is_infinite():
            return neg | infinity
        value = abs(a) * p
        if value >= overflow_midpoint:
            return neg | infinity
        i = bisect_left(positives, value)
        if i == 0:
            code = 0
        elif i == len(positives):
            code = max_code
        elif positives[i] == value:
            code = i
        else:
            low = value - positives[i - 1]
            high = positives[i] - value
            code = i - 1 if low < high or (low == high and (i - 1) % 2 == 0) else i
        return neg | code

    result = 0xCBF29CE484222325
    for value in encoded:
        for x, power in zip(encoded, powers):
            result ^= encode(value, x, power)
            result = (result * 0x100000001B3) & MASK
    return result


with localcontext() as ctx:
    ctx.prec = PREC
    for name, ebits, mbits, ieee in FORMATS:
        print(f"{name} {digest(ebits, mbits, ieee):016x}")
