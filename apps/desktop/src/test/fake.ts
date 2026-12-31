import { connectBridge, ServiceError } from '../service';
import type { Bridge } from '../service/bridge';
import type {
  About, Aftermath, AiView, Cell, CleanupApp, DetectedDevice, DraftView, Entry, Home, ItemView, Layout, Replies, ScreensView, ServiceEvent, ServiceRequest, Settings,
} from '../service/types';
import { open } from '../state/store';

type Kind = ServiceRequest['type'];
type Answers = { [K in Kind]?: Replies[K] | ((request: Extract<ServiceRequest, { type: K }>) => Replies[K] | Promise<Replies[K]>) };

export const failure = (code: string, detail = '') => new ServiceError({ code, detail });

export const SETTINGS: Settings = {
  language: 'pt-BR',
  theme: 'system',
  reduceMotion: true,
  organize: { style: 'routine', keepFolders: false, smallestFolder: 2 },
  cleanup: { unusedDays: 21, offloaded: true },
  protections: { bundleIds: [], words: [] },
  patience: { reads: 20, waitMs: 500 },
  cable: { address: '', detectionSeconds: 5, requestSeconds: 30, pairingSeconds: 60, appsSeconds: 60, removalSeconds: 120, writeReplySeconds: 5 },
  pictures: { longestSide: 1600, most: 10, fromIphone: true, lookSeconds: 2 },
  photos: { pieceKb: 1024, largeVideoMb: 100, previewMb: 8, page: 60 },
  health: { keepHistory: false, keepDays: 365, batch: 10 },
  contacts: { region: 'BR', areaCode: '', address: '', timeoutSeconds: 30, batch: 50, reads: 5, waitMs: 1000 },
  ai: { provider: 'one', models: {}, modelsForPeople: {}, addresses: {}, effort: 'medium', maxOutputTokens: 16000, timeoutSeconds: 300 },
};

export const AI: AiView = {
  providers: [
    { id: 'one', name: 'One', company: 'One Company', protocol: 'openAi', address: 'https://one.example', keyPage: 'https://one.example/keys', needsKey: true, model: 'model-1', modelForPeople: null, keepers: [] },
    { id: 'here', name: 'Here', company: null, protocol: 'openAi', address: 'http://localhost:1/v1', keyPage: null, needsKey: false, model: null, modelForPeople: null, keepers: [] },
  ],
  provider: 'one', model: 'model-1', hasKey: false, canKeepKey: true, ready: false,
};

export const iphone = (change: Partial<DetectedDevice> = {}): DetectedDevice => ({ id: 'A', connection: 'usb', readiness: 'ready', name: 'iPhone A', ...change });

export const ABOUT: About = {
  version: '1.2.3',
  grid: {
    columns: 4, rows: 6, dockCapacity: 4, maxPages: 15, folderColumns: 3, folderRows: 3, folderMaxPages: 15,
    widgetSpans: { small: { columns: 2, rows: 2 }, medium: { columns: 4, rows: 2 }, large: { columns: 4, rows: 4 }, extraLarge: { columns: 4, rows: 6 } },
  },
  settingsLost: false,
};

const item = (id: string): Entry => ({ type: 'item', id });
/** `'mail'` is an app and `['Work', 'mail', 'notes']` is a folder. */
type Sketch = string | [string, ...string[]];
const entry = (sketch: Sketch): Entry => {
  if (typeof sketch === 'string') return item(sketch);
  const [name, ...items] = sketch;
  return { type: 'folder', id: `${name}#1`, name, pages: [items] };
};
export const layoutOf = (dock: Sketch[], ...pages: Sketch[][]): Layout => ({ dock: dock.map(entry), pages: pages.map((page) => page.map(entry)) });

const cellsOf = ({ pages }: Layout): (Cell | null)[][] =>
  pages.map((page) => page.map((_, place) => ({ column: place % 4, row: Math.floor(place / 4), span: { columns: 1, rows: 1 } })));
export const viewOf = (layout: Layout): ScreensView => ({ layout, cells: cellsOf(layout) });
export const draftOf = (layout: Layout, change: Partial<DraftView> = {}): DraftView => ({ ...viewOf(layout), changed: false, canUndo: false, canRedo: false, ...change });

const app = (id: string): ItemView => ({ id, kind: 'app', name: id.charAt(0).toUpperCase() + id.slice(1), size: 'icon', span: { columns: 1, rows: 1 }, icon: `com.example.${id}`, offloaded: false });

