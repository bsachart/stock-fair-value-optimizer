"""
Builds the LLM prompt from a press release and filing metadata.
"""

_SYSTEM_PROMPT = """\
You are a quantitative analyst. You will be given an earnings press release.
Predict the stock's short-term price returns after the release.

Respond with a JSON object with exactly two fields:
  "t1d_return": predicted return on the first trading day (decimal, e.g. 0.05 for +5%)
  "t7d_return": predicted return over 7 calendar days (decimal, e.g. -0.03 for -3%)

Do not include any text outside the JSON object.\
"""


def build_messages(ticker: str, press_release_text: str) -> list[dict]:
    return [
        {"role": "system", "content": _SYSTEM_PROMPT},
        {"role": "user", "content": f"Ticker: {ticker}\n\n{press_release_text.strip()}"},
    ]
