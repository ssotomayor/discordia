// The title bar Home and a server share (`shell::TitleBar`), built from the real classes and CSS.
const fs = require('node:fs');
const assert = require('node:assert/strict');
const { chromium } = require('playwright');
const shell = fs.readFileSync('client/src/features/shell.rs', 'utf8');
const app = fs.readFileSync('client/src/app.rs', 'utf8');
const icons = fs.readFileSync('client/src/features/icons.rs', 'utf8');
const css = [
  fs.readFileSync('client/assets/tailwind.css', 'utf8'),
  app.match(/const BASE_CSS: &str = "([\s\S]*?)";/)[1].replace(/\\"/g, '"'),
  fs.readFileSync('client/assets/home.css', 'utf8'),
].join('\n');
const cls = prefix => shell.match(new RegExp('class: "(' + prefix + '[^"]*)"'))[1];
const icon = name => icons.match(new RegExp('pub const ' + name + ': &str = r##"([\\s\\S]*?)"##;'))[1];
const logo = fs.readFileSync('client/assets/brand/gromi-mark-small-on-dark.svg', 'utf8');
const macClear = shell.match(/"(padding-left: \d+px;)"/)[1];
const longName = 'Nombre de usuario muy largo que no cabe';
const html = mac => `<style>${css}
#logo svg{width:100%;height:100%}</style><body style="margin:0"><div class="dxf-window" style="height:100vh;padding:8px">
<div id="bar" class="${cls('dxf-titlebar')}" style="${mac ? macClear : ''}">
<span id="logo" class="dxf-mark ${cls('dxf-title-logo')}">${logo}</span>
${mac ? "" : `<span class="dxf-brand-name">Gromi</span>`}
<div class="${cls("dxf-title-context")}">${longName}</div>
<div class="dxf-grow"></div>
<div class="${cls('dxf-no-drag')}">
<button id="appearance" type="button" class="${cls('dxf-pill-btn dxf-palette')}" aria-label="Appearance" aria-pressed="false"><span class="dxf-ico dxf-ico-sm">${icon('PALETTE')}</span></button>
<button id="account" type="button" class="${cls('dxf-pill-btn dxf-account-btn')}" aria-label="Your account: ${longName}" aria-haspopup="menu" aria-expanded="false">
<div class="w-6 h-6 rounded-md" style="background-color:var(--accent)"></div>
<span id="name" class="dxf-account-name" aria-hidden="true">${longName}</span>
<span class="dxf-status-dot" style="background-color:var(--up)" aria-hidden="true"></span></button>
${mac ? "" : `<div class="${cls("dxf-caption")}"><button></button><button></button><button class="dxf-caption-close"></button></div>`}
</div></div><p>Home</p></div>`;

(async () => {
  const browser = await chromium.launch({ executablePath: process.env.BROWSER_PATH || undefined, headless: true });
  try {
    const page = await browser.newPage();
    await page.setViewportSize({ width: 1024, height: 600 });
    await page.setContent(html(false));
    const mark = await page.locator('#logo svg').boundingBox();
    assert.equal(mark.height, 28);
    assert.equal(mark.y + mark.height / 2, 21);

    await page.keyboard.press('Tab');
    assert.equal(await page.evaluate(() => document.activeElement.id), 'appearance');
    await page.keyboard.press('Tab');
    assert.equal(await page.evaluate(() => document.activeElement.id), 'account');
    assert.equal(await page.evaluate(() => getComputedStyle(document.activeElement).outlineStyle), 'solid');

    const bar = await page.locator('#bar').boundingBox();
    for (const id of ['#appearance', '#account']) {
      const b = await page.locator(id).boundingBox();
      assert.ok(b.x + b.width <= 1024, `${id} stays inside the window`);
      assert.ok(b.y >= bar.y && b.y + b.height <= bar.y + bar.height + 0.5, `${id} sits in the bar`);
    }
    // A long name is cut short, not allowed to push the bar wider.
    assert.ok(await page.locator('#name').evaluate(n => n.scrollWidth > n.clientWidth));

    const palette = await page.getByRole('button', { name: 'Appearance' }).boundingBox();
    assert.equal(palette.width, palette.height);
    for (const width of [1024, 1440, 640]) {
      await page.setViewportSize({ width, height: 600 });
      const close = await page.locator('.dxf-caption-close').boundingBox();
      assert.equal(close.x + close.width, width);
      assert.equal(close.y, 0);
      const context = await page.locator('.dxf-title-context').boundingBox();
      if (width === 640) {
        assert.equal(context, null);
      } else {
        assert.equal(context.x + context.width / 2, width / 2);
        assert.ok(context.x + context.width < (await page.locator('#appearance').boundingBox()).x);
      }
    }
    await page.setViewportSize({ width: 1024, height: 600 });
    await page.setContent(html(true));
    assert.equal(await page.locator('.dxf-brand-name, .dxf-caption').count(), 0);
    for (const selector of ['#logo', '.dxf-title-context', '#appearance', '#account']) {
      const box = await page.locator(selector).boundingBox();
      assert.ok(box.x >= 76, `${selector} clears the macOS window controls`);
    }
  } finally { await browser.close(); console.log('Temporary browser closed:', !browser.isConnected()); }
})().catch(error => { console.error(error); process.exitCode = 1; });
