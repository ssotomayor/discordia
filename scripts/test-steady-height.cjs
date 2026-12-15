// client/assets/steady-height.js: a marked dialog grows with a transition when a fold opens and never shrinks.
const fs = require('node:fs');
const assert = require('node:assert/strict');
const { chromium } = require('playwright');
const script = fs.readFileSync('client/assets/steady-height.js', 'utf8');
const page = (extra = '') => `<style>
*,::before,::after{box-sizing:border-box}
body{margin:0}
#d{display:flex;flex-direction:column;width:300px;max-height:420px;overflow:hidden;border:1px solid}
#b{flex:1 1 auto;min-height:0;overflow-y:auto}
summary{display:block;height:24px}
</style><body><div id="d" data-dxf-steady><div id="b"><p style="margin:0;height:100px">top</p>
<details id="f"><summary>more</summary><div style="height:150px"></div></details>${extra}</div><footer style="height:40px">foot</footer></div>
<script>${script}</script></body>`;
const settle = p => p.waitForTimeout(400);
const height = p => p.locator('#d').evaluate(n => n.offsetHeight);

(async () => {
  const browser = await chromium.launch({ executablePath: process.env.BROWSER_PATH || undefined, headless: true });
  try {
    const p = await browser.newPage();
    await p.setContent(page());
    await settle(p);
    const closed = await height(p);
    assert.ok(closed > 150 && closed < 200, `starts at its content's height, got ${closed}`);

    await p.click('summary');
    await p.waitForTimeout(30);
    assert.match(await p.locator('#d').evaluate(n => n.style.transition), /height/, 'grows with a transition');
    await settle(p);
    const open = await height(p);
    assert.ok(Math.abs(open - (closed + 150)) <= 2, `grows by the fold, ${closed} → ${open}`);

    await p.click('summary');
    await settle(p);
    assert.equal(await height(p), open, 'closing the fold keeps the height');

    await p.locator('#d').evaluate(n => { n.setAttribute('data-dxf-steady', 'other'); document.getElementById('f').remove(); });
    await p.waitForTimeout(30);
    assert.match(await p.locator('#d').evaluate(n => n.style.transition), /height/, 'another view slides to its height');
    await settle(p);
    assert.ok(Math.abs(await height(p) - (closed - 24)) <= 2, 'another view refits, shorter too');

    await p.setContent(page('<div style="height:900px"></div>'));
    await settle(p);
    assert.equal(await height(p), 420, 'never past its max-height');

    await p.emulateMedia({ reducedMotion: 'reduce' });
    await p.setContent(page());
    await settle(p);
    await p.click('summary');
    await p.waitForTimeout(30);
    assert.doesNotMatch(await p.locator('#d').evaluate(n => n.style.transition), /height/, 'no slide under reduced motion');
    console.log('Steady dialog height: grows with a transition, never shrinks, refits per view, respects max-height and reduced motion');
  } finally { await browser.close(); console.log('Temporary browser closed:', !browser.isConnected()); }
})().catch(error => { console.error(error); process.exitCode = 1; });
