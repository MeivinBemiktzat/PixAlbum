// Renders the icons of the Android and Linux versions. usage: node build_png_icons.js <phosphor assets dir>
const { chromium } = require('playwright'), fs = require('fs');
(async () => {
  const g = fs.readFileSync(`${process.argv[2]}/fill/images-square-fill.svg`, 'utf8').replace('fill="currentColor"', 'fill="url(#g)"'), b = await chromium.launch(), p = await b.newPage();
  const draw = async (path, s, back, k) => {
    await p.setViewportSize({ width: s, height: s });
    await p.setContent(`<style>*{margin:0}body{background:transparent;width:${s}px;height:${s}px}.a{width:100%;height:100%;border-radius:23%;background:${back};display:flex;align-items:center;justify-content:center}.a svg{width:${k * 100}%}</style>
    <svg width="0" height="0" style="position:absolute"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#f6dfa3"/><stop offset="1" stop-color="#d9a441"/></linearGradient></defs></svg><div class="a">${g}</div>`);
    await p.screenshot({ path, omitBackground: true });
  }, full = 'linear-gradient(145deg,#6d49e0,#2a1d63)';
  await draw('android/res/drawable-nodpi/ic_fore.png', 432, 'transparent', 0.5);
  await draw('android/res/mipmap-xxxhdpi/ic_launcher.png', 192, full, 0.84);
  await draw('app/assets/icon.png', 256, full, 0.84);
  await draw('res/app.png', 1024, full, 0.84);
  await b.close();
})();
