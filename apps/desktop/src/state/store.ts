import { useStore } from 'zustand';
import { createStore, type StoreApi } from 'zustand/vanilla';
import { preferredLanguage, translator, type Translator } from '../i18n';
import type { ServiceError } from '../service';
import type {
  AiView, BackupLook, BackupsView, CleanupApp, Condition, DetectedDevice, Home, ItemView, Layout, PlanView, ProposalView,
  RemovalStep, Removed, ScreensView, Settings, UsageReading, Wishes, Written, WriteStep,
} from '../service/types';

export const STEPS = ['connect', 'copy', 'usage', 'clean', 'screens', 'write'] as const;
export const EXTRA = ['copies', 'settings', 'help'] as const;
export type StepId = (typeof STEPS)[number] | (typeof EXTRA)[number];

/** How far the computer got with the iPhone on the cable. */
export type Link =
  | { type: 'searching'; problem: ServiceError | null }
  | { type: 'choosing'; devices: DetectedDevice[] }
  | { type: 'locked'; device: DetectedDevice }
  /** The iPhone has to trust this computer. It only asks its owner after the person says so here. */
  | { type: 'asking'; device: DetectedDevice; asked: boolean }
  | { type: 'opening'; device: DetectedDevice }
  | { type: 'failed'; device: DetectedDevice; problem: ServiceError }
  | { type: 'open' };

/** What the item under the pointer would become part of. */
export type Target =
  | { type: 'insert'; place: number | 'dock'; index: number }
  | { type: 'folder'; key: string }
  | { type: 'inside'; folder: string; page: number; index: number }
  | { type: 'new' }
  | { type: 'chip'; screen: number }
  | { type: 'full'; place: number | 'dock' | 'new'; why: string };

export interface Drag {
  /** Keys of what is being carried. The first one is under the pointer. */
  keys: string[];
  target: Target | null;
  /** How the screens would be. The carried things show as gaps. */
  preview: ScreensView | null;
  unit: number;
  width: number;
  height: number;
}

export interface Board {
  view: 'draft' | 'now';
  zoom: number;
  find: string;
  folder: string | null;
  /** Whether the name of the open folder is being written. */
  renaming: boolean;
  picked: string[];
  menu: { keys: string[]; screen: number | null; x: number; y: number } | null;
  drag: Drag | null;
  /** Key of the one that the keyboard goes to. */
  focus: string | null;
}

export interface Picture {
  id: string;
  name: string;
  base64: string;
  /** Ready to be drawn. */
  source: string;
}

export interface Usage {
  /** `check` waits for the person to look at what the AI read, and `answers` is for the questions. */
  state: 'start' | 'pictures' | 'reading' | 'check' | 'answers';
  pictures: Picture[];
  /** What the AI read. The person may correct it before it is used. */
  read: UsageReading | null;
  problem: ServiceError | null;
  /** Answers given by hand to "Do you still use it?". */
  marks: Record<string, 'yes' | 'no'>;
}

export type CleanSort = 'name' | 'subject' | 'size' | 'last';

export interface Clean {
  /** Suggested, and taken off the list by the person. */
  off: string[];
  /** Not suggested, and put on the list by the person. */
  added: string[];
  sort: CleanSort;
  down: boolean;
  state: 'list' | 'running' | 'done';
  plan: PlanView | null;
  step: RemovalStep | null;
  stopping: boolean;
  problem: ServiceError | null;
  result: Removed | null;
}

export interface Suggestion {
  by: 'rules' | 'ai';
  /** What the person asks for, in their own words. */
  words: string;
  /** `ready` means that it is on the board, waiting to be kept or dropped. */
  state: 'idle' | 'thinking' | 'ready' | 'failed';
  problem: ServiceError | null;
  /** What the AI says that it did. */
  summary: string;
  /** What the AI left out, which went to the end. */
  forgotten: string[];
  /** The draft from before, or `null` when nothing changed. */
  before: Layout | null;
}

