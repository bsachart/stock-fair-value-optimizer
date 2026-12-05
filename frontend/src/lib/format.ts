export function formatMoneyM(millions: number | null, currency = 'USD'): string {
  if (millions === null || !Number.isFinite(millions)) return 'N/A';
  const sym = currencySymbol(currency);
  const abs = Math.abs(millions);
  if (abs >= 1_000_000) {
    const val = abs / 1_000_000;
    const sign = millions < 0 && val >= 0.005 ? '-' : '';
    return `${sign}${sym}${val.toFixed(2)}T`;
  }
  if (abs >= 1_000) {
    const val = abs / 1_000;
    const sign = millions < 0 && val >= 0.05 ? '-' : '';
    return `${sign}${sym}${val.toFixed(1)}B`;
  }
  const sign = millions < 0 && abs >= 0.5 ? '-' : '';
  return `${sign}${sym}${abs.toFixed(0)}M`;
}

export function formatPrice(price: number | null, currency = 'USD'): string {
  if (price === null || !Number.isFinite(price)) return 'N/A';
  const abs = Math.abs(price);
  const sign = price < 0 && abs >= 0.005 ? '-' : '';
  return `${sign}${currencySymbol(currency)}${abs.toFixed(2)}`;
}

export function formatPct(rate: number | null, digits = 1, signed = false): string {
  if (rate === null || !Number.isFinite(rate)) return 'N/A';
  const rawPct = rate * 100;
  const threshold = 0.5 * 10 ** -digits;
  const normalized = Math.abs(rawPct) < threshold ? 0 : rawPct;
  const prefix = signed && normalized > 0 ? '+' : '';
  return `${prefix}${normalized.toFixed(digits)}%`;
}

export function formatMultiple(mult: number | null): string {
  if (mult === null || !Number.isFinite(mult)) return 'N/A';
  const normalized = Math.abs(mult) < 0.05 ? 0 : mult;
  return `${normalized.toFixed(1)}x`;
}

const INT_FMT = new Intl.NumberFormat('en-US', { maximumFractionDigits: 0 });

export function formatTableNum(value: number | null): string {
  if (value === null || !Number.isFinite(value)) return 'N/A';
  const rounded = Math.abs(value) < 0.5 ? 0 : Math.round(value);
  return INT_FMT.format(rounded);
}

export function currencySymbol(currency: string): string {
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
