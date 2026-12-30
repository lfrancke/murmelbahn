// Layout checks in Firefox, which sizes grid rows and table cells differently
// from Chrome. Needs a running site and the playwright package with its
// Firefox, both of which the container mcr.microsoft.com/playwright has room
// for: node e2e/firefox.mjs http://localhost:3000 [folder for pictures]
import { firefox } from 'playwright';

const [base = 'http://localhost:3000', shots] = process.argv.slice(2);
const INVENTORY = JSON.stringify({
  version: 1,
  sets: { starter_xxl: 2, ext_tunnel: 1 },
  corrections: { Curve: -3 }
});
const browser = await firefox.launch();
let failed = 0;
function check(name, ok, detail) {
  if (!ok) failed += 1;
  console.log(`  ${ok ? 'ok   ' : 'FAIL '} ${name}: ${detail}`);
}

for (const [width, height] of [
  [1440, 900],
  [412, 915],
  [390, 844],
  [320, 640]
]) {
  const context = await browser.newContext({ viewport: { width, height } });
  await context.addInitScript(
    (inv) => localStorage.setItem('murmelbahn.inventory', inv),
    INVENTORY
  );
  const page = await context.newPage();
  const open = (path) => page.goto(base + path, { waitUntil: 'networkidle' });
  const shot = (name) =>
    shots && page.screenshot({ path: `${shots}/firefox-${name}-${width}.png` });
  const heights = (selector) =>
    page.$$eval(selector, (els) => els.map((e) => Math.round(e.getBoundingClientRect().height)));
  const low = async (name, selector, most) => {
    const all = await heights(selector);
    const highest = Math.max(...all);
    check(`${name} @${width}`, all.length > 0 && highest <= most, `${all.length}, ${highest} px`);
  };
  const fits = async (name) => {
    const over = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
    check(`${name} @${width}: no horizontal scroll`, over <= 0, `${over} px`);
  };

  await open('/build');
  await page.waitForSelector('.results li');
  await low('build: course cards', '.results li', width > 760 ? 420 : 170);
  await page.click('.save-toggle');
  await page.waitForSelector('.save .qr svg');
  await low('build: save panel', '.save', width > 760 ? 480 : 1000);
  await fits('build');
  await shot('save');

  await open('/de/sets/table?mine=1');
  await fits('table');
  if (width > 760) {
    await page.click('.tick input');
    await low('table: rows', 'tbody tr:not(.group)', 64);
    await low('table: head', 'thead', 160);
    const moved = await page.evaluate(async () => {
      const box = document.querySelector('.scroller');
      box.scrollTo(3000, 2000);
      await new Promise((done) => setTimeout(done, 800));
      const edge = box.getBoundingClientRect();
      const at = (selector) => document.querySelector(selector).getBoundingClientRect();
      return [
        box.scrollLeft - 3000,
        box.scrollTop - 2000,
        at('thead').top - edge.top,
        at('tbody tr:nth-child(2) th').left - edge.left,
        edge.bottom - at('tfoot').bottom
      ].map(Math.round);
    });
    // A scroll bar may lie between the last row and the edge of the box.
    check(
      `table @${width}: names stay in sight`,
      moved.slice(0, 4).every((n) => Math.abs(n) < 3) && moved[4] < 20,
      moved.join()
    );
  } else {
    await low('table: pieces', '.list summary', 72);
    await page.click('.list summary');
    await page.waitForSelector('.list li a');
    await low('table: sets of a piece', '.list li', 80);
  }
  await shot('table');
  await page.click('.views div button:nth-child(2)');
  await low('compact table: rows', '.compact tbody tr:not(.group)', width > 760 ? 25 : 33);
  await low('compact table: head', '.compact thead', 135);
  await fits('compact table');
  const cut = await page.$$eval('.compact thead a', (els) =>
    els
      .filter((e) => e.scrollWidth > e.clientWidth + 1 || e.scrollHeight > e.clientHeight + 1)
      .map((e) => e.textContent)
  );
  check(`compact table @${width}: whole names`, cut.length === 0, cut.join());
  await shot('compact');
  await context.close();
}
await browser.close();
console.log(failed ? `${failed} failed` : 'all passed');
process.exit(failed ? 1 : 0);
