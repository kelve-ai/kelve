"""Prices as people see them: the amount, then the currency."""


def show(amount: float, currency: str) -> str:
    return f"{round(amount)} {currency}"
