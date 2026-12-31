import { scrollToScreen } from '../board/scroll';
import type { Translator } from '../i18n';
import { ask, openClaudePage, type ServiceError } from '../service';
import type { WidgetChange, WidgetRef, WidgetsView, WidgetView } from '../service/types';
import { modelOf, requestFor, type WidgetModelId } from '../widgets/models';
import { inTurn } from './draft';
import { find, itemKey } from './layout';
import { complain, say, toast } from './messages';
import { byId, see } from './phone';
import { get, type Maker, MAKER, patch, set, type State, texts, type WidgetAnswers } from './store';

/** Goes to another part of the way. The iPhone is read before the person leaves to add something to it. */
export function showMaker(view: Maker['view']): void {
  patch('maker', { view, problem: null, ...(view !== 'lab' && { plan: null, result: null }) });
  if (view === 'claude' || view === 'add') void mark();
}

export const closeMaker = (): void => { showMaker('closed'); };

/** Starts over with a model. What was written about another one does not serve. */
export function pickModel(model: WidgetModelId): void {
  patch('maker', { model, answers: { ...MAKER.answers, size: modelOf(model).size, language: texts().language }, written: null, copied: false, marked: false });
  showMaker('form');
}

export const answer = (change: Partial<WidgetAnswers>): void => patch('maker', ({ answers }) => ({ answers: { ...answers, ...change }, copied: false }));

/** The request as the person would copy it now. */
export const request = ({ maker: { model, answers, written } }: State): string => written ?? requestFor(model, answers);

export const rewrite = (written: string | null): void => patch('maker', { written, copied: false });

/** Copies the request. Where the system does not let it, the text is left selected for the keyboard. */
export async function copyRequest(field: HTMLTextAreaElement | null): Promise<void> {
  try {
    await navigator.clipboard.writeText(request(get()));
    patch('maker', { copied: true });
    toast(texts().t('wg.copied'));
  } catch {
    field?.focus();
    field?.select();
    toast(texts().t('wg.copyByHand'));
  }
}

export async function openClaude(): Promise<void> {
  try {
    await openClaudePage();
  } catch (problem) {
    complain(problem as ServiceError);
  }
}

let marking: Promise<void> | null = null;

/** Remembers the screens from before the new widget, once for each time that the person goes to add one. */
function mark(): Promise<void> {
  const { home, link, maker } = get();
  if (!home || link.type !== 'open' || maker.marked) return Promise.resolve();
  marking ??= inTurn(() => ask({ type: 'markWidgets' })).then((read) => {
    see(read);
    patch('maker', { marked: true });
  }).catch((problem: unknown) => { patch('maker', { problem: problem as ServiceError }); }).finally(() => { marking = null; });
  return marking;
}

/** Reads the same iPhone again and shows what is new there. Nothing that the person did here is lost. */
export async function findNew(): Promise<void> {
  if (get().maker.busy) return;
  patch('maker', { busy: true, problem: null });
  try {
    await marking;
    const { home, new: added, changed } = await inTurn(() => ask({ type: 'findWidgets' }));
    see(home);
    patch('maker', { view: 'found', found: { new: added, changed } });
    const [first] = added;
    if (first) showWidget(first);
    say(added.length ? texts().t('wg.foundT', { n: added.length }) : texts().t('wg.foundNone'));
  } catch (error) {
    const problem = error as ServiceError;
    // Without a reading from before, nothing tells what is new, and the person may still pick it from the list.
    patch('maker', { problem, ...(problem.code === 'widget.noBefore' && { marked: false }) });
  } finally {
    patch('maker', { busy: false });
  }
}

/** Ends the way with the widget found. The next one starts with a new reading. */
export function finishMaking(): void {
  set({ maker: MAKER });
}

/** Does on the made-up iPhone what the person would do with a finger. */
export async function addToDemo(): Promise<void> {
  const { answers: { size } } = get().maker;
  try {
    await mark();
    await ask({ type: 'addDemoWidget', size });
    toast(texts().t('wg.demoAdded'));
  } catch (problem) {
    complain(problem as ServiceError);
  }
}

