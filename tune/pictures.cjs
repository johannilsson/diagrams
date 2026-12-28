// The browser's part of `tune`, which runs it:
//   looks                               a hash of how each picture on stdin looks, one to a line:
//                                       its width, height, ground and address, with tabs between
//   shoot <page> <picture> <folder>     the whole page, small, and each `.changed` in full size
const { createHash } = require("node:crypto");
const { readFileSync } = require("node:fs");
const path = require("node:path");
const { pathToFileURL } = require("node:url");

let chromium;
try {
  ({ chromium } = require("playwright"));
} catch {
  console.error("tune: the pictures need Playwright, where Node.js finds it: npm install --global playwright, with NODE_PATH=$(npm root --global)");
  process.exit(1);
}

// Chromium draws no picture larger than this to a side.
const MOST = 16000;
const SMALL = 0.5;
const PAGES = 4;

// The scale wanted, or the largest at which something of this size can be drawn.
const fit = ({ width, height }, scale) => Math.min(scale, MOST / Math.max(width, height));

async function looks(browser) {
  const pictures = readFileSync(0, "utf8").split("\n").filter(Boolean).map(line => line.split("\t"));
  const hashes = new Array(pictures.length);
  let next = 0;
  // Two pixels to one, so that half a pixel is seen. A picture too large for that is looked at
  // as large as can be, which is the same for every other of its size.
  const large = await browser.newContext({ deviceScaleFactor: 2 });
  await Promise.all(Array.from({ length: PAGES }, async () => {
    const twice = await large.newPage();
    while (next < pictures.length) {
      const i = next++;
      const [w, h, ground, address] = pictures[i];
      const scale = fit({ width: w, height: h }, 2);
      const page = scale === 2 ? twice : await browser.newPage({ deviceScaleFactor: scale });
      await page.setViewportSize({ width: Math.ceil(w), height: Math.ceil(h) });
      await page.setContent(`<body style="margin:0;background:${ground}"><img style="display:block" src="${address}">`);
      await decoded(page);
      hashes[i] = createHash("sha256").update(await page.screenshot()).digest("hex");
      if (page !== twice) await page.close();
    }
  }));
  console.log(hashes.join("\n"));
}

// Fails on a picture the browser cannot draw, which would else look like any other such.
const decoded = page => page.evaluate(() => Promise.all(Array.from(document.images, image => image.decode())));

async function shoot(browser, file, picture, folder) {
  const at = async (scale, size) => {
    const context = await browser.newContext({ deviceScaleFactor: scale, viewport: size });
    const page = await context.newPage();
    await page.goto(pathToFileURL(path.resolve(file)).href);
    await decoded(page);
    return page;
  };
  const measured = await at(1, { width: 1000, height: 1000 });
  const whole = await measured.evaluate(() => ({ width: document.documentElement.scrollWidth, height: document.documentElement.scrollHeight }));
  const small = await at(fit(whole, SMALL), { width: whole.width, height: 1000 });
  await small.screenshot({ path: picture, fullPage: true });

  const changed = await measured.locator("section.changed").all();
  await measured.setViewportSize({ width: whole.width, height: 1000 });
  for (const section of changed) {
    const box = await section.boundingBox();
    const scale = fit(box, 1);
    const name = await section.getAttribute("data-example");
    const page = scale === 1 ? measured : await at(scale, { width: whole.width, height: 1000 });
    await page.locator(`section[data-example=${JSON.stringify(name)}]`).screenshot({ path: path.join(folder, `${name}.png`) });
  }
}

(async () => {
  const [command, ...args] = process.argv.slice(2);
  const browser = await chromium.launch();
  try {
    if (command === "looks") await looks(browser);
    else await shoot(browser, ...args);
  } finally {
    await browser.close();
  }
})().catch(e => {
  console.error(`tune: ${e.message}`);
  process.exit(1);
});
