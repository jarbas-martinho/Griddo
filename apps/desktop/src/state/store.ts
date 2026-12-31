import { useStore } from 'zustand';
import { createStore, type StoreApi } from 'zustand/vanilla';
import { preferredLanguage, translator, type Translator } from '../i18n';
import type { ServiceError } from '../service';
import type {
  About, AiPreview, AiView, BackupLook, BackupsView, ChangeStep, CleanupApp, CompanyQuestion, Condition, ContactCopies, ContactFields, ContactsDoor,
  ContactsPlan, ContactsStep, ContactsView, ContactsWritten, DetectedDevice, FoundWidgets, HealthHistory, HealthView, Home, ItemView, Language,
  LastUse, Layout, MediaFormat, MediaId, MediaKind, ModelChoice, PhotosExported, PhotosStep, PhotosView, PlanView, ProposalView, RemovalStep, Removed,
  RepeatedView, ScreensView, Settings, UsageReading, UsedApp, WidgetPlanView, Wishes, WriteStep, Written,
} from '../service/types';
import type { WidgetModelId } from '../widgets/models';

export const STEPS = ['connect', 'copy', 'usage', 'clean', 'screens', 'write'] as const;
/** These read the iPhone through the cable, whenever the person wants. */
export const LOOKS = ['photos', 'health'] as const;
export const EXTRA = ['copies', 'settings', 'help'] as const;
/** The contacts do not go through the cable, so they are not a step of it. */
export type StepId = (typeof STEPS)[number] | 'contacts' | (typeof LOOKS)[number] | (typeof EXTRA)[number];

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

/** What the AI read. The person may correct a date, or take it out. */
export type Reading = Omit<UsageReading, 'apps'> & { apps: (Omit<UsedApp, 'lastUse'> & { lastUse: LastUse | null })[] };

export interface Usage {
  /** `check` waits for the person to look at what the AI read, and `answers` is for the questions. */
  state: 'start' | 'pictures' | 'reading' | 'check' | 'answers';
  pictures: Picture[];
  /** Whether more of them are on the way to the table. */
  adding: boolean;
  /** Whether what the person takes on the iPhone arrives by itself. */
  watching: boolean;
  /** What already arrived that way, with the ones that the person took out. */
  taken: string[];
  read: Reading | null;
  /** The dates that the person changed, which another reading does not undo. */
  fixed: Record<string, LastUse | null>;
  problem: ServiceError | null;
  /** Answers given by hand to "Do you still use it?". */
  marks: Record<string, 'yes' | 'no'>;
}

export type CleanSort = 'name' | 'subject' | 'size' | 'last';

export interface Clean {
  /** Put on the list by the person, whether checked or not. */
  listed: string[];
  /** Checked by the person, whatever the date says. */
  on: string[];
  /** Unchecked by the person, and never checked again by itself. */
  off: string[];
  sort: CleanSort;
  down: boolean;
  /** What each app took up when the person chose the order. */
  sizes: Record<string, number>;
  state: 'list' | 'running' | 'done';
  plan: PlanView | null;
  /** What was known about the apps of the plan, and the space before it. After the removal the iPhone no longer tells. */
  queue: CleanupApp[];
  space: Condition | null;
  step: RemovalStep | null;
  stopping: boolean;
  problem: ServiceError | null;
  result: Removed | null;
  /** Whether something already left this iPhone since it was opened. */
  cleaned: boolean;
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
  /** Everything that the AI would get, for the person to read. */
  sent: AiPreview | null;
}

export interface Writing {
  /** Whether the draft came from a copy. */
  job: 'apply' | 'restore';
  /** Whether the copy put one more step in the draft, to be undone if the person gives up. */
  undoable: boolean;
  /** Whether the copy takes the place of changes that were in the draft and never got to the iPhone. */
  replaces: boolean;
  state: 'checking' | 'review' | 'running' | 'done' | 'failed';
  /** What would be written. Without one after the check, there is nothing to write or there is a problem. */
  proposal: ProposalView | null;
  step: WriteStep | null;
  problem: ServiceError | null;
  /** `null` in the end means that the iPhone already had the screens, or that they arrived without an answer. */
  result: Written | null;
  /** What reading the iPhone told about screens that were sent and got no answer. */
  arrived: 'all' | 'part' | 'none' | null;
  /** The copy with the screens from before the write. */
  before: string | null;
  /** Whether the screens show as a list. */
  list: boolean;
  /** Whether what came back from the App Library is in a folder of the draft, on the way to be written. */
  grouped: boolean;
  /** Whether something was written on this iPhone since it was opened. */
  written: boolean;
}

export interface Copies {
  view: BackupsView | null;
  picked: string | null;
  /** What each copy would give, or why it cannot be read. It is `null` while the answer is on its way. */
  looks: Record<string, BackupLook | ServiceError | null>;
  /** Why there is no list. */
  problem: ServiceError | null;
  /** Whether a copy is being made, which takes a while. Asking again would make another one. */
  saving: boolean;
}