export const COPY: NonNullable<Home['copy']> = {
  id: 'copy-1', createdAt: '2026-12-24T12:00:00Z', reason: 'opened', deviceName: 'iPhone A', productType: 'iPhone17,1', iosVersion: '27.3',
  contents: { screens: 2, folders: 1, apps: 6, webClips: 0, widgets: 0 }, sha256: '00',
};

/** An iPhone with two screens and one folder. */
export function homeOf(change: Partial<Home> = {}, layout = layoutOf(['phone'], ['mail', 'maps', ['Play', 'chess', 'cards']], ['bank'])): Home {
  const ids = [...layout.dock, ...layout.pages.flat()].flatMap((place) => (place.type === 'item' ? [place.id] : place.pages.flat()));
  return {
    device: { id: 'A', connection: 'usb', name: 'iPhone A', productType: 'iPhone17,1', iosVersion: '27.3' },
    grid: ABOUT.grid,
    items: ids.map(app), library: [], now: viewOf(layout), draft: draftOf(layout), copy: COPY, aftermath: null,
    widgets: { widgets: [], doubts: [], canChange: false }, ...change,
  };
}

/** What an iPhone did by itself with new screens: nothing, unless a test says so. */
export const aftermathOf = (change: Partial<Aftermath> = {}): Aftermath => ({ missing: [], unexpected: [], cameBack: [], adjusted: [], reset: [], widgets: [], ...change });

/** What is asked for behind the scenes whenever an iPhone opens. */
const QUIET: Answers = {
  condition: { batteryPercent: null, totalBytes: null, freeBytes: null },
  guessWishes: { dock: [], daily: [], work: [] },
  cleanup: [],
  firstScreen: null,
  newPicture: null,
  backups: { folder: '/copies', backups: [COPY], unreadable: [] },
  measureData: {},
};

/** A Rust side that answers what the test says and remembers what it was asked. */
export class FakeService implements Bridge {
  readonly asked: ServiceRequest[] = [];
  answers: Answers;
  #handlers = new Set<(event: ServiceEvent) => void>();
  #closing = new Set<() => void>();

  constructor(answers: Answers = {}) {
    this.answers = { ...QUIET, ...answers };
    connectBridge(this);
    open({ about: ABOUT, settings: SETTINGS, ai: AI });
  }

  // The bridge promises an answer even when the test has none.
  // eslint-disable-next-line @typescript-eslint/require-await
  async ask(request: ServiceRequest): Promise<unknown> {
    this.asked.push(request);
    const answer = this.answers[request.type] as unknown;
    if (answer === undefined) throw new Error(`the test has no answer for ${request.type}`);
    if (answer instanceof ServiceError) throw answer;
    return typeof answer === 'function' ? (answer as (request: ServiceRequest) => unknown)(request) : answer;
  }

  listen(handler: (event: ServiceEvent) => void) {
    this.#handlers.add(handler);
    return () => this.#handlers.delete(handler);
  }

  tell(event: ServiceEvent) {
    for (const handler of this.#handlers) handler(event);
  }

  onCloseRefused(handler: () => void) {
    this.#closing.add(handler);
    return () => this.#closing.delete(handler);
  }

  /** The person tried to close the window while the iPhone was being changed. */
  refuseClose() {
    for (const handler of this.#closing) handler();
  }

  /** The requests of one kind, in order. */
  requests<K extends Kind>(kind: K) {
    return this.asked.filter((request): request is Extract<ServiceRequest, { type: K }> => request.type === kind);
  }

  openKeyPage() {
    return Promise.resolve();
  }

  openCopiesFolder() {
    return Promise.resolve();
  }

  openContactCopiesFolder() {
    return Promise.resolve();
  }

  openPasswordPage() {
    return Promise.resolve();
  }

  openClaudePage() {
    return Promise.resolve();
  }

  /** The folder that the person picks, or `null` for one who gives up. */
  folder: string | null = '/photos';

  chooseExportFolder() {
    return Promise.resolve(this.folder);
  }
}

/** A failure to be thrown instead of an answer. */
export const fails = (code: string) => () => { throw failure(code); };

/** Lets everything that was asked for be answered. */
export const settle = () => new Promise((resolve) => { setTimeout(resolve, 0); });

/** An installed app without anything known about its use. */
export const installed = (name: string, change: Partial<CleanupApp> = {}): CleanupApp => ({
  bundleId: `com.example.${name}`, name: name.charAt(0).toUpperCase() + name.slice(1), subject: 'Outros', offloaded: false,
  appBytes: 100e6, dataBytes: null, widgets: 0, lastUse: null, protection: null, idle: change.suggestion ?? null, suggestion: null, ...change,
});
