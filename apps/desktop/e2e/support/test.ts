import { randomUUID } from 'node:crypto';
import { expect, test as base } from '@playwright/test';
import { MadeUpAi } from './ai';
import { Desk } from './desk';
import { Griddo } from './griddo';

interface Fixtures {
  desk: Desk;
  /** What went wrong inside the page. A test that ends with something here fails. */
  problems: string[];
  griddo: Griddo;
  ai: MadeUpAi;
}

/** The browser also reports an answer that says no, which the window treats on its own. */
const REFUSED = /the server responded with a status of 422/;
/** Few and short, or an iPhone that ignores a write would keep a test waiting. */
const PATIENCE = { reads: 4, waitMs: 60 };

export const test = base.extend<Fixtures>({
  desk: async ({ request }, provide) => {
    const desk = new Desk(`test-${randomUUID()}`, request);
    await desk.settle({ patience: PATIENCE });
    await provide(desk);
  },
  problems: [async ({ page }, provide) => {
    const problems: string[] = [];
    page.on('pageerror', (error) => problems.push(`error: ${error.stack ?? error.message}`));
    page.on('console', (message) => {
      if (['error', 'warning'].includes(message.type()) && !REFUSED.test(message.text())) problems.push(`console: ${message.text()}`);
    });
    await page.exposeFunction('griddoRefused', (what: string) => { problems.push(`policy: ${what}`); });
    await page.addInitScript(() => {
      document.addEventListener('securitypolicyviolation', ({ violatedDirective, blockedURI, sourceFile, lineNumber }) => {
        (window as unknown as { griddoRefused: (what: string) => void })
          .griddoRefused(`${violatedDirective} ${blockedURI} ${sourceFile}:${String(lineNumber)}`);
      });
    });
    await provide(problems);
    expect(problems, 'nothing went wrong inside the page').toEqual([]);
  }, { auto: true }],
  griddo: async ({ page, desk }, provide) => { await provide(new Griddo(page, desk.name)); },
  ai: async ({ desk }, provide) => {
    const ai = new MadeUpAi();
    await ai.start();
    const { ai: choices } = await desk.call({ type: 'settings' });
    await desk.settle({ ai: { ...choices, provider: 'other', addresses: { ...choices.addresses, other: ai.address } } });
    await provide(ai);
    await ai.stop();
  },
});

export { expect };
