// Games that start outside the measuring queue take the place of other lanes' games. Where a q.py lies beside the checkout (the
// local workspace, not GitHub or the farm), a game starts only through it: q.py gives what it runs OC_Q_HELD=1.
// requireQueue() stops the script with exit code 3 and the exact command to use; queueRefusal() is the check, for tests.
import { existsSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const quote = text => (/\s/.test(text) ? `"${text}"` : text);

// The message when a game may not start from here, or null when it may.
export function queueRefusal({
  repo = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..'),
  argv = process.argv,
  env = process.env,
} = {}) {
  const queue = resolve(repo, '..', 'q.py');
  if (env.OC_Q_HELD || !existsSync(queue)) return null;
  const [node, script, ...rest] = argv;
  const command = ['python', quote(queue), '--main', quote(node), quote(script), ...rest.map(quote)].join(' ');
  return `refused: this game starts only through the measuring queue. Use:\n  ${command}`;
}

// Called at the top of each script that starts the game.
export function requireQueue(options) {
  const message = queueRefusal(options);
  if (message) {
    console.error(message);
    process.exit(3);
  }
}
