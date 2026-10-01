import { chromium } from 'playwright';
import { createInterface } from 'node:readline';
import { existsSync } from 'node:fs';
import { StrudelController } from './controller.mjs';

let browser, controller;
const send = value => process.stdout.write(JSON.stringify(value) + '\n');
async function close() { if (browser) await browser.close(); }
process.on('SIGTERM', () => close().finally(() => process.exit(0)));
process.on('SIGINT', () => close().finally(() => process.exit(0)));

const lines = createInterface({ input: process.stdin, crlfDelay: Infinity });
for await (const line of lines) {
  let request;
  try {
    request = JSON.parse(line);
    let result;
    if (request.action === 'launch') {
      if (browser) throw new Error('Browser is already running.');
      const systemBrowser = ['/usr/bin/chromium', '/usr/bin/chromium-browser', '/usr/bin/google-chrome'].find(existsSync);
      const executablePath = request.executable_path || (existsSync(chromium.executablePath()) ? undefined : systemBrowser);
      browser = await chromium.launch({
        executablePath, headless: !!request.headless,
        ignoreDefaultArgs: request.headless ? [] : ['--mute-audio'],
        args: ['--autoplay-policy=no-user-gesture-required'],
      });
      const page = await browser.newPage({ viewport: { width: 1440, height: 960 } });
      page.setDefaultTimeout(10000);
      await page.goto('https://strudel.cc/', { waitUntil: 'domcontentloaded', timeout: 45000 });
      await page.waitForFunction(() => window.strudelMirror?.repl?.state && window.strudelMirror.code !== '// LOADING', null, { timeout: 45000 });
      controller = new StrudelController(page);
      result = await controller.snapshot();
    } else if (request.action === 'close') {
      await close(); send({ id: request.id, ok: true, result: {} }); break;
    } else {
      if (!controller) throw new Error('Launch a Strudel browser first.');
      result = await controller.handle(request);
    }
    send({ id: request.id, ok: true, result });
  } catch (error) {
    send({ id: request?.id ?? null, ok: false, error: { code: error.code || 'browser', message: error.message } });
  }
}
await close();
