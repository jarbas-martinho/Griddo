import { emit } from '@tauri-apps/api/event';
import { clearMocks, mockIPC } from '@tauri-apps/api/mocks';
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest';
import { browserBridge } from './browser';
import { ask, connectBridge, onCloseRefused, openCopiesFolder, openKeyPage, ServiceError } from './index';
import { isTauri, tauriBridge } from './tauri';
import type { Provider, ServiceEvent } from './types';

const PROVIDER: Provider = {
  id: 'one', name: 'One', company: null, protocol: 'openAi', address: 'https://one.example', keyPage: 'https://one.example/keys', needsKey: true, model: null, modelForPeople: null, keepers: [],
};
const READING: ServiceEvent = { type: 'write', step: { type: 'reading' } };

/** What the page asked the window, and what the window answers. */
function answers(answer: () => unknown) {
  const asked: unknown[] = [];
  mockIPC((command, args) => {
    asked.push([command, args]);
    return answer();
  });
  return asked;
}

/** The way Tauri refuses a promise: with what the command gave, whatever it is. */
const refuses = (reason: unknown) => () => {
  // eslint-disable-next-line @typescript-eslint/prefer-promise-reject-errors
  return Promise.reject(reason);
};

beforeEach(() => { connectBridge(tauriBridge()); });
afterEach(() => { clearMocks(); vi.unstubAllGlobals(); });

describe('a request', () => {
  test('goes to the only command that there is and brings the reply', async () => {
    const asked = answers(() => ({ version: '1.2.3' }));

    expect(await ask({ type: 'about' })).toEqual({ version: '1.2.3' });
    expect(asked).toEqual([['call', { request: { type: 'about' } }]]);
  });

  test('that the service refuses brings the code of the reason, and no detail in the message', async () => {
    answers(refuses({ code: 'edit.unknownItem', detail: 'there is no item com.example.bank' }));

    const failure = ask({ type: 'undo' });
    await expect(failure).rejects.toBeInstanceOf(ServiceError);
    await expect(failure).rejects.toMatchObject({ code: 'edit.unknownItem', detail: 'there is no item com.example.bank', message: 'edit.unknownItem' });
  });

  test('that the window does not understand or allow is a mistake of the interface', async () => {
    answers(refuses('Command call not allowed by ACL'));

    await expect(ask({ type: 'devices' })).rejects.toMatchObject({ code: 'app.badRequest', detail: 'Command call not allowed by ACL' });
  });

  test('without a window says that the service is away', async () => {
    await expect(ask({ type: 'devices' })).rejects.toMatchObject({ code: 'app.unreachable' });
  });
});

describe('what only the window can do', () => {
  test('the page of the keys goes by the id of the provider, never by its address', async () => {
    const asked = answers(() => null);

    await openKeyPage(PROVIDER);
    expect(asked).toEqual([['open_key_page', { provider: 'one' }]]);
  });

  test('the folder of the copies goes without a path', async () => {
    const asked = answers(() => null);

    await openCopiesFolder();
    expect(asked).toEqual([['open_copies_folder', {}]]);
  });

  test('what cannot be opened says why', async () => {
    answers(refuses({ code: 'window.notOpened', detail: 'no program for folders' }));

    await expect(openCopiesFolder()).rejects.toMatchObject({ code: 'window.notOpened' });
  });
});

describe('the news', () => {
  beforeEach(() => { mockIPC(() => undefined, { shouldMockEvents: true }); });

  test('arrive until nobody listens', async () => {
    const heard = vi.fn();
    const stop = tauriBridge().listen(heard);
    await emit('service-event', READING);
    expect(heard.mock.calls).toEqual([[READING]]);

    stop();
    await emit('service-event', READING);
    expect(heard).toHaveBeenCalledTimes(1);
  });

  test('do not reach who gave up before the window started to tell', async () => {
    const heard = vi.fn();
    tauriBridge().listen(heard)();
    await emit('service-event', READING);

    expect(heard).not.toHaveBeenCalled();
  });

  test('tell apart the window that stays open from what the service does', async () => {
    const [heard, refused] = [vi.fn(), vi.fn()];
    tauriBridge().listen(heard);
    const stop = onCloseRefused(refused);
    await emit('close-refused', null);
    expect(refused.mock.calls).toEqual([[]]);
    expect(heard).not.toHaveBeenCalled();

    stop();
    await emit('close-refused', null);
    expect(refused).toHaveBeenCalledTimes(1);
  });

  test('of a window that stays open never come from a browser', () => {
    connectBridge(browserBridge('desk'));
    const refused = vi.fn();
    onCloseRefused(refused)();

    expect(refused).not.toHaveBeenCalled();
  });
});

test('the page knows whether it is in the window', () => {
  expect(isTauri()).toBe(false);
  vi.stubGlobal('isTauri', true);
  expect(isTauri()).toBe(true);
});
