// Opt-in integration check against the actual hosted editor. Audio is muted.
import { chromium } from 'playwright';
import { existsSync } from 'node:fs';
import assert from 'node:assert/strict';
import { StrudelController } from './controller.mjs';

const executablePath = process.env.ALGO_BROWSER_EXECUTABLE || (existsSync(chromium.executablePath()) ? undefined : '/usr/bin/chromium');
const browser = await chromium.launch({ executablePath, headless:true });
const deadline = setTimeout(() => browser.close(), 90000);
try {
  const page = await browser.newPage();
  await page.goto('https://strudel.cc/', {waitUntil:'domcontentloaded'});
  await page.waitForFunction(() => window.strudelMirror?.code && window.strudelMirror.code !== '// LOADING');
  const c = new StrudelController(page);
  const initial = await c.begin();
  const first = 'setcpm(120/4)\n$bass: note("c3 eb3 g3").s("sine").gain(0)';
  let s = await c.commit(first, 'First pattern');
  assert.equal(s.started, true); assert.equal(s.active_code, first);
  console.log('PASS: start playback with a complete pattern');
  await c.begin(); await c.stage('$bass: note(');
  assert.equal((await c.snapshot()).active_code, first);
  console.log('PASS: partial streaming draft leaves playback intact');
  const second = first.replace('120/4', '140/4');
  s = await c.commit(second, 'Faster'); assert.equal(s.active_code, second);
  assert.equal((await c.travel('undo')).active_code, first);
  assert.equal((await c.travel('redo')).active_code, second);
  console.log('PASS: update, undo and redo');
  await c.begin();
  await assert.rejects(c.commit('thisFunctionDoesNotExist()'), e => e.code === 'evaluation');
  s = await c.snapshot(); assert.equal(s.active_code, second); assert.equal(s.code, second);
  console.log('PASS: invalid revision rolls back');
  await c.begin(); await c.stage('partial');
  await c.page.evaluate(() => window.strudelMirror.setCode('// manual change'));
  await assert.rejects(c.commit(first), e => e.code === 'conflict');
  assert.equal((await c.snapshot()).code, '// manual change');
  console.log('PASS: manual editor changes preserved');
  await c.handle({action:'stop'}); assert.equal((await c.snapshot()).started, false);
  console.log('PASS: stop');
  assert.ok(initial.code.length);
} finally { clearTimeout(deadline); await browser.close(); }
