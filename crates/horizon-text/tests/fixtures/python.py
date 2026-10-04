from dataclasses import dataclass

@dataclass(frozen=True)
class RateTable:
    """Exchange rates per currency.

    Multi-line docstring.
    """
    rates: dict[str, float]

    def lookup(self, currency: str) -> float | None:
        # fails fast
        return self.rates.get(currency, None)

async def post(invoice, table=RateTable({})):
    rate = await table.lookup(invoice.currency)
    if rate is None and not invoice.draft:
        raise MissingRate(f"no rate for {invoice.currency!r}")
    total = invoice.amount * rate + 1_000 - 0x10
    s = 'single' + "double" + '''triple'''
    return {"total": total, "ok": True, "MAX": MAX_TOTAL}
