import { type Bridge, ServiceError } from './bridge';
import type { Failure, ServiceEvent } from './types';

/** The same address as in `crates/service/src/contacts.rs`. */
const PASSWORD_PAGE = 'https://account.apple.com';
const noFolder = () => Promise.reject(new ServiceError({ code: 'app.onlyInWindow', detail: 'a browser cannot open folders' }));

/**
 * Talks to `griddo-dev-server`, which answers a browser during development and in the tests.
 * Each desk is a computer of its own, with its iPhones and its settings.
 */
export function browserBridge(desk: string): Bridge {
  const address = `/api/${encodeURIComponent(desk)}`;
  return {
    async ask(request) {
      const response = await fetch(`${address}/call`, {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify(request),
      });
      if (response.ok) return (await response.json()) as unknown;
      if (response.status === 422) throw new ServiceError((await response.json()) as Failure);
      const code = response.status === 400 ? 'app.badRequest' : 'app.unreachable';
      throw new ServiceError({ code, detail: await response.text() });
    },
    listen(handler) {
      const source = new EventSource(`${address}/events`);
      source.addEventListener('message', ({ data }) => handler(JSON.parse(String(data)) as ServiceEvent));
      return () => source.close();
    },
    openKeyPage({ keyPage }) {
      if (keyPage) window.open(keyPage, '_blank', 'noopener,noreferrer');
      return Promise.resolve();
    },
    openCopiesFolder: noFolder,
    openContactCopiesFolder: noFolder,
    openPasswordPage() {
      window.open(PASSWORD_PAGE, '_blank', 'noopener,noreferrer');
      return Promise.resolve();
    },
  };
}
