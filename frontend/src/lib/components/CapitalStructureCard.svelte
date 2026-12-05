<script lang="ts">
  import { formatMoneyM, formatMultiple, formatPct } from '../format';
  import type { CompanySnapshot } from '../types/CompanySnapshot';
  import type { Valuation } from '../types/Valuation';

  interface Props {
    snapshot: CompanySnapshot;
    valuation: Valuation;
    embedded?: boolean;
  }

  let { snapshot, valuation, embedded = false }: Props = $props();

  const cur = $derived(snapshot.currency);
  const marketCapM = $derived(snapshot.market_cap_m);
  const fairEquityM = $derived(valuation.fair_equity_value);
  const cashM = $derived(snapshot.cash_m);
  const debtM = $derived(snapshot.total_debt_m);
  const netCashM = $derived(snapshot.net_cash_m);
  const netDebtM = $derived(netCashM !== null ? -netCashM : null);
  const currentEv = $derived(snapshot.enterprise_value_m);
  const fairEv = $derived(netDebtM !== null ? fairEquityM + netDebtM : null);

  const scaleMax = $derived(
    Math.max(
      1,
      Math.abs(marketCapM),
      Math.abs(fairEquityM),
      Math.abs(currentEv ?? 0),
      Math.abs(fairEv ?? 0),
      Math.abs(debtM ?? 0),
      Math.abs(cashM ?? 0)
    )
  );
  const barWidth = (v: number | null) =>
    v === null || !Number.isFinite(v) ? 0 : Math.min(100, (Math.abs(v) / scaleMax) * 100);

  const evSales = $derived(
    currentEv !== null && currentEv > 0 && snapshot.current_sales_m > 0
      ? currentEv / snapshot.current_sales_m
      : null
  );
  const trailingFcf = $derived(snapshot.latest_fcf_m);
  const evFcf = $derived(
    currentEv !== null && currentEv > 0 && trailingFcf !== null && trailingFcf > 0
      ? currentEv / trailingFcf
      : null
  );
  const debtToMcap = $derived(
    debtM !== null && marketCapM > 0 ? debtM / marketCapM : null
  );
</script>

