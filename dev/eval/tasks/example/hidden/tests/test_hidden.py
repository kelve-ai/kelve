import unittest

from price import show


class Hidden(unittest.TestCase):
    def test_pounds_have_two_decimals(self):
        self.assertEqual(show(3.5, "GBP"), "3.50 GBP")

    def test_yen_stay_whole(self):
        self.assertEqual(show(1200, "JPY"), "1200 JPY")
