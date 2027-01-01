"""Rounding checks for the incomplete beta and gamma reference generator."""

import math
import unittest

import mpmath as mp

from scripts.generate_incomplete_gamma_beta import DIGITS, beta_inverse_reference, split

LEAST = math.ulp(0.0)


class SubnormalReferenceTests(unittest.TestCase):
    def test_beta_one_two_above_midpoint(self):
        # I_x(1, 2) = 2x - x^2. At t/2 it is just below t. For these
        # tiny odd multiples the root rounds up, even when the tie rounds down.
        with mp.workdps(DIGITS):
            for n in (1, 3, 5, 7):
                with self.subTest(n=n):
                    root = beta_inverse_reference(1.0, 2.0, n * LEAST, False)
                    self.assertEqual(split(root), ((n + 1) // 2 * LEAST, 0.0))

    def test_beta_one_two_upper_tail(self):
        with mp.workdps(DIGITS):
            root = beta_inverse_reference(1.0, 2.0, LEAST, True)
            self.assertEqual(split(root), (1.0, -math.ldexp(1.0, -537)))

    def test_both_sides_of_a_subnormal_midpoint(self):
        with mp.workdps(DIGITS):
            step = mp.mpf(LEAST)
            offset = mp.ldexp(step, -100)
            for sign in (-1, 1):
                for n in (0, 1, 2, 2**52 - 1):
                    mid = (n + mp.mpf('0.5')) * step
                    for delta, rounded in ((-offset, n), (0, n + n % 2), (offset, n + 1)):
                        with self.subTest(sign=sign, n=n, delta=delta):
                            self.assertEqual(split(sign * (mid + delta))[0], sign * rounded * LEAST)

    def test_subnormal_low_part_keeps_the_side_of_the_midpoint(self):
        with mp.workdps(400):
            step = mp.mpf(LEAST)
            value = 1 + step / 2 + mp.ldexp(step, -200)
            negative = -value
        with mp.workdps(DIGITS):
            self.assertEqual(split(value), (1.0, LEAST))
            self.assertEqual(split(negative), (-1.0, -LEAST))
