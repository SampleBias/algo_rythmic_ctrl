import { test, before, after } from 'node:test';
import assert from 'node:assert/strict';
import { chromium } from 'playwright';
import { existsSync } from 'node:fs';
import { StrudelController } from './controller.mjs';

let browser;
before(async () => {
  const executablePath = process.env.ALGO_BROWSER_EXECUTABLE || (existsSync(chromium.executablePath()) ? undefined : '/usr/bin/chromium');
  browser = await chromium.launch({ executablePath });
});
after(async () => { await browser?.close(); });

async function fixture(t) {
  const page = await browser.newPage();
  t.after(() => page.close());
  await page.setContent(`<button>play</button><textarea></textarea><script>
    const state = {activeCode:'// LOADING', started:false, pending:false, error:null};
    window.strudelMirror = {
      code:'initial draft',
      repl:{state, scheduler:{cps:0.5}, setCps(value){this.scheduler.cps=value}},
      setCode(code){this.code=code; document.querySelector('textarea').value=code},
      async evaluate(){
        if(this.code === 'hang') return new Promise(()=>{});
        if(this.code === 'invalid()') {state.error='Unknown function'; this.repl.scheduler.cps=9; return;}
        state.error=null; state.activeCode=this.code; state.started=true;
      },
      stop(){state.started=false},
    };
    document.querySelector('button').onclick=()=>window.strudelMirror.evaluate();
  </script>`);
  return new StrudelController(page, { evaluationTimeout: 200, observeMs: 0 });
}

async function apply(controller, code) {
  await controller.begin();
  return controller.commit(code, code);
}

test('streaming drafts changes the editor but keeps the active composition', async t => {
  const c = await fixture(t);
  await apply(c, 'track A');
  await c.begin();
  await c.stage('incomplete(');
  const s = await c.snapshot();
  assert.equal(s.code, 'incomplete(');
  assert.equal(s.active_code, 'track A');
  assert.equal(s.started, true);
  await c.abort();
  assert.equal((await c.snapshot()).code, 'track A');
});

test('successful revisions support repeated undo, redo, and branching', async t => {
  const c = await fixture(t);
  await apply(c, 'track A'); await apply(c, 'track B');
  assert.equal((await c.travel('undo')).code, 'track A');
  const initial = await c.travel('undo');
  assert.equal(initial.code, 'initial draft'); assert.equal(initial.started, false);
  assert.equal((await c.travel('redo')).code, 'track A');
  assert.equal((await c.travel('redo')).code, 'track B');
  await c.travel('undo'); await apply(c, 'track C');
  assert.equal((await c.snapshot()).redo_count, 0);
});

test('runtime failure restores previous music, unsubmitted edits and tempo', async t => {
  const c = await fixture(t);
  await apply(c, 'track A');
  await c.setCode('manual unsubmitted edit');
  await c.begin(); await c.stage('invalid()');
  await assert.rejects(c.commit('invalid()'), e => e.code === 'evaluation');
  const s = await c.snapshot();
  assert.equal(s.code, 'manual unsubmitted edit');
  assert.equal(s.active_code, 'track A');
  assert.equal(s.started, true); assert.equal(s.cps, 0.5);
  assert.equal(s.undo_count, 1);
});

test('manual edits during streaming are never overwritten by commit or abort', async t => {
  const c = await fixture(t);
  await c.begin(); await c.stage('draft');
  await c.page.evaluate(() => window.strudelMirror.setCode('human edit'));
  await assert.rejects(c.commit('AI edit'), e => e.code === 'conflict');
  await c.abort();
  assert.equal((await c.snapshot()).code, 'human edit');
});

test('manual evaluation during streaming is recognized as a conflict', async t => {
  const c = await fixture(t);
  await apply(c, 'track A'); await c.begin(); await c.stage('draft');
  await c.page.evaluate(() => window.strudelMirror.evaluate());
  await assert.rejects(c.stage('next draft'), e => e.code === 'conflict');
  assert.equal((await c.snapshot()).active_code, 'draft');
});

test('stop discards a partial draft and never evaluates it', async t => {
  const c = await fixture(t);
  await apply(c, 'track A'); await c.begin(); await c.stage('partial(');
  const s = await c.handle({action:'stop'});
  assert.equal(s.started, false); assert.equal(s.code, 'track A');
  assert.equal(s.active_code, 'track A');
});

test('evaluation timeout closes the page so a delayed revision cannot start', async t => {
  const c = await fixture(t);
  await apply(c, 'track A'); await c.begin();
  await assert.rejects(c.commit('hang'), e => e.code === 'disconnected');
  assert.equal(c.page.isClosed(), true);
});

test('undo does not overwrite edits made after the latest revision', async t => {
  const c = await fixture(t);
  await apply(c, 'track A');
  await c.setCode('new manual edit');
  await assert.rejects(c.travel('undo'), e => e.code === 'conflict');
  assert.equal((await c.snapshot()).code, 'new manual edit');
});
