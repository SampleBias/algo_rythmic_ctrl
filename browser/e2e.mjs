// Exercise the actual Rust CLI and hosted Strudel using a local streaming model
// fixture. No API key or paid request; the browser is muted.
import { createServer } from 'node:http';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { mkdtemp, readFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { setTimeout as delay } from 'node:timers/promises';
import assert from 'node:assert/strict';

const root = fileURLToPath(new URL('../', import.meta.url));
const workspace = await mkdtemp(join(tmpdir(), 'algo-e2e-'));
const first = 'setcpm(120/4)\n$bass: note("c3 eb3 g3").s("sine").gain(0)';
const second = first.replace('120/4', '140/4');
let requests = 0;
const received = [];
const server = createServer(async (req, res) => {
  let input = '';
  for await (const chunk of req) input += chunk;
  received.push(JSON.parse(input));
  requests++;
  const n = requests;
  const source = n === 1 ? first : n === 2 ? 'thisFunctionDoesNotExist()' : second;
  const text = '```javascript\n// étude 🎶\n' + source + '\n```\n';
  res.writeHead(200, { 'content-type': 'text/event-stream' });
  for (const content of text.match(/.{1,12}|\n/gu)) {
    if (res.destroyed) return;
    res.write('data: ' + JSON.stringify({ choices: [{ delta: { content } }] }) + '\r\n\r\n');
    await delay(n === 5 ? 400 : 35);
  }
  res.write('data: ' + JSON.stringify({ choices: [{ delta: {}, finish_reason: n === 4 ? 'length' : 'stop' }] }) + '\n\n');
  res.end('data: [DONE]\n\n');
});
await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
const child = spawn(resolve(root, 'target/debug/algo_rythmic_ctrl'), ['live', '--headless', '--no-jev'], {
  cwd: workspace,
  env: { ...process.env, GROQ_API_KEY: 'fixture-only-key', GROQ_MODEL: 'fixture', GROQ_API_URL: `http://127.0.0.1:${server.address().port}` },
  stdio: ['pipe', 'pipe', 'pipe'],
});
let output = '';
child.stdout.on('data', chunk => { output += chunk; });
child.stderr.on('data', chunk => { output += chunk; });
const exited = once(child, 'exit');
async function until(text, start = 0) {
  const end = Date.now() + 60000;
  while (!output.slice(start).includes(text)) {
    if (child.exitCode !== null || Date.now() > end) throw new Error(`Waiting for ${text}\n${output}`);
    await delay(30);
  }
}
async function command(line, expected) {
  const start = output.length;
  child.stdin.write(line + '\n');
  await until(expected, start);
}
try {
  await until('Ready · auto-apply');
  await command(':gen muted test pattern', 'Playing · 1 undo');
  console.log('PASS: streamed model response reaches Strudel through Rust');
  await command('increase the tempo', 'Playing · 2 undo');
  assert.equal(requests, 3);
  assert.ok(received[2].messages.at(-1).content.includes('Strudel rejected'));
  console.log('PASS: runtime error is sent to the model and repaired automatically');
  await command(':undo', 'Playing · 1 undo');
  await command(':redo', 'Playing · 2 undo');
  console.log('PASS: revision controls work through the CLI');
  await command('truncated response', "Model stopped with 'length'");
  await command(':save after-truncation.strudel', 'Saved after-truncation.strudel');
  assert.equal(await readFile(join(workspace, 'after-truncation.strudel'), 'utf8'), '// étude 🎶\n' + second);
  console.log('PASS: truncated stream restores editor and never replaces active code');
  child.stdin.write('slow response to cancel\n');
  await until('Streaming', output.length);
  const start = output.length;
  child.kill('SIGINT');
  await until('Canceled.', start);
  await command(':save after-cancel.strudel', 'Saved after-cancel.strudel');
  assert.equal(await readFile(join(workspace, 'after-cancel.strudel'), 'utf8'), '// étude 🎶\n' + second);
  console.log('PASS: Ctrl+C cancels streaming and restores the editor');
  await command(':stop', 'Stopped');
  await command(':quit', 'Session saved');
  const [status] = await exited;
  assert.equal(status, 0);
  console.log(`PASS: orderly shutdown and saved revisions (${workspace})`);
} finally {
  if (child.exitCode === null) child.kill('SIGTERM');
  server.closeAllConnections();
  server.close();
}
