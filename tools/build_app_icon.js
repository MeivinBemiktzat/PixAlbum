// Renders the app icon from the Phosphor "images-square" glyph. usage: node build_app_icon.js <phosphor assets dir> <out dir>
const { chromium } = require('playwright'), fs = require('fs');
(async () => {
  const [, , A, out] = process.argv, g = fs.readFileSync(`${A}/fill/images-square-fill.svg`, 'utf8').replace('fill="currentColor"', 'fill="url(#g)"');
  const b = await chromium.launch(), p = await b.newPage();
  for (const s of [16, 20, 24, 32, 40, 48, 64, 128, 256]) {
    await p.setViewportSize({ width: s, height: s });
    const m = s < 33 ? 0.02 : 0.08;
    await p.setContent(`<style>*{margin:0}body{background:transparent;width:${s}px;height:${s}px}.a{width:100%;height:100%;border-radius:23%;background:linear-gradient(145deg,#6d49e0,#2a1d63);display:flex;align-items:center;justify-content:center}.a svg{width:${(1 - 2 * m) * 100}%}</style>
    <svg width="0" height="0" style="position:absolute"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#f6dfa3"/><stop offset="1" stop-color="#d9a441"/></linearGradient></defs></svg><div class="a">${g}</div>`);
    await p.screenshot({ path: `${out}/${s}.png`, omitBackground: true });
  }
  await b.close();
})();
