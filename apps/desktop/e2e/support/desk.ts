import { expect, type APIRequestContext } from '@playwright/test';
import type { Entry, Layout, Readiness, Replies, ServiceRequest, Settings } from '../../src/service/types';

type Kind = ServiceRequest['type'];
type Asked<K extends Kind> = Extract<ServiceRequest, { type: K }>;

/** The bad days of a made-up iPhone, as `Fault` of crates/simulator has them. */
export type Fault =
  | 'locked' | 'ignoresWrites' | 'dropsBeforeWrite' | 'dropsAfterWrite' | 'comesBackAfterWrite' | 'losesTheAnswer'
  | 'renewsWidgets' | 'movesTheLastItem' | 'putsWidgetsFirst' | 'resetsWidgets' | 'losesAWidget'
  | 'losesAStackMember' | 'sortsStacks' | 'hidesChoices'
  | 'savesScreenshotsLate' | 'hidesPhotos' | 'hidesCondition'
  | { takesReads: number } | { refusesRemoval: string } | { dropsOnRemoval: string }
  | { dropsAfterMedia: number } | { changesMedia: string } | { refusesMedia: string } | { measuresLate: string };

/** The bad days of a made-up account, as `AccountFault` of crates/simulator has them. */
export type AccountFault = 'refusesPassword' | { goesAwayAfter: number } | { changesFirst: string } | { refuses: string };

interface Happening {
  connected?: boolean; readiness?: Readiness; delayMs?: number; faults?: Fault[]; screenshots?: number;
  /** Widgets made with Claude that the person adds now. */
  widgets?: { size: string; choice: string }[];
  /** Apps that take another size now, in bytes. */
  sizes?: Record<string, { app?: number; data?: number }>;
}

/** The screens by name, the dock first. A folder is its name and what is inside. */
export type Screens = (string | [string, string[]])[][];

/** A computer of its own, with two made-up iPhones. Only the first one starts on the cable. */
export class Desk {
  readonly name: string;
  readonly #http: APIRequestContext;

  constructor(name: string, http: APIRequestContext) {
    this.name = name;
    this.#http = http;
  }

  /** Asks the service directly, for what the page does not show. */
  async call<K extends Kind>(request: Asked<K>): Promise<Replies[K]> {
    const response = await this.#http.post(`/api/${this.name}/call`, { data: request });
    if (!response.ok()) throw new Error(`${request.type}: ${await response.text()}`);
    return (await response.json()) as Replies[K];
  }

  /** Makes something happen to an iPhone. The new faults take the place of the old ones. */
  async iphone(happening: Happening, number = 0): Promise<void> {
    const response = await this.#http.post(`/api/${this.name}/iphones/${number}`, { data: happening });
    expect(response.ok(), `the server took ${JSON.stringify(happening)}`).toBe(true);
  }

  /** Makes something happen to the account with the contacts. */
  async contacts(happening: { delayMs?: number; faults?: AccountFault[] }): Promise<void> {
    const response = await this.#http.post(`/api/${this.name}/contacts`, { data: happening });
    expect(response.ok(), `the server took ${JSON.stringify(happening)}`).toBe(true);
  }

  async settle(change: Partial<Settings>): Promise<void> {
    await this.call({ type: 'saveSettings', settings: { ...await this.call({ type: 'settings' }), ...change } });
  }

  /** Leaves an AI ready to be used, as the dialog of the key does. */
  async giveKey(key: string, model: string): Promise<void> {
    const { ai } = await this.call({ type: 'settings' });
    await this.settle({ ai: { ...ai, models: { ...ai.models, [ai.provider]: model } } });
    await this.call({ type: 'setAiKey', provider: ai.provider, key, keep: false });
  }

  /** Says that every app that may be removed was never opened, before the window is. */
  async neverUsed(): Promise<void> {
    const [device] = await this.call({ type: 'devices' });
    if (!device) throw new Error('There is no iPhone on the cable.');
    await this.call({ type: 'connect', id: device.id });
    const apps = await this.call({ type: 'cleanup' });
    await this.call({ type: 'setLastUses', uses: Object.fromEntries(apps.map(({ bundleId }) => [bundleId, { type: 'never' }])) });
  }

  /** What is on the iPhone, read again. It only works while the iPhone is open. */
  async screens(): Promise<Screens> {
    const { items, now } = await this.call({ type: 'refresh' });
    return byName(now.layout, new Map(items.map(({ id, name }) => [id, name])));
  }

  /** What the iPhone should have in the end if the draft is written now. */
  async proposed(): Promise<Screens> {
    const { items } = await this.call({ type: 'refresh' });
    const { after, comingBack } = await this.call({ type: 'propose' });
    return byName(after.layout, new Map([...items, ...comingBack].map(({ id, name }) => [id, name])));
  }
}

function byName({ dock, pages }: Layout, names: Map<string, string>): Screens {
  const nameOf = (id: string) => names.get(id) ?? id;
  const line = (entry: Entry): Screens[number][number] => (entry.type === 'item' ? nameOf(entry.id) : [entry.name, entry.pages.flat().map(nameOf)]);
  return [dock, ...pages].map((entries) => entries.map(line));
}