<div class={embedded ? 'ev-panel' : 'card ev-card'}>
  <div class="card-head">
    <div>
      <h3>Enterprise Value &amp; Debt</h3>
      <span class="sub">
        EV = Market Cap + Debt &minus; Cash{#if snapshot.balance_sheet_date} &middot; as of {snapshot.balance_sheet_date}{/if}
      </span>
    </div>
    <span class="ev-meta">EV <strong>{formatMoneyM(currentEv, cur)}</strong></span>
  </div>

  <div class="ev-grid">
    <div class="bars">
    <div class="bar-row">
      <div class="bar-meta">
        <span>Market Cap (Current Equity)</span>
        <strong>{formatMoneyM(marketCapM, cur)}</strong>
      </div>
      <div class="track"><div class="fill fill-mcap" style="width: {barWidth(marketCapM)}%"></div></div>
    </div>

    <div class="bar-row">
      <div class="bar-meta">
        <span>+ Total Debt</span>
        <strong class={debtM !== null && debtM > 0 ? 'neg-txt' : ''}>{formatMoneyM(debtM, cur)}</strong>
      </div>
      <div class="track"><div class="fill fill-debt" style="width: {barWidth(debtM)}%"></div></div>
    </div>

    <div class="bar-row">
      <div class="bar-meta">
        <span>&minus; Cash &amp; Short-Term Investments</span>
        <strong class={cashM !== null && cashM > 0 ? 'pos-txt' : ''}>{formatMoneyM(cashM, cur)}</strong>
      </div>
      <div class="track"><div class="fill fill-cash" style="width: {barWidth(cashM)}%"></div></div>
    </div>

    <div class="bar-row highlight">
      <div class="bar-meta">
        <span>Current Enterprise Value</span>
        <strong class={currentEv !== null && currentEv < 0 ? 'neg-txt' : ''}>
          {formatMoneyM(currentEv, cur)}
        </strong>
      </div>
      <div class="track">
        <div
          class={`fill ${currentEv !== null && currentEv < 0 ? 'fill-debt' : 'fill-ev'}`}
          style="width: {barWidth(currentEv)}%"
        ></div>
      </div>
    </div>

    <div class="bar-row">
      <div class="bar-meta">
        <span>Modeled Fair Equity Value</span>
        <strong class={fairEquityM < 0 ? 'neg-txt' : ''}>{formatMoneyM(fairEquityM, cur)}</strong>
      </div>
      <div class="track">
        <div
          class={`fill ${fairEquityM < 0 ? 'fill-debt' : 'fill-fair'}`}
          style="width: {barWidth(fairEquityM)}%"
        ></div>
      </div>
    </div>

    <div class="bar-row">
      <div class="bar-meta">
        <span>Implied Fair EV (Fair Equity + Net Debt)</span>
        <strong
          class={fairEv !== null && currentEv !== null
            ? fairEv >= currentEv
              ? 'pos-txt'
              : 'neg-txt'
            : ''}
        >
          {formatMoneyM(fairEv, cur)}
        </strong>
      </div>
      <div class="track">
        <div
          class={`fill ${fairEv !== null && fairEv < 0 ? 'fill-debt' : 'fill-fair'}`}
          style="width: {barWidth(fairEv)}%"
        ></div>
      </div>
    </div>
  </div>

    <div class="ratios">
      <div class="ratio">
        <span>EV / Sales</span>
        <strong>{formatMultiple(evSales)}</strong>
      </div>
      <div class="ratio">
        <span>EV / FCF</span>
        <strong>{formatMultiple(evFcf)}</strong>
      </div>
      <div class="ratio">
        <span>{netCashM !== null && netCashM > 0 ? 'Net Cash' : 'Net Debt'}</span>
        <strong
          class={netCashM === null || Math.abs(netCashM) < 0.5
            ? ''
            : netCashM > 0
              ? 'pos-txt'
              : 'neg-txt'}
        >
          {netCashM === null
            ? 'N/A'
            : netCashM > 0
              ? formatMoneyM(netCashM, cur)
              : formatMoneyM(-netCashM, cur)}
        </strong>
      </div>
      <div class="ratio">
        <span>Debt / Mkt Cap</span>
        <strong>{formatPct(debtToMcap, 1)}</strong>
      </div>
    </div>
  </div>
</div>

<style>
  .ev-card, .ev-panel { display: flex; flex-direction: column; gap: 0.9rem; }
  .ev-meta {
    font-size: 0.86rem;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
  .ev-meta strong { color: var(--text); }
  .ev-grid {
    display: grid;
    grid-template-columns: minmax(0, 1.6fr) minmax(240px, 1fr);
    gap: 1.5rem;
    align-items: start;
  }
  .bars { display: flex; flex-direction: column; gap: 0.65rem; }
  .bar-row { display: flex; flex-direction: column; gap: 0.22rem; }
  .bar-row.highlight { padding-top: 0.5rem; border-top: 1px solid var(--border); }
  .bar-meta {
    display: flex;
    justify-content: space-between;
    font-size: 0.83rem;
    color: var(--muted);
    font-variant-numeric: tabular-nums;
  }
  .bar-meta strong { color: var(--text); }
  .bar-meta strong.neg-txt, .ratio strong.neg-txt { color: var(--neg); }
  .bar-meta strong.pos-txt, .ratio strong.pos-txt { color: var(--pos); }
  .track { height: 7px; border-radius: 999px; background: var(--surface-2); overflow: hidden; }
  .fill { height: 100%; border-radius: 999px; transition: width 160ms ease-out; }
  .fill-mcap { background: #64748b; }
  .fill-debt { background: #fb7185; }
  .fill-cash { background: #34d399; }
  .fill-ev { background: #818cf8; }
  .fill-fair { background: #38bdf8; }
  .ratios {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 0.75rem;
  }
  .ratio {
    display: flex;
    flex-direction: column;
    gap: 0.2rem;
    padding: 0.75rem 0.85rem;
    border-radius: 10px;
    background: var(--surface-2);
    border: 1px solid var(--border);
  }
  .ratio span { font-size: 0.72rem; text-transform: uppercase; letter-spacing: 0.04em; color: var(--muted); }
  .ratio strong { font-size: 1.05rem; font-variant-numeric: tabular-nums; }
  @media (max-width: 820px) {
    .ev-grid { grid-template-columns: 1fr; }
  }
</style>
