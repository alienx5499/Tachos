// Pure: report JSON in, HTML string out. No DOM access, so it is tested without a browser.

const esc = (s) => String(s).replace(/[&<>"']/g, (c) => `&#${c.charCodeAt(0)};`);
const ms = (v) => (v == null ? '–' : `${Math.round(v).toLocaleString('en-GB')} ms`);
const pct = (v) => (v == null ? '–' : `${(v * 100).toFixed(1)}%`);
const num = (v) => Math.round(v).toLocaleString('en-GB');
const signed = (v) => `${v > 0 ? '+' : v < 0 ? '−' : ''}${num(Math.abs(v))}`;
const sum = (xs) => xs.reduce((a, b) => a + b, 0);

// The rust pennant is the one mark of the guardrail and of an alert; nothing else uses it.
const PENNANT = '<svg viewBox="0 0 14 14" aria-hidden="true"><path d="M3 1.5v11" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/><path d="M3.8 2.2h8.2l-2.6 2.6 2.6 2.6H3.8z" fill="currentColor"/></svg>';
const TICK = '<svg viewBox="0 0 14 14" aria-hidden="true"><path d="M2.5 7.5l3 3 6-6.5" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/></svg>';
const CLOCK = '<svg viewBox="0 0 14 14" aria-hidden="true"><circle cx="7" cy="7.5" r="5" fill="none" stroke="currentColor" stroke-width="1.5"/><path d="M7 5v2.7l1.8 1.1M5.5 1.5h3" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/></svg>';

function planLine(plan) {
  if (plan.state === 'ready') return 'Planned sample reached: the result may be read.';
  if (plan.state === 'stopped_short') return `Stopped at the planned date with ${plan.have_per_arm} of ${plan.need_per_arm} measured views per arm: an interval, not a winner.`;
  return `Too early to decide: ${plan.have_per_arm} of ${plan.need_per_arm} measured views per arm. Stops ${esc(new Date(plan.stop_at).toUTCString())}.`;
}

function arms(report) {
  const control = report.arms.find((a) => !a.p75_diff_vs_control) ?? report.arms[0];
  const variants = report.arms.filter((a) => a !== control);
  return { control, variants };
}

function headline(report) {
  const { control, variants } = arms(report);
  const v = variants.find((a) => a.p75_diff_vs_control);
  if (!v) return { text: 'Not enough measured page loads to compare the arms yet', readout: '' };
  const d = v.p75_diff_vs_control;
  const clear = d.low > 0 || d.high < 0;
  const text = clear
    ? `<span class="arm">${esc(v.variant)}</span> loads ${d.mid > 0 ? 'slower' : 'faster'} than ${esc(control.variant)} by ${num(Math.abs(d.mid))} ms at p75`
    : `No clear difference between <span class="arm">${esc(v.variant)}</span> and ${esc(control.variant)} yet`;
  const readout = `<b>${signed(d.mid)} ms</b> · 95% interval ${signed(d.low)} to ${signed(d.high)} ms · resampled by visitor`;
  return { text, readout };
}

function status(report) {
  const plan = report.plan;
  const sample = plan.state === 'ready'
    ? `<span>${TICK}Planned sample reached</span>`
    : plan.state === 'stopped_short'
      ? `<span>${CLOCK}Stopped short of the planned sample</span>`
      : `<span>${CLOCK}Collecting, ${num(plan.have_per_arm)} of ${num(plan.need_per_arm)} per arm</span>`;
  const health = !report.health ? ''
    : report.health.status === 'unhealthy'
      ? `<span class="alert">${PENNANT}Marked Unhealthy in Flagsmith</span>`
      : `<span>${TICK}Healthy in Flagsmith</span>`;
  return `<p class="status">${sample}${health}</p>`;
}

function facts(report) {
  const a = report.arms;
  const need = report.plan.need_per_arm;
  const meter = need ? (m) => `<span class="meter" aria-hidden="true"><span style="width:${Math.min(100, (m / need) * 100).toFixed(1)}%"></span></span>` : () => '';
  const row = (label, value, note = '', extra = '') => `<div><dt>${label}</dt><dd>${value}${note ? `<small>${note}</small>` : ''}${extra}</dd></div>`;
  return `<dl class="facts">
    ${row('Visitors enrolled', num(sum(a.map((x) => x.exposed))), a.map((x) => `${esc(x.variant)} ${num(x.exposed)}`).join(' · '))}
    ${row('Measured page loads', num(sum(a.map((x) => x.measured_views))), `of ${num(sum(a.map((x) => x.page_views)))} page views`)}
    ${a.map((x) => row(`Measured, ${esc(x.variant)}`, num(x.measured_views), need ? `of ${num(need)} planned` : '', meter(x.measured_views))).join('')}
  </dl>`;
}

// Two lanes on one millisecond axis: each arm's p75 and its interval, with the guardrail pennant.
export function lanes(report) {
  const { control, variants } = arms(report);
  const rows = [control, ...variants].filter((a) => a.lcp_p75);
  if (!rows.length) return '';
  const guard = report.guardrail_p75_regression_ms != null && control.lcp_p75
    ? control.lcp_p75.p75 + report.guardrail_p75_regression_ms : null;
  const vals = rows.flatMap((a) => [a.lcp_p75.low, a.lcp_p75.high]).concat(guard != null ? [guard] : []);
  const lo = Math.min(...vals), hi = Math.max(...vals);
  const pad = (hi - lo) * 0.15 || 100;
  const [min, max] = [lo - pad, hi + pad];
  const W = 960, L = 120, R = 32, rowH = 64, top = 44;
  const H = top + rows.length * rowH + 28;
  const x = (v) => L + ((v - min) / (max - min)) * (W - L - R);
  const ticks = niceTicks(min, max, 6);
  const grid = ticks.map((t) => `<line class="grid" x1="${x(t)}" x2="${x(t)}" y1="${top - 8}" y2="${H - 28}"/><text class="axis-label" x="${x(t)}" y="${H - 8}" text-anchor="middle">${num(t)} ms</text>`).join('');
  const guardMark = guard != null
    ? `<line class="guard" x1="${x(guard)}" x2="${x(guard)}" y1="${top - 22}" y2="${H - 28}"/>
       <path class="pennant" d="M${x(guard)} ${top - 34}h14l-4.5 4.5 4.5 4.5h-14z"/>
       <text class="guard-label" x="${x(guard) - 6}" y="${top - 25}" text-anchor="end">guardrail ${signed(report.guardrail_p75_regression_ms)} ms</text>`
    : '';
  const marks = rows.map((a, i) => {
    const y = top + i * rowH + rowH / 2;
    const p = a.lcp_p75;
    const cls = a === control ? '' : ' variant';
    return `<g><title>${esc(a.variant)}: p75 ${num(p.p75)} ms (${num(p.low)} to ${num(p.high)})</title>
      <text class="arm-label" x="0" y="${y + 5}">${esc(a.variant)}</text>
      <line class="lane" x1="${L}" x2="${W - R}" y1="${y}" y2="${y}"/>
      <line class="ci${cls}" x1="${x(p.low)}" x2="${x(p.high)}" y1="${y}" y2="${y}"/>
      <circle class="tick${cls}" cx="${x(p.p75)}" cy="${y}" r="7"/>
      <text class="value" x="${x(p.p75)}" y="${y - 16}" text-anchor="middle">${num(p.p75)} ms</text></g>`;
  }).join('');
  const label = rows.map((a) => `${a.variant} ${num(a.lcp_p75.p75)} ms`).join(', ');
  return `<figure class="lanes" style="margin:0">
    <svg viewBox="0 0 ${W} ${H}" role="img" aria-label="p75 page load: ${esc(label)}${guard != null ? `; guardrail at ${num(guard)} ms` : ''}">${grid}${guardMark}${marks}</svg>
  </figure>`;
}

function niceTicks(min, max, count) {
  const step0 = (max - min) / count;
  const mag = 10 ** Math.floor(Math.log10(step0));
  const step = [1, 2, 2.5, 5, 10].map((m) => m * mag).find((s) => s >= step0);
  const out = [];
  for (let t = Math.ceil(min / step) * step; t <= max; t += step) out.push(Math.round(t));
  return out;
}

function checkItem(name, check, badKey, why) {
  const icon = check.state !== 'checked' ? CLOCK : check[badKey] ? PENNANT : TICK;
  const cls = check.state === 'checked' && check[badKey] ? 'no' : 'ok';
  const verdict = check.state !== 'checked' ? 'waiting for more data' : `${check[badKey] ? 'problem' : 'fine'} (p = ${check.p_value.toPrecision(2)})`;
  return `<li class="${cls}">${icon}<span>${name}: ${verdict}<span class="why">${why}</span></span></li>`;
}

// Variant p75 minus control p75, with the interval from resampling visitors.
function diffCell(d) {
  if (!d) return '<td class="diff">–</td>';
  return `<td class="diff"><strong>${signed(d.mid)} ms</strong><small>${signed(d.low)} to ${signed(d.high)}</small></td>`;
}

function armRow(arm) {
  const p = arm.lcp_p75;
  return `<tr>
    <th scope="row">${esc(arm.variant)}</th>
    <td>${num(arm.exposed)}</td>
    <td>${num(arm.measured_views)} / ${num(arm.page_views)}</td>
    <td>${pct(arm.loss_rate)}</td>
    <td><strong>${ms(p?.p75)}</strong>${p ? `<small>${num(p.low)}–${num(p.high)}</small>` : ''}</td>
    <td>${ms(arm.lcp_mean)}</td>
    <td>${ms(arm.lcp_mean_if_lost_were_zero)}</td>
    ${diffCell(arm.p75_diff_vs_control)}
  </tr>`;
}

export function renderReport(report) {
  const banner = report.environment_label === 'production'
    ? ''
    : `<p class="banner">Load test: environment "${esc(report.environment_label)}", generated traffic, not real visitors</p>`;
  const h = headline(report);
  return `${banner}
  <section class="result">
    <div>
      <p class="context">Flag <code>${esc(report.flag)}</code> · environment ${esc(report.environment_label)}</p>
      <h1 class="headline">${h.text}</h1>
      ${h.readout ? `<p class="readout">${h.readout}</p>` : ''}
      ${status(report)}
      <p class="hypothesis">Hypothesis: ${esc(report.hypothesis)}. ${planLine(report.plan)}</p>
    </div>
    ${facts(report)}
  </section>
  <h2>p75 page load by arm</h2>
  <p class="section-note">Each lane shows one arm's 75th percentile Largest Contentful Paint and its 95% interval. The pennant marks the guardrail: control plus the slowdown the plan allows.</p>
  ${lanes(report)}
  <h2>Timing sheet</h2>
  <div class="sheet-wrap"><table>
    <thead><tr><th scope="col">Arm</th><th scope="col">Exposed</th><th scope="col">Measured views</th><th scope="col">Lost</th>
      <th scope="col">p75 LCP (95% interval)</th><th scope="col">Mean LCP</th><th scope="col">Mean if lost = 0 ms</th>
      <th scope="col">p75 vs control (95% interval)</th></tr></thead>
    <tbody>${report.arms.map(armRow).join('')}</tbody>
  </table></div>
  <h2>Checks</h2>
  <ul class="checks">
    ${checkItem('Split across arms', report.split, 'mismatch', 'Visitors should land in each arm at the planned rate. A skew means the assignment is broken')}
    ${checkItem('Measurement loss', report.loss, 'imbalanced', 'Page views that send no LCP should be lost at the same rate in every arm')}
  </ul>
  <p class="meta">Updated ${esc(new Date(report.generated_at).toUTCString())}, refreshed every minute</p>`;
}
