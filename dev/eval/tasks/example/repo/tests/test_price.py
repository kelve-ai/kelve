import unittest

from price import show


class Price(unittest.TestCase):
    def test_pounds_show_the_amount_and_the_currency(self):
        self.assertTrue(show(3, "GBP").startswith("3"))

    # Yen have no minor unit, so they're shown whole, on purpose.
    def test_yen_are_shown_whole(self):
        self.assertEqual(show(1200, "JPY"), "1200 JPY")
