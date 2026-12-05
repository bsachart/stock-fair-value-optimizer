export function fmtPrice(val: number | null | undefined, currency = "USD"): string {
  if (val == null || !Number.isFinite(val)) return "N/A";
  const prefix = currency === "USD" ? "$" : `${currency} `;
  return `${prefix}${val.toLocaleString("en-US", { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;
}

export function fmtPct(val: number | null | undefined, signed = false): string {
  if (val == null || !Number.isFinite(val)) return "N/A";
  const pct = val * 100;
  const sign = signed && pct > 0 ? "+" : "";
  return `${sign}${pct.toFixed(1)}%`;
}

export function fmtMultiple(val: number | null | undefined): string {
  if (val == null || !Number.isFinite(val)) return "N/A";
  return `${val.toFixed(1)}x`;
}

/** Format a value already normalized in millions (`$M`). */
export function fmtMillions(val: number | null | undefined): string {
  if (val == null || !Number.isFinite(val)) return "N/A";
  const abs = Math.abs(val);
  const sign = val < 0 ? "-" : "";
  if (abs >= 1_000_000) return `${sign}$${(abs / 1_000_000).toFixed(2)}T`;
  if (abs >= 1_000) return `${sign}$${(abs / 1_000).toFixed(1)}B`;
  return `${sign}$${abs.toFixed(0)}M`;
}

export function fmtSharesM(val: number | null | undefined): string {
  if (val == null || !Number.isFinite(val)) return "N/A";
  if (val >= 1_000) return `${(val / 1_000).toFixed(2)}B`;
  return `${val.toFixed(1)}M`;
}
