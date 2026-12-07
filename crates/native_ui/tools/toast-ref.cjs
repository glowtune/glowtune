// Web reference for the native pop-up (side-by-side check): the OSD page's
// own CSS, frozen at moments of its animation, screenshotted by headless Edge.
//
//   node crates/native_ui/tools/toast-ref.cjs <out dir> [case] [square art.jpg]
//   SCALE=1.5 node ...   (display scaling; writes to <out>/web1.5)
//
// Then draw the same cases natively and compare:
//   cargo run -p native_ui --example toast_png -- <out>/native[1.5] [scale] [art.jpg]
//   cargo run -p native_ui --example toast_cmp -- <out>/web <out>/native <out>/sheet.png
// The 0.5.x check: 114 frames at 100 %, mean diff 0.7/255; 125/150 %: 1-3.5/255.
const fs = require('fs'), path = require('path'), { execFileSync } = require('child_process');
const repo = path.resolve(__dirname, '../../..');
const url = (p) => 'file:///' + p.split(path.sep).join('/');
const OUT = path.resolve(process.argv[2] || 'toast-check');
const only = process.argv[3] && process.argv[3] !== '*' ? process.argv[3] : null;
const ART = process.argv[4] ? path.resolve(process.argv[4]) : null;
const SCALE = process.env.SCALE || '1';
const NM = url(path.join(repo, 'app/node_modules/@fontsource-variable'));
const EDGE = 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe';
const page = fs.readFileSync(path.join(repo, 'app/src/routes/osd/+page.svelte'), 'utf8');
const css = page.slice(page.indexOf('<style>') + 7, page.indexOf('</style>')).replace(/:global\(([^)]*)\)/g, '$1');
const ICONS = eval('(' + page.match(/const ICONS[^=]*=\s*(\{[\s\S]*?\});/)[1] + ')');
// FONT_STACKS in app/src/lib/theme.svelte.ts
const STACKS = {
  'Instrument Sans': '"Instrument Sans Variable", system-ui, sans-serif',
  'Segoe UI': '"Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif',
  Georgia: 'Georgia, "Times New Roman", serif',
};
const media = ['play', 'pause', 'next', 'previous'];
// Keep in step with examples/toast_png.rs.
const cases = [
  ['volume', 'volume', 'Volume 45%', 0.45, 'Instrument Sans'],
  ['lyrics', 'lyrics', 'Desktop lyrics on', null, 'Instrument Sans'],
  ['long', 'preset', 'Save a preset in the scene menu first, then try again', null, 'Instrument Sans'],
  ['accents', 'play', 'Señorita · Dž Ōhashi — Łódź', null, 'Instrument Sans'],
  ['gurmukhi', 'play', 'ਤੇਰੇ ਬਿਨਾ ਦਿਲ ਨਹੀਂ', null, 'Instrument Sans'],
  ['segoe', 'sleep', 'Sleep in 30 min', null, 'Segoe UI'],
  ['georgia', 'timing', 'Lyrics 0.2 s earlier', null, 'Georgia'],
];
if (ART) cases.push(['art', 'play', 'Tere Bina', null, 'Instrument Sans', url(ART)]);
for (const i of ['pause', 'next', 'previous', 'player', 'scene', 'card', 'volume', 'lyrics', 'preset', 'sleep', 'timing'])
  cases.push(['icon-' + i, i, i, null, 'Instrument Sans']);
const moments = [['pop000', 'pop', 0], ['pop060', 'pop', 60], ['pop130', 'pop', 130], ['pop260', 'pop', 260], ['out150', 'out', 150], ['out300', 'out', 300]];

const webDir = path.join(OUT, SCALE === '1' ? 'web' : 'web' + SCALE);
fs.mkdirSync(path.join(OUT, 'html'), { recursive: true });
fs.mkdirSync(webDir, { recursive: true });
for (const [name, icon, text, level, font, art] of cases) {
  if (only && name !== only) continue;
  for (const [m, kind, ms] of moments) {
    const stroke = !media.includes(icon) ? ' class="stroke"' : '';
    const bar = level === null ? '' : `<span class="bar"><span style="width:${Math.round(level * 100)}%"></span></span>`;
    const badge = art
      ? `<span class="badge art"><img src="${art}" alt=""><span class="mini"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="${ICONS[icon]}"/></svg></span></span>`
      : `<span class="badge"><svg viewBox="0 0 24 24" aria-hidden="true"${stroke}><path d="${ICONS[icon] ?? ICONS.play}"/></svg></span>`;
    const html = `<!doctype html><meta charset="utf-8">
<link rel="stylesheet" href="${NM}/instrument-sans/standard.css">
<link rel="stylesheet" href="${NM}/bricolage-grotesque/standard.css">
<style>
:root{--c1:#c9a7ff;--c2:#7fd6ff;--font-ui:${STACKS[font]};font-family:var(--font-ui);color:#f2eff7;-webkit-font-smoothing:antialiased;text-rendering:optimizeLegibility}
html,body{margin:0;height:100%;overflow:hidden}
*{box-sizing:border-box}
${css}
html,body{background:#05040a !important}
.pill{animation-play-state:paused !important;animation-delay:-${ms}ms !important}
</style>
<main><div class="pill${kind === 'out' ? ' leaving' : ''}">${badge}<span class="body"><span class="text">${text}</span>${bar}</span></div></main>`;
    const f = path.join(OUT, 'html', `${name}-${m}.html`);
    fs.writeFileSync(f, html);
    // Grayscale text like WebView2's transparent windows; own throwaway profile.
    execFileSync(EDGE, ['--headless=new', '--disable-lcd-text', '--force-device-scale-factor=' + SCALE, '--hide-scrollbars',
      `--user-data-dir=${path.join(OUT, 'edge-profile')}`, '--window-size=360,84',
      `--screenshot=${path.join(webDir, `${name}-${m}.png`)}`, url(f)], { stdio: 'ignore' });
  }
  console.log('done', name);
}