/** The kinds of suggestion, one group for each. What the person wrote by hand comes first. */
export const TIP_GROUPS = ['own', 'country', 'ninthDigit', 'areaCode', 'company', 'name'] as const;
export type TipGroup = (typeof TIP_GROUPS)[number] | 'repeated';
export type TipFilter = 'all' | 'phones' | 'companies' | 'names' | 'repeated';
export type WhoFilter = 'all' | 'withoutCompany' | 'withCompany' | 'withoutPhone';

/** What the person is asked to say yes to. */
export interface ContactsJob {
  type: 'write' | 'undo';
  plan: ContactsPlan;
  /** The moment of the copy to go back to. */
  copiedAt: string | null;
  /** Where the person was when it started. */
  from: 'review' | 'run' | 'copies';
}

export interface Contacts {
  view: 'door' | 'reading' | 'review' | 'edit' | 'run' | 'copies';
  door: ContactsDoor | null;
  /** The e-mail that the person is entering with. */
  email: string;
  /** Whether an account is being entered or read. */
  reading: boolean;
  step: ContactsStep | null;
  /** Why the account did not open. */
  problem: ServiceError | null;
  open: ContactsView | null;
  /** Who changed in the account, which took away what the person had written. */
  lost: string[];
  tab: 'tips' | 'all';
  filter: TipFilter;
  who: WhoFilter;
  find: string;
  unfolded: TipGroup[];
  /** Chosen to get the same company. */
  chosen: string[];
  ai: 'idle' | 'asking' | 'asked';
  /** Everything that the AI would get, for the person to read. */
  question: CompanyQuestion | null;
  editing: { id: string; fields: ContactFields } | null;
  /** Who was just edited, which the keyboard goes back to. */
  back: string | null;
  compared: RepeatedView | null;
  /** Whether what would be written is being prepared. */
  planning: boolean;
  asked: ContactsJob | null;
  /** The one that the person said yes to. */
  job: ContactsJob | null;
  running: boolean;
  change: ChangeStep | null;
  stopping: boolean;
  /** `null` after the end means that nothing was written, and `problem` has the reason. */
  written: ContactsWritten | null;
  copies: ContactCopies | null;
  copy: string | null;
}

/** What the person says about the widget that they want. */
export interface WidgetAnswers {
  goal: string;
  size: string;
  language: Language;
  look: WidgetLook;
  sample: string;
  action: string;
  /** What fills the blanks of the model, such as the name of the event. */
  blanks: Record<string, string>;
}
export const WIDGET_LOOKS = ['auto', 'light', 'dark', 'contrast'] as const;
export type WidgetLook = (typeof WIDGET_LOOKS)[number];

/** The way from an idea to a widget made with Claude in its place. */
export interface Maker {
  /** `list` has the widgets of now, and `lab` what only the made-up iPhone takes. */
  view: 'closed' | 'models' | 'form' | 'claude' | 'add' | 'found' | 'list' | 'lab';
  model: WidgetModelId;
  answers: WidgetAnswers;
  /** The request in the words of the person, once they changed it by hand. */
  written: string | null;
  copied: boolean;
  /** Whether the screens from before the new widget are known. */
  marked: boolean;
  busy: boolean;
  found: Omit<FoundWidgets, 'home'> | null;
  problem: ServiceError | null;
  /** What a change inside the widgets would give, waiting for a yes. */
  plan: WidgetPlanView | null;
  result: Written | null;
}

export type PhotoTab = 'all' | 'repeated' | 'videos' | 'screenshots';
export interface PhotoFilter {
  kind: MediaKind | 'all';
  format: MediaFormat | 'all';
  /** From when and until when, such as `2026-10-05`, or nothing. */
  from: string;
  to: string;
  /** The smallest one to show, in megabytes. */
  least: number;
}

export interface Photos {
  view: PhotosView | null;
  /** What is being done with them. */
  doing: 'analyzing' | 'comparing' | 'exporting' | null;
  step: PhotosStep | null;
  stopping: boolean;
  problem: ServiceError | null;
  tab: PhotoTab;
  filter: PhotoFilter;
  /** How many pages show. */
  pages: number;
  picked: ReadonlySet<MediaId>;
  /** Small pictures, only while the app is open. `null` when there is none. */
  previews: Record<MediaId, string | null>;
  /** Whether what makes one thing with a photo goes along with it. */
  withTheRest: boolean;
  /** Whether a list of what was copied may stay in the folder. */
  keepList: boolean;
  result: PhotosExported | null;
}

export interface Health {
  view: HealthView | null;
  history: HealthHistory | null;
  measuring: boolean;
  stopping: boolean;
  problem: ServiceError | null;
}

export interface Toast {
  id: number;
  text: string;
  action: { label: string; run: () => void } | null;
}