/** Brings a widget into sight on the board. */
export function showWidget({ item }: WidgetRef): void {
  const layout = get().home?.draft.layout;
  const found = layout && find(layout, itemKey(item));
  if (!found) return;
  patch('board', { view: 'draft', folder: null, focus: itemKey(item) });
  if (typeof found.place === 'number') {
    const { place } = found;
    // After the board has drawn what was just read.
    setTimeout(() => { scrollToScreen(place); });
  }
}

export const sameWidget = (one: WidgetRef, other: WidgetRef): boolean => one.item === other.item && one.member === other.member;

const keepNames = (widgets: WidgetsView): void => set(({ home }) => ({ home: home && { ...home, widgets } }));

async function changeNames(change: () => Promise<WidgetsView>, said: string): Promise<void> {
  try {
    keepNames(await change());
    say(said);
  } catch (problem) {
    complain(problem as ServiceError);
  }
}

/** Gives a widget a name that only this computer knows. An empty one takes it away. */
export async function nameWidget({ at, nickname }: WidgetView, text: string): Promise<void> {
  const name = text.trim();
  if (name === (nickname ?? '')) return;
  if (name) await changeNames(() => ask({ type: 'nameWidget', widget: at, name }), texts().t('wg.named', { a: name }));
  else if (nickname) await forgetNickname(nickname);
}

/** Settles whose name it is, among widgets that look the same to the computer. */
export const settleDoubt = (widget: WidgetRef, name: string): Promise<void> =>
  changeNames(() => ask({ type: 'nameWidget', widget, name }), texts().t('wg.named', { a: name }));

export const forgetNickname = (name: string): Promise<void> => changeNames(() => ask({ type: 'forgetNickname', name }), texts().t('wg.forgot', { a: name }));

/** Where a widget is on the board, in words. */
export function whereIs({ home }: State, { item, member }: WidgetRef, { t }: Translator): string {
  const found = home && find(home.draft.layout, itemKey(item));
  if (!found) return t('wg.gone');
  const { place, index } = found;
  const cell = typeof place === 'number' ? home.draft.cells[place]?.[index] : null;
  const at = place === 'dock' ? t('g.dock') : cell ? t('wg.at', { n: place + 1, r: cell.row + 1, c: cell.column + 1 }) : t('g.screen', { n: place + 1 });
  return member === null ? at : t('wg.inStack', { a: at, i: member + 1 });
}

/** The name of the person, or the app and what is known about the kind of widget. */
export function titleOf({ app, claude, nickname }: WidgetView, { t }: Translator): string {
  return nickname ?? (claude ? t(`wg.claude.${claude}`) : app);
}

/** Shows what a change inside the widgets would give. Nothing is written before the yes. */
export async function planChange(change: WidgetChange): Promise<void> {
  if (get().maker.busy) return;
  patch('maker', { busy: true, problem: null, plan: null, result: null });
  try {
    const plan = await inTurn(() => ask({ type: 'planWidgetChange', change }));
    // A copy of a widget is not among what was read.
    set(({ items }) => ({ items: { ...items, ...byId(plan.items) } }));
    patch('maker', { plan });
  } catch (problem) {
    patch('maker', { problem: problem as ServiceError });
  } finally {
    patch('maker', { busy: false });
  }
}

export const dropPlan = (): void => patch('maker', { plan: null, problem: null, result: null });

/** Writes the change that the person has just seen, once. */
export async function writeChange(): Promise<void> {
  const { plan, busy } = get().maker;
  if (!plan || busy) return;
  patch('maker', { busy: true, problem: null });
  try {
    const result = await inTurn(() => ask({ type: 'writeWidgetChange', fingerprint: plan.fingerprint }));
    see(result.home);
    patch('maker', { plan: null, result });
  } catch (problem) {
    // It may have arrived. The yes was for one time, and the screens are read before another one.
    patch('maker', { plan: null, problem: problem as ServiceError });
  } finally {
    patch('maker', { busy: false });
  }
}
