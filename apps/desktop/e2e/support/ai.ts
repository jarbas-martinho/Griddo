import { createServer, type IncomingMessage, type ServerResponse } from 'node:http';
import type { AddressInfo } from 'node:net';
import { text } from 'node:stream/consumers';

type Part = { type: 'text'; text: string } | { type: 'image_url'; image_url: { url: string } };
interface Message { role: 'system' | 'user'; content: string | Part[] }
interface Body { model: string; messages: Message[] }
interface Asked { path: string; key: string | null; body: Body | null; raw: string }

export const GOOD_KEY = 'good-key';
export const MODEL = 'made-up-model';

/** An AI on this computer that speaks the protocol most providers share, and remembers all that it was sent. */
export class MadeUpAi {
  readonly asked: Asked[] = [];
  /** What it answers, as the text of the message. The default says that nothing changes. */
  reply: (request: string) => unknown = (request) => asItIs(request);
  /** While it is a promise, the answer waits for it. */
  holding: Promise<void> | null = null;
  readonly #server = createServer((request, response) => { this.#answer(request, response).catch(() => { response.destroy(); }); });

  async start(): Promise<void> {
    await new Promise<void>((done) => { this.#server.listen(0, '127.0.0.1', done); });
  }

  async stop(): Promise<void> {
    this.#server.closeAllConnections();
    await new Promise((done) => { this.#server.close(done); });
  }

  get address(): string {
    return `http://127.0.0.1:${(this.#server.address() as AddressInfo).port}/v1`;
  }

  /** The requests for an answer, without the ones for the list of models. */
  get chats(): Asked[] {
    return this.asked.filter(({ body }) => body !== null);
  }

  /** Keeps every answer until the function it gives is called. */
  hold(): () => void {
    let release = () => { /* The promise below puts the real one here at once. */ };
    this.holding = new Promise((done) => { release = done; });
    return () => { this.holding = null; release(); };
  }

  async #answer(request: IncomingMessage, response: ServerResponse): Promise<void> {
    const raw = await text(request);
    const path = request.url ?? '';
    const key = request.headers.authorization?.replace('Bearer ', '') ?? null;
    const body = raw ? (JSON.parse(raw) as Body) : null;
    this.asked.push({ path, key, body, raw });
    const send = (status: number, content: unknown) => {
      response.writeHead(status, { 'content-type': 'application/json' });
      response.end(JSON.stringify(content));
    };
    if (key !== GOOD_KEY) { send(401, { error: { message: 'This key is not valid.' } }); return; }
    if (path === '/v1/models') { send(200, { data: [{ id: MODEL }, { id: 'another-model' }] }); return; }
    if (path !== '/v1/chat/completions' || !body) { send(404, { error: { message: 'There is nothing here.' } }); return; }
    await this.holding;
    send(200, {
      choices: [{ message: { content: JSON.stringify(this.reply(wordsOf(body))) }, finish_reason: 'stop' }],
      usage: { prompt_tokens: 1200, completion_tokens: 300 },
    });
  }
}

/** The text that the person sent, without the pictures. */
export const wordsOf = ({ messages }: Body): string =>
  messages.filter(({ role }) => role === 'user').flatMap(({ content }) => (typeof content === 'string' ? [content] : content.flatMap((part) => (part.type === 'text' ? [part.text] : [])))).join('\n');

export const picturesOf = ({ messages }: Body): string[] =>
  messages.flatMap(({ content }) => (typeof content === 'string' ? [] : content.flatMap((part) => (part.type === 'image_url' ? [part.image_url.url] : []))));

/** The numbers that the request gives to each name. The same name may be there more than once. */
export function numbersOf(request: string): { number: number; name: string; kind: string }[] {
  return [...request.matchAll(/^(\d+) \| ([^|\n]+?)(?: \| ([^|\n]+))?(?: \| .*)?$/gm)].map(([, number, name = '', kind = '']) => ({ number: Number(number), name: name.trim(), kind: kind.trim() }));
}

function asItIs(request: string): unknown {
  const [dock, screens] = [numbersOf(request).slice(0, 4), numbersOf(request).slice(4)];
  return { dock: dock.map(({ number }) => number), screens: [[{ folder: '', items: screens.map(({ number }) => number) }]], summary: 'Everything on one screen.' };
}
