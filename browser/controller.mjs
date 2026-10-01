// The hosted REPL exposes StrudelMirror. Keep the version-sensitive adapter here.
// No Strudel source is bundled; the page remains the music engine.
export class SessionError extends Error {
  constructor(code, message) { super(message); this.code = code; }
}

export class StrudelController {
  constructor(page, { evaluationTimeout = 45000, observeMs = 350 } = {}) {
    this.page = page;
    this.evaluationTimeout = evaluationTimeout;
    this.observeMs = observeMs;
    this.transaction = null;
    this.history = [];
    this.position = 0;
    this.audioUnlocked = false;
  }

  async snapshot() {
    if (this.page.isClosed()) throw new SessionError('disconnected', 'The Strudel window was closed. Restart live mode.');
    const state = await this.page.evaluate(() => {
      const m = window.strudelMirror;
      if (!m?.repl?.state || typeof m.setCode !== 'function' || typeof m.evaluate !== 'function' || typeof m.stop !== 'function') return null;
      const s = m.repl.state;
      return {
        code: m.code, active_code: s.activeCode || '', started: !!s.started,
        pending: !!s.pending, error: s.error ? String(s.error.message || s.error) : null,
        cps: typeof m.repl.scheduler.cps === 'number' ? m.repl.scheduler.cps : null,
        url: location.href,
      };
    });
    if (!state || typeof state.code !== 'string') throw new SessionError('incompatible', 'This page does not expose the expected Strudel editor. Restart on https://strudel.cc/.');
    return { ...state, undo_count: this.position, redo_count: this.history.length - this.position };
  }

  async begin() {
    if (this.transaction) throw new SessionError('busy', 'A revision is already in progress.');
    const base = await this.snapshot();
    if (base.pending) throw new SessionError('busy', 'Strudel is still evaluating. Try again when it finishes.');
    this.transaction = { base, expected: base.code };
    return base;
  }

  async assertOwned() {
    if (!this.transaction) throw new SessionError('no_transaction', 'No revision is in progress.');
    const current = await this.snapshot();
    const { base, expected } = this.transaction;
    if (current.code !== expected || current.active_code !== base.active_code || current.started !== base.started || current.pending) {
      this.transaction = null;
      throw new SessionError('conflict', 'Strudel changed while composing. Your browser edit was kept; send the direction again.');
    }
  }

  async setCode(code, guard = null) {
    if (typeof code !== 'string' || code.length > 262144) throw new SessionError('invalid_code', 'Code must be text smaller than 256 KiB.');
    const changed = await this.page.evaluate(({code, guard}) => {
      const m = window.strudelMirror, s = m.repl.state;
      if (guard && (m.code !== guard.code || s.activeCode !== guard.active_code || !!s.started !== guard.started || s.pending)) return false;
      m.setCode(code);
      return true;
    }, {code, guard});
    if (!changed) {
      this.transaction = null;
      throw new SessionError('conflict', 'Strudel changed while composing. Your browser edit was kept.');
    }
    if ((await this.snapshot()).code !== code) throw new SessionError('editor_mismatch', 'Strudel did not accept the entire revision.');
  }

  async stage(code) {
    await this.assertOwned();
    await this.setCode(code, {...this.transaction.base, code:this.transaction.expected});
    this.transaction.expected = code;
    return { staged: true };
  }

  async abort() {
    if (!this.transaction) return { restored: false };
    await this.assertOwned();
    const base = this.transaction.base;
    await this.setCode(base.code, {...base, code:this.transaction.expected});
    this.transaction = null;
    return { restored: true };
  }

