import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import { browserBridge } from './browser';
import { ask, connectBridge, listen, ServiceError } from './index';
import type { Provider, ServiceEvent } from './types';

const answers = (status: number, body: string) => vi.fn(() => Promise.resolve(new Response(body, { status })));

/** Stands in for the one of the browser, which jsdom does not have. */
class FakeEventSource extends EventTarget {
  static last: FakeEventSource;
  closed = false;
  readonly url: string;

  constructor(url: string) {
    super();
    this.url = url;
    FakeEventSource.last = this;
  }

  close() {
    this.closed = true;
  }

  send(event: ServiceEvent) {
    this.dispatchEvent(new MessageEvent('message', { data: JSON.stringify(event) }));
  }
}

beforeEach(() => {
  vi.stubGlobal('EventSource', FakeEventSource);
  connectBridge(browserBridge('a desk'));
});
afterEach(() => vi.unstubAllGlobals());

describe('a request', () => {
  test('goes to the desk of the page and brings the reply', async () => {
    const fetch = answers(200, '{"version":"1.2.3"}');
    vi.stubGlobal('fetch', fetch);

    expect(await ask({ type: 'about' })).toEqual({ version: '1.2.3' });
    expect(fetch).toHaveBeenCalledWith('/api/a%20desk/call', {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: '{"type":"about"}',
    });
  });

  test('that the service refuses brings the code of the reason', async () => {
    vi.stubGlobal('fetch', answers(422, '{"code":"device.locked","detail":"the iPhone is locked"}'));

    const failure = ask({ type: 'refresh' });
    await expect(failure).rejects.toBeInstanceOf(ServiceError);
    await expect(failure).rejects.toMatchObject({ code: 'device.locked', detail: 'the iPhone is locked' });
  });

  test('keeps the detail out of the message, which may end up in a log', async () => {
    vi.stubGlobal('fetch', answers(422, '{"code":"edit.unknownItem","detail":"there is no item com.example.bank"}'));

    await expect(ask({ type: 'undo' })).rejects.toHaveProperty('message', 'edit.unknownItem');
  });

  test('that the service does not understand is a mistake of the interface', async () => {
    vi.stubGlobal('fetch', answers(400, 'missing field `id`'));

    await expect(ask({ type: 'devices' })).rejects.toMatchObject({ code: 'app.badRequest', detail: 'missing field `id`' });
  });

  test('without an answer says that the service is away', async () => {
    vi.stubGlobal('fetch', vi.fn(() => Promise.reject(new TypeError('network down'))));

    await expect(ask({ type: 'devices' })).rejects.toMatchObject({ code: 'app.unreachable' });
  });

  test('that ends in something that is not a reply says so', async () => {
    vi.stubGlobal('fetch', answers(502, '<html>bad gateway</html>'));

    await expect(ask({ type: 'devices' })).rejects.toMatchObject({ code: 'app.unreachable' });
  });
});

describe('events', () => {
  test('arrive until nobody listens', () => {
    const heard: ServiceEvent[] = [];
    const stop = listen((event) => heard.push(event));
    const source = FakeEventSource.last;

    expect(source.url).toBe('/api/a%20desk/events');
    source.send({ type: 'write', step: { type: 'reading' } });
    expect(heard).toEqual([{ type: 'write', step: { type: 'reading' } }]);

    stop();
    expect(source.closed).toBe(true);
  });
});

describe('what only the window can do', () => {
  const provider: Provider = {
    id: 'one', name: 'One', company: null, protocol: 'openAi', address: 'https://one.example', keyPage: 'https://one.example/keys', needsKey: true, model: null, modelForPeople: null, keepers: [],
  };

  test('in a browser, the page of the keys opens in another tab', async () => {
    const open = vi.fn();
    vi.stubGlobal('open', open);

    await browserBridge('desk').openKeyPage(provider);
    expect(open).toHaveBeenCalledWith('https://one.example/keys', '_blank', 'noopener,noreferrer');
  });

  test('in a browser, there is no folder to open', async () => {
    await expect(browserBridge('desk').openCopiesFolder()).rejects.toMatchObject({ code: 'app.onlyInWindow' });
  });
});
