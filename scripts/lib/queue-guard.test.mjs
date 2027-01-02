// node --test scripts/lib/queue-guard.test.mjs
import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { queueRefusal } from './queue-guard.mjs';

// A workspace folder with a q.py beside the checkout, as on the PC; `queue: false` leaves it out, as on GitHub.
function workspace(queue) {
  const base = mkdtempSync(join(tmpdir(), 'queue-guard-'));
  if (queue) writeFileSync(join(base, 'q.py'), '# queue\n');
  const repo = join(base, 'checkout');
  mkdirSync(repo);
  return { base, repo, cleanup: () => rmSync(base, { recursive: true, force: true }) };
}
const argv = ['node', '/x/checkout/scripts/smoke.mjs', '--play', 'scripts/play/my run.txt', '--limit', '60'];

test('refuses without OC_Q_HELD when q.py sits beside the checkout, and prints the command to use', () => {
  const w = workspace(true);
  try {
    const message = queueRefusal({ repo: w.repo, argv, env: {} });
    assert.ok(message, 'expected a refusal');
    const q = join(w.base, 'q.py');
    assert.ok(message.includes(`python ${q} --main node /x/checkout/scripts/smoke.mjs --play "scripts/play/my run.txt" --limit 60`), message);
  } finally {
    w.cleanup();
  }
});

test('runs when OC_Q_HELD is set, which q.py does for what it runs', () => {
  const w = workspace(true);
  try {
    assert.equal(queueRefusal({ repo: w.repo, argv, env: { OC_Q_HELD: '1' } }), null);
  } finally {
    w.cleanup();
  }
});

test('runs when there is no q.py beside the checkout', () => {
  const w = workspace(false);
  try {
    assert.equal(queueRefusal({ repo: w.repo, argv, env: {} }), null);
  } finally {
    w.cleanup();
  }
});
