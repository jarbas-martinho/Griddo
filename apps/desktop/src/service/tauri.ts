import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { type Bridge, ServiceError } from './bridge';
import type { ServiceEvent } from './types';

/** Whether the page is in the window of the app, and not in a browser. */
export { isTauri } from '@tauri-apps/api/core';

/** The names are the ones of `news.rs`. */
const SERVICE_EVENT = 'service-event';
const CLOSE_REFUSED = 'close-refused';

/** Runs a command of the window. */
async function run(command: string, args?: Record<string, unknown>): Promise<unknown> {
  try {
    return await invoke(command, args);
  } catch (problem) {
    // The service answers with a code. Only Tauri answers with a text, to a request that makes no sense or is not allowed.
    if (typeof problem === 'string') throw new ServiceError({ code: 'app.badRequest', detail: problem });
    throw problem;
  }
}

/** The window takes a moment to start telling, and whoever listens can give up before that. */
function hear(event: string, handler: (content: unknown) => void): () => void {
  let over = false;
  const listening = listen(event, ({ payload }) => { if (!over) handler(payload); });
  return () => {
    over = true;
    void listening.then((stop) => stop());
  };
}

/** Talks to the Rust side of the window. */
export function tauriBridge(): Bridge {
  return {
    ask: (request) => run('call', { request }),
    listen: (handler) => hear(SERVICE_EVENT, (content) => handler(content as ServiceEvent)),
    async openKeyPage({ id }) {
      await run('open_key_page', { provider: id });
    },
    async openCopiesFolder() {
      await run('open_copies_folder');
    },
    async openContactCopiesFolder() {
      await run('open_contact_copies_folder');
    },
    async openPasswordPage() {
      await run('open_password_page');
    },
    async openClaudePage() {
      await run('open_claude_page');
    },
    chooseExportFolder: async () => (await run('choose_export_folder')) as string | null,
    onCloseRefused: (handler) => hear(CLOSE_REFUSED, () => handler()),
  };
}
