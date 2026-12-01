"""Local print quotation from a bundled, illustrative price list."""

import json
from pathlib import Path
from typing import TypedDict

from mcp.server.fastmcp import FastMCP


class Quote(TypedDict):
    stock: str
    quantity: int
    total_cents: int
    currency: str


rates = json.loads((Path(__file__).parent / "data" / "rates.json").read_text(encoding="utf-8"))
mcp = FastMCP("Print quotation", log_level="ERROR")


@mcp.tool()
def quote_print(stock: str, quantity: str) -> Quote:
    """Quote 1..10000 copies using the chosen stock's setup and per-copy prices."""
    count = int(quantity)
    if not 1 <= count <= 10000 or stock not in rates["stocks"]:
        raise ValueError("Choose a listed stock and a quantity from 1 to 10000")
    price = rates["stocks"][stock]
    return {
        "stock": stock,
        "quantity": count,
        "total_cents": price["setup_cents"] + count * price["unit_cents"],
        "currency": rates["currency"],
    }


if __name__ == "__main__":
    mcp.run(transport="stdio")
