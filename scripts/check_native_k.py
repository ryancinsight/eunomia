"""Check the rounded binary64 tables with mpmath (development only)."""
from pathlib import Path
import re

import mpmath as mp


def coefficients(order, low, high, degree):
    """DCT-I of the scaled K function on Chebyshev-Lobatto nodes."""
    angles = [mp.pi * k / degree for k in range(degree + 1)]
    samples = []
    for angle in angles:
        x = (high + low + (high - low) * mp.cos(angle)) / 2
        samples.append(mp.besselk(order, x) * mp.exp(x) * mp.sqrt(x))
    samples[0] /= 2
    samples[-1] /= 2
    for j in range(degree + 1):
        value = mp.fsum(v * mp.cos(j * a) for v, a in zip(samples, angles))
        yield float(value * (1 if j in (0, degree) else 2) / degree)


if __name__ == "__main__":
    mp.mp.dps = 65
    source = Path(__file__).resolve().parents[1] / "crates/eunomia/src/impls/bessel.rs"
    text = source.read_text()
    for n in (0, 1):
        for a, b, d in ((2, 6, 22), (6, 10, 20), (10, 18, 22)):
            name = f"K{n}_CHEB_{a}_{b}"
            body = re.search(rf"const {name}: .*? = \[(.*?)\];", text, re.S)[1]
            actual = [float(t) for t in body.split(",") if t.strip()]
            expected = list(coefficients(n, a, b, d))
            if actual != expected:
                raise ValueError(f"coefficient mismatch in {name}")
            print(name, len(actual))