export type DialogId = 'key' | 'clean' | 'sent' | 'licenses' | 'contactsWrite' | 'contactsAi' | 'contactsCompare' | 'contactsLeave';

/** Everything about one iPhone. It starts again when another one is opened. */
export interface OneIphone {
  home: Home | null;
  items: Record<string, ItemView>;
  condition: Condition | null;
  /** The installed apps, as candidates to leave. */
  apps: CleanupApp[] | null;
  /** Whether the size of what is inside of the apps is still being asked for. */
  measuring: boolean;
  wishes: Wishes;
  /** What the person works with, in their own words. */
  work: string;
  /** Whether the person said that there is a complete backup of the iPhone, which Griddo does not make. */
  fullBackup: boolean;
  board: Board;
  usage: Usage;
  clean: Clean;
  suggestion: Suggestion;
  writing: Writing;
  copies: Copies;
  photos: Photos;
  health: Health;
}

export interface State extends OneIphone {
  about: About;
  settings: Settings;
  ai: AiView;
  /** The models of the provider in use, once it was asked. */
  models: ModelChoice[] | null;
  /** The keys that last until the program closes, because the person did not want them kept. */
  passing: string[];
  step: StepId;
  link: Link;
  contacts: Contacts;
  maker: Maker;
  dialog: DialogId | null;
  toast: Toast | null;
  /** Read aloud by screen readers. */
  spoken: string;
}

/** What has to be known before anything is drawn. */
export type Boot = Pick<State, 'about' | 'settings' | 'ai'>;

const BOARD: Board = { view: 'draft', zoom: 1, find: '', folder: null, renaming: false, picked: [], menu: null, drag: null, focus: null };
const USAGE: Usage = { state: 'start', pictures: [], adding: false, watching: false, taken: [], read: null, fixed: {}, problem: null, marks: {} };
export const CLEAN: Clean = { listed: [], on: [], off: [], sort: 'last', down: true, sizes: {}, state: 'list', plan: null, queue: [], space: null, step: null, stopping: false, problem: null, result: null, cleaned: false };
export const SUGGESTION: Suggestion = { by: 'rules', words: '', state: 'idle', problem: null, summary: '', forgotten: [], before: null, sent: null };
export const WRITING: Writing = { job: 'apply', undoable: false, replaces: false, state: 'review', proposal: null, step: null, problem: null, result: null, arrived: null, before: null, list: false, grouped: false, written: false };
const COPIES: Copies = { view: null, picked: null, looks: {}, problem: null, saving: false };

export const PHOTO_FILTER: PhotoFilter = { kind: 'all', format: 'all', from: '', to: '', least: 0 };
export const PHOTOS: Photos = { view: null, doing: null, step: null, stopping: false, problem: null, tab: 'all', filter: PHOTO_FILTER, pages: 1, picked: new Set(), previews: {}, withTheRest: true, keepList: false, result: null };
export const HEALTH: Health = { view: null, history: null, measuring: false, stopping: false, problem: null };
export const MAKER: Maker = {
  view: 'closed', model: 'morning', answers: { goal: '', size: 'medium', language: 'pt-BR', look: 'auto', sample: '', action: '', blanks: {} }, written: null, copied: false,
  marked: false, busy: false, found: null, problem: null, plan: null, result: null,
};

export const CONTACTS: Contacts = {
  view: 'door', door: null, email: '', reading: false, step: null, problem: null, open: null, lost: [], tab: 'tips', filter: 'all', who: 'all', find: '', unfolded: [], chosen: [],
  ai: 'idle', question: null, editing: null, back: null, compared: null, planning: false, asked: null, job: null, running: false, change: null, stopping: false, written: null,
  copies: null, copy: null,
};

export const noIphone = (ai: AiView): OneIphone => ({
  home: null, items: {}, condition: null, apps: null, measuring: false, wishes: { dock: [], daily: [], work: [] }, work: '', fullBackup: false,
  board: BOARD, usage: USAGE, clean: CLEAN, suggestion: { ...SUGGESTION, by: ai.ready ? 'ai' : 'rules' }, writing: WRITING, copies: COPIES, photos: PHOTOS, health: HEALTH,
});

let store: StoreApi<State> | undefined;

/** Starts the state. It happens once, or once for each test. */
export function open(boot: Boot): void {
  store = createStore<State>(() => ({
    ...boot, ...noIphone(boot.ai), models: null, passing: [], step: 'connect', link: { type: 'searching', problem: null }, contacts: CONTACTS, maker: MAKER, dialog: null, toast: null, spoken: '',
  }));
}

function opened(): StoreApi<State> {
  if (!store) throw new Error('the state was not started');
  return store;
}

export const get = (): State => opened().getState();
export const set = (change: Partial<State> | ((state: State) => Partial<State>)): void => opened().setState(change);

type Part = 'board' | 'usage' | 'clean' | 'suggestion' | 'writing' | 'copies' | 'wishes' | 'contacts' | 'maker' | 'photos' | 'health';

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
