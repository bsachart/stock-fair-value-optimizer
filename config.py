# config.py
from dataclasses import dataclass
from datetime import date, time, timedelta
from typing import Protocol


class Clock(Protocol):
    def today(self) -> date: ...


class _SystemClock:
    __slots__ = ()

    def today(self) -> date:
        return date.today()


# Explicit singleton—clear intent, no magic
SYSTEM_CLOCK: Clock = _SystemClock()


@dataclass(frozen=True)
class Config:
    tickers: list[str]
    output_dir: str
    identity: str
    lookback_days: int
    # Earnings are released pre-market or post-market, never during.
    # SEC acceptance lags the release, so we split at market midday.
    market_midday_utc: time = time(18, 0)  # 1:00 PM ET

    def start_date(self, clock: Clock = SYSTEM_CLOCK) -> date:
        return clock.today() - timedelta(days=self.lookback_days)