export interface Writing {
  /** Whether the draft came from a copy. */
  job: 'apply' | 'restore';
  state: 'review' | 'running' | 'done' | 'failed';
  proposal: ProposalView | null;
  step: WriteStep | null;
  problem: ServiceError | null;
  result: Written | null;
  list: boolean;
  /** Whether something was written on this iPhone since it was opened. */
  written: boolean;
}

export interface Copies {
  view: BackupsView | null;
  picked: string | null;
  looks: Record<string, BackupLook>;
  problem: ServiceError | null;
}

export interface Toast {
  id: number;
  text: string;
  action: { label: string; run: () => void } | null;
}

export type DialogId = 'key' | 'clean' | 'restore' | 'sent';

/** Everything about one iPhone. It starts again when another one is opened. */
export interface OneIphone {
  home: Home | null;
  items: Record<string, ItemView>;
  condition: Condition | null;
  wallpaper: string | null;
  /** The installed apps, as candidates to leave. */
  apps: CleanupApp[] | null;
  wishes: Wishes;
  /** What the person works with, in their own words. */
  work: string;
  board: Board;
  usage: Usage;
  clean: Clean;
  suggestion: Suggestion;
  writing: Writing;
  copies: Copies;
}

export interface State extends OneIphone {
  version: string;
  settings: Settings;
  ai: AiView;
  step: StepId;
  link: Link;
  dialog: DialogId | null;
  toast: Toast | null;
  /** Read aloud by screen readers. */
  spoken: string;
}

/** What has to be known before anything is drawn. */
export type Boot = Pick<State, 'version' | 'settings' | 'ai'>;

const BOARD: Board = { view: 'draft', zoom: 1, find: '', folder: null, renaming: false, picked: [], menu: null, drag: null, focus: null };
const USAGE: Usage = { state: 'start', pictures: [], read: null, problem: null, marks: {} };
export const CLEAN: Clean = { off: [], added: [], sort: 'last', down: true, state: 'list', plan: null, step: null, stopping: false, problem: null, result: null };
export const SUGGESTION: Suggestion = { by: 'rules', words: '', state: 'idle', problem: null, summary: '', forgotten: [], before: null };
export const WRITING: Writing = { job: 'apply', state: 'review', proposal: null, step: null, problem: null, result: null, list: false, written: false };
const COPIES: Copies = { view: null, picked: null, looks: {}, problem: null };

export const noIphone = (ai: AiView): OneIphone => ({
  home: null, items: {}, condition: null, wallpaper: null, apps: null, wishes: { dock: [], daily: [], work: [] }, work: '',
  board: BOARD, usage: USAGE, clean: CLEAN, suggestion: { ...SUGGESTION, by: ai.ready ? 'ai' : 'rules' }, writing: WRITING, copies: COPIES,
});

let store: StoreApi<State> | undefined;

/** Starts the state. It happens once, or once for each test. */
export function open(boot: Boot): void {
  store = createStore<State>(() => ({
    ...boot, ...noIphone(boot.ai), step: 'connect', link: { type: 'searching', problem: null }, dialog: null, toast: null, spoken: '',
  }));
}

function opened(): StoreApi<State> {
  if (!store) throw new Error('the state was not started');
  return store;
}

export const get = (): State => opened().getState();
export const set = (change: Partial<State> | ((state: State) => Partial<State>)): void => opened().setState(change);

type Part = 'board' | 'usage' | 'clean' | 'suggestion' | 'writing' | 'copies' | 'wishes';

/** Changes some fields of one part of the state. */
export function patch<P extends Part>(part: P, change: Partial<State[P]> | ((value: State[P]) => Partial<State[P]>)): void {
  set((state) => ({ [part]: { ...state[part], ...(typeof change === 'function' ? change(state[part]) : change) } }));
}

export const useApp = <T>(select: (state: State) => T): T => useStore(opened(), select);

const words = ({ settings }: State): Translator => translator(settings.language ?? preferredLanguage(navigator.languages));

/** The texts in the language of the person, for a component. */
export const useTexts = (): Translator => useApp(words);
/** The same, outside of a component. */
export const texts = (): Translator => words(get());