  async evaluate() {
    if (!this.audioUnlocked && !(await this.snapshot()).started) {
      // The first Play gesture initializes Strudel's audio/prebake promises.
      await this.page.getByRole('button', { name: 'play', exact: true }).click();
      this.audioUnlocked = true;
      try {
        await this.page.waitForFunction(() => {
          const m = window.strudelMirror, s = m.repl.state;
          return s.error || (!s.pending && s.started && s.activeCode === m.code);
        }, null, { timeout: this.evaluationTimeout });
      } catch {
        await this.page.close();
        throw new SessionError('disconnected', 'Strudel could not initialize playback in time. Session closed; restart live mode.');
      }
      const state = await this.snapshot();
      if (state.error) throw new SessionError('evaluation', state.error);
      return state;
    }
    // Bound page-side awaits as page.evaluate itself has no Playwright timeout.
    const outcome = await this.page.evaluate(async timeout => {
      let timer;
      try {
        await Promise.race([
          window.strudelMirror.evaluate(),
          new Promise((_, reject) => { timer = setTimeout(() => reject(new Error('evaluation_timeout')), timeout); }),
        ]);
        return null;
      } catch (e) { return String(e.message || e); }
      finally { clearTimeout(timer); }
    }, this.evaluationTimeout);
    if (outcome === 'evaluation_timeout') {
      // An unresolved evaluator could still change playback later. Close our page.
      await this.page.close();
      throw new SessionError('disconnected', 'Strudel evaluation timed out; the session was closed to prevent a delayed update. Restart live mode.');
    }
    if (this.observeMs) await new Promise(resolve => setTimeout(resolve, this.observeMs));
    const state = await this.snapshot();
    if (outcome || state.error) throw new SessionError('evaluation', outcome || state.error);
    if (state.pending || state.active_code !== state.code || !state.started) {
      throw new SessionError('evaluation', 'Strudel did not confirm this revision as active.');
    }
    return state;
  }

  async restore(snapshot) {
    // Restore evaluated music separately from unsubmitted edits in the editor.
    const active = snapshot.active_code.trim();
    if (active && active !== '// LOADING') {
      await this.setCode(snapshot.active_code);
      await this.evaluate();
    }
    if (snapshot.cps !== null) await this.page.evaluate(cps => window.strudelMirror.repl.setCps(cps), snapshot.cps);
    if (!snapshot.started) await this.page.evaluate(() => window.strudelMirror.stop());
    await this.setCode(snapshot.code);
    return this.snapshot();
  }

  async commit(code, label = 'Revision') {
    await this.stage(code);
    const before = this.transaction.base;
    try {
      const after = await this.evaluate();
      if (after.code !== code || after.active_code !== code) {
        throw new SessionError('conflict', 'The browser changed during evaluation. Your edit was kept.');
      }
      this.transaction = null;
      this.history.splice(this.position);
      this.history.push({ before, after, label });
      this.position = this.history.length;
      return { ...(await this.snapshot()), label };
    } catch (error) {
      this.transaction = null;
      if (error.code === 'disconnected') throw error;
      const current = await this.snapshot();
      if (current.code !== code) throw new SessionError('conflict', 'The editor changed during evaluation. Your browser edit was kept.');
      try { await this.restore(before); }
      catch (recovery) {
        await this.page.close();
        throw new SessionError('disconnected', `Update failed (${error.message}); recovery also failed (${recovery.message}). Session closed. Restart live mode.`);
      }
      throw new SessionError('evaluation', `${error.message} Previous playback and editor restored.`);
    }
  }

  async travel(direction) {
    if (this.transaction) throw new SessionError('busy', 'Finish the current revision first.');
    const index = direction === 'undo' ? this.position - 1 : this.position;
    const revision = this.history[index];
    if (!revision) throw new SessionError('empty_history', `Nothing to ${direction}.`);
    const current = await this.snapshot();
    const expected = direction === 'undo' ? revision.after : revision.before;
    if (current.pending || current.code !== expected.code || current.active_code !== expected.active_code) {
      throw new SessionError('conflict', 'The browser has edits outside this history. Apply them with :play or save them before using undo/redo.');
    }
    const target = direction === 'undo' ? revision.before : revision.after;
    try {
      const restored = await this.restore(target);
      // Before the first evaluation Strudel uses a loading sentinel; stopping
      // cannot put that sentinel back. Remember the actual restored state.
      if (direction === 'undo') revision.before = restored;
      else revision.after = restored;
    }
    catch (error) {
      if (!this.page.isClosed()) {
        try { await this.restore(current); }
        catch { await this.page.close(); }
      }
      throw error;
    }
    this.position += direction === 'undo' ? -1 : 1;
    return this.snapshot();
  }

  async handle(request) {
    switch (request.action) {
      case 'status': return this.snapshot();
      case 'begin': return this.begin();
      case 'stage': return this.stage(request.code);
      case 'abort': return this.abort();
      case 'commit': return this.commit(request.code, request.label);
      case 'undo': case 'redo': return this.travel(request.action);
      case 'play': {
        const state = await this.begin();
        return this.commit(state.code, 'Play browser code');
      }
      case 'stop': {
        await this.abort();
        await this.page.evaluate(() => window.strudelMirror.stop());
        return this.snapshot();
      }
      default: throw new SessionError('unknown_action', `Unknown browser action: ${request.action}`);
    }
  }
}
