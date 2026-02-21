# config.py
from dataclasses import dataclass
from datetime import date, timedelta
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
@dataclass(frozen=True)
class Config:
    tickers: list[str]
    output_dir: str
    identity: str
    lookback_days: int
    market_open_hour_utc: int = 14  # 14:30 UTC = 9:30 AM ET
    market_close_hour_utc: int = 21  # 21:00 UTC = 4:00 PM ET

    def start_date(self, clock: Clock = SYSTEM_CLOCK) -> date:
        return clock.today() - timedelta(days=self.lookback_days)
