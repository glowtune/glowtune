// Web reference for the native scene wall: the stage page's own CSS, its
// animations frozen at a moment, screenshotted by headless Edge.
//
//   node crates/native_ui/tools/scene-ref.cjs <out dir> <art.jpg> [width height]
//   cargo run -p native_ui --example scene_png -- <out>/native <art.jpg> [width height scale]
//   cargo run -p native_ui --example toast_cmp -- <out>/web <out>/native <out>/sheet.png
const fs = require('fs'), path = require('path'), { execFileSync } = require('child_process');
const repo = path.resolve(__dirname, '../../..');
const url = (p) => 'file:///' + p.split(path.sep).join('/');
const OUT = path.resolve(process.argv[2] || 'scene-check');
const ART = url(path.resolve(process.argv[3]));
const W = process.argv[4] || '1600', H = process.argv[5] || '900';
const EDGE = 'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe';
const page = fs.readFileSync(path.join(repo, 'app/src/routes/stage/+page.svelte'), 'utf8');
const css = page.slice(page.indexOf('<style>') + 7, page.indexOf('</style>')).replace(/:global\(([^)]*)\)/g, '$1');
// Keep in step with examples/scene_png.rs.
const cases = [
  ['art-t0', 'art', 0],
  ['art-t20', 'art', 20],
  ['art-t45', 'art', 45],
  ['cover', 'cover', 0],
];
fs.mkdirSync(path.join(OUT, 'html'), { recursive: true });
fs.mkdirSync(path.join(OUT, 'web'), { recursive: true });
for (const [name, kind, t] of cases) {
  const wall = kind === 'cover'
    ? `<div class="wall watery"><img class="plain-cover" src="${ART}" alt=""><div class="drift"></div><div class="swirl"></div><div class="field f1"></div><div class="field f2"></div><div class="veil"></div></div>`
    : `<div class="wall"><div class="drift"><img class="wash" src="${ART}" alt=""></div><div class="swirl">${[1, 2, 3, 4].map((k) => `<img class="blob b${k}" src="${ART}" alt="">`).join('')}</div><div class="field f1"></div><div class="field f2"></div><div class="veil"></div></div>`;
  const html = `<!doctype html><meta charset="utf-8"><style>
html,body{margin:0;height:100%;overflow:hidden}
*{box-sizing:border-box}
${css}
.drift,.blob,.field{animation-play-state:paused !important;animation-delay:-${t}s !important}
</style>
<main class="scene" style="--c1:#c9a7ff;--c2:#7fd6ff;--c3:#ff9fc8">${wall}</main>`;
  const f = path.join(OUT, 'html', `${name}.html`);
  fs.writeFileSync(f, html);
  execFileSync(EDGE, ['--headless=new', '--hide-scrollbars', '--force-device-scale-factor=1',
    `--user-data-dir=${path.join(OUT, 'edge-profile')}`, `--window-size=${W},${H}`,
    '--virtual-time-budget=2000',
    `--screenshot=${path.join(OUT, 'web', `${name}.png`)}`, url(f)], { stdio: 'ignore' });
  console.log('done', name);
}
