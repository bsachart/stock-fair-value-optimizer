export function formatMoneyM(millions: number | null, currency = 'USD'): string {
  if (millions === null || !Number.isFinite(millions)) return 'N/A';
  const sign = millions < 0 ? '-' : '';
  const abs = Math.abs(millions);
  const sym = currencySymbol(currency);
  if (abs >= 1_000_000) return `${sign}${sym}${(abs / 1_000_000).toFixed(2)}T`;
  if (abs >= 1_000) return `${sign}${sym}${(abs / 1_000).toFixed(1)}B`;
  return `${sign}${sym}${abs.toFixed(0)}M`;
}

export function formatPrice(price: number | null, currency = 'USD'): string {
  if (price === null || !Number.isFinite(price)) return 'N/A';
  const sign = price < 0 ? '-' : '';
  return `${sign}${currencySymbol(currency)}${Math.abs(price).toFixed(2)}`;
}

export function formatPct(rate: number | null, digits = 1, signed = false): string {
  if (rate === null || !Number.isFinite(rate)) return 'N/A';
  const pct = rate * 100;
  const prefix = signed && pct > 0 ? '+' : '';
  return `${prefix}${pct.toFixed(digits)}%`;
}

export function formatMultiple(mult: number | null): string {
  if (mult === null || !Number.isFinite(mult)) return 'N/A';
  return `${mult.toFixed(1)}x`;
}

function currencySymbol(currency: string): string {
  switch (currency.toUpperCase()) {
    case 'USD':
      return '$';
    case 'EUR':
      return '€';
    case 'GBP':
      return '£';
    default:
      return `${currency} `;
  }
}
