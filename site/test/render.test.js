import { describe, expect, it } from 'vitest';
import { renderReport } from '../render.js';

const report = {
  flag: 'ssr_first_screen',
  hypothesis: 'Rendering the first screen on the server lowers LCP',
  environment_label: 'production',
  generated_at: '2026-11-27T10:00:00Z',
  arms: [
    { variant: 'control', exposed: 120, page_views: 150, measured_views: 132, loss_rate: 0.12, lcp_p75: { low: 2300, p75: 2480, high: 2700 }, lcp_mean: 2210, lcp_mean_if_lost_were_zero: 1945, p75_diff_vs_control: null },
    { variant: 'ssr', exposed: 118, page_views: 149, measured_views: 140, loss_rate: 0.06, lcp_p75: null, lcp_mean: null, lcp_mean_if_lost_were_zero: null,
      p75_diff_vs_control: { low: -420, mid: -310, high: -150, method: 'visitor bootstrap, 2000 resamples' } },
  ],
  split: { state: 'checked', p_value: 0.89, mismatch: false },
  loss: { state: 'not_enough_data', need_per_arm: 50 },
  plan: { state: 'too_early', have_per_arm: 132, need_per_arm: 280, stop_at: '2026-11-29T09:00:00Z' },
};

describe('renderReport', () => {
  it('shows each arm with its p75 and interval', () => {
    const html = renderReport(report);
    expect(html).toContain('2,480 ms');
    expect(html).toContain('2,300–2,700');
    expect(html).toContain('ssr');
  });

  it('shows each variant against control with its interval', () => {
    const html = renderReport(report);
    expect(html).toContain('vs control');
    expect(html).toContain('−310 ms');
    expect(html).toContain('−420 to −150');
  });

  it('shows a dash for control and for a variant without an interval yet', () => {
    const arms = report.arms.map((a) => ({ ...a, p75_diff_vs_control: null }));
    expect(renderReport({ ...report, arms }).match(/<td class="diff">–<\/td>/g)).toHaveLength(2);
  });

  it('says plainly when it is too early to decide', () => {
    expect(renderReport(report)).toContain('Too early to decide: 132 of 280 measured views per arm');
  });

  it('shows the zero-fill comparison', () => {
    expect(renderReport(report)).toContain('1,945 ms');
  });

  it('labels anything outside production as a load test', () => {
    expect(renderReport(report)).not.toContain('Load test');
    expect(renderReport({ ...report, environment_label: 'loadtest' })).toContain('Load test');
  });

  it('escapes text from the plan', () => {
    expect(renderReport({ ...report, hypothesis: '<img src=x onerror=alert(1)>' })).not.toContain('<img');
  });
});
