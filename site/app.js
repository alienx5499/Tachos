import { renderReport } from './render.js';

const root = document.getElementById('report');

async function refresh() {
  try {
    const res = await fetch('results', { cache: 'no-store' });
    root.innerHTML = res.ok ? renderReport(await res.json()) : '<p>Collecting the first numbers…</p>';
  } catch {
    root.innerHTML = '<p>The guard is not reachable right now.</p>';
  }
}

refresh();
setInterval(refresh, 60_000);
