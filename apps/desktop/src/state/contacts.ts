import { ask, type ServiceError } from '../service';
import type { ContactFields, ContactSettings, ContactsPlan, ContactsStep, ContactsView, ContactView, RepeatedView, TipPick, TipReason, TipView, TypedLogin } from '../service/types';
import { complain, say, toast } from './messages';
import { go } from './navigation';
import { saveSettings } from './settings';
import { type Contacts, CONTACTS, type ContactsJob, get, patch, set, texts, TIP_GROUPS, type TipFilter, type TipGroup, type WhoFilter } from './store';
import { oneByOne } from './turns';

/** The choices go one at a time, so that the answer of an older one never comes last. */
const inTurn = oneByOne();
const change = (part: Partial<Contacts> | ((contacts: Contacts) => Partial<Contacts>)) => { patch('contacts', part); };

/** Each account that is entered or read gets a number, and an answer to an older one is not wanted any more. */
let entered = 0;

/** Shows an account as the Rust side has it. */
function take(open: ContactsView): void {
  change(({ lost, chosen }) => ({
    open, lost: open.lostEdits.length ? open.lostEdits : lost, chosen: chosen.filter((id) => open.contacts.some((one) => one.id === id)),
  }));
}

/** Puts in their places the contacts that a choice changed. */
function merge(changed: ContactView[]): void {
  const byId = new Map(changed.map((contact) => [contact.id, contact]));
  change(({ open }) => (open ? { open: { ...open, contacts: open.contacts.map((contact) => byId.get(contact.id) ?? contact) } } : {}));
}

/** What the screen needs when the person comes to it. The account stays open while Griddo does. */
export async function openContacts(): Promise<void> {
  const { open, reading } = get().contacts;
  if (open || reading) return;
  const mine = entered;
  try {
    // The page may have been loaded again with an account open.
    const [account, door] = [await ask({ type: 'contacts' }), await ask({ type: 'contactsDoor' })];
    if (mine !== entered) return;
    change({ door });
    if (!account) return;
    take(account);
    change({ view: 'review' });
  } catch (problem) {
    complain(problem as ServiceError);
  }
}

/** Waits for an account to be read. When it is not, goes back to where the person was and says why. */
async function read(question: () => Promise<ContactsView>, back: Contacts['view']): Promise<void> {
  if (get().contacts.reading) return;
  entered += 1;
  const mine = entered;
  change({ reading: true, step: null, problem: null, lost: [], ai: 'idle' });
  try {
    const open = await question();
    if (mine !== entered) return;
    take(open);
    change({ reading: false, view: 'review', copies: null });
    if (get().step !== 'contacts') toast(texts().t('ct.t.read'), { label: texts().t('ct.see'), run: () => { go('contacts'); } });
  } catch (error) {
    if (mine !== entered) return;
    const problem = error as ServiceError;
    const { open } = get().contacts;
    change({ reading: false, view: open ? back : 'door', problem: open ? null : problem });
    if (open) complain(problem);
    else say(texts().failure(problem));
  }
}

/** Enters an account, or the one that was kept. The password goes straight to the Rust side and is not in this state. */
export async function enter(login: TypedLogin | null, keep: boolean): Promise<void> {
  change(({ door }) => ({ email: login?.email.trim() ?? door?.kept ?? '' }));
  await read(() => ask({ type: 'enterContacts', login, keep }), 'door');
}

export async function readAgain(): Promise<void> {
  const { open, reading, running } = get().contacts;
  if (!open || reading || running) return;
  change({ email: open.account, view: 'reading' });
  await read(() => ask({ type: 'readContacts' }), 'review');
}

/** Gives up on entering or reading. The person goes on at once, without waiting for an answer. */
export function stopReading(): void {
  if (!get().contacts.reading) return;
  entered += 1;
  change(({ open }) => ({ reading: false, view: open ? 'review' : 'door' }));
  void ask({ type: 'stopContacts' }).catch(() => undefined);
}

/** How many contacts the person wrote in and did not send yet. */
export const editedIn = ({ open }: Contacts): number => open?.contacts.filter(({ isEdited }) => isEdited).length ?? 0;

/** Leaves the account, asking first when something would be lost. */
export function askToLeave(): void {
  if (editedIn(get().contacts)) set({ dialog: 'contactsLeave' });
  else void leave();
}

export async function leave(): Promise<void> {
  if (get().contacts.running) return;
  set({ dialog: null });
  stopAi();
  entered += 1;
  try {
    await ask({ type: 'leaveContacts' });
    set({ contacts: CONTACTS });
    await openContacts();
  } catch (problem) {
    complain(problem as ServiceError);
  }
}

export const showContacts = (view: 'review' | 'run'): void => { change({ view, editing: null }); };

/* ---------- the suggestions ---------- */

const GROUPS: Record<TipReason, TipGroup> = {
  country: 'country', ninthDigit: 'ninthDigit', areaCode: 'areaCode', company: 'company', letters: 'name', spaces: 'name',
};
export const groupOf = (reason: TipReason): TipGroup => GROUPS[reason];
/** One line of the suggestions. Without a suggestion, it is what the person wrote. */
export interface Row { contact: ContactView; tip: TipView | null }
export type Groups = Record<(typeof TIP_GROUPS)[number], Row[]>;

/** Puts each suggestion in its group. What the person wrote takes the place of the suggestions of that contact. */
export function groupsOf(contacts: readonly ContactView[]): Groups {
  const groups: Record<TipGroup, Row[]> = { own: [], country: [], ninthDigit: [], areaCode: [], company: [], name: [], repeated: [] };
  for (const contact of contacts) {
    if (contact.isEdited) groups.own.push({ contact, tip: null });
    else for (const tip of contact.tips) groups[groupOf(tip.reason)].push({ contact, tip });
  }
  return groups;
}

export const isOn = ({ contact, tip }: Row): boolean => tip?.isOn ?? contact.isPicked;
export const picksOf = (rows: readonly Row[]): TipPick[] => rows.map(({ contact, tip }) => ({ contact: contact.id, tip: tip?.id ?? null }));

/** What each filter shows. What the person wrote is only with all the rest. */
export const FILTERS: Record<TipFilter, readonly TipGroup[]> = {
  all: [...TIP_GROUPS, 'repeated'], phones: ['country', 'ninthDigit', 'areaCode'], companies: ['company'], names: ['name'], repeated: ['repeated'],
};

/** With everything in sight the groups start closed, and the ones of a filter start open. */
export function filterTips(filter: TipFilter): void {
  change({ filter, unfolded: filter === 'all' ? [] : [...FILTERS[filter]] });
}
export const fold = (group: TipGroup): void => {
  change(({ unfolded }) => ({ unfolded: unfolded.includes(group) ? unfolded.filter((one) => one !== group) : [...unfolded, group] }));
};
export const foldAll = (): void => { change(({ unfolded }) => ({ unfolded: unfolded.length ? [] : [...FILTERS.all] })); };

export const showWho = (who: WhoFilter): void => { change({ who, chosen: [] }); };
export const look = (find: string): void => { change({ find }); };
export const pickContactCopy = (copy: string): void => { change({ copy }); };
export const showTab = (tab: Contacts['tab']): void => { change({ tab, find: '', chosen: [] }); };

/** Asks for something that changes some contacts, and shows how they are after it. */
async function changeSome(question: () => Promise<ContactView[]>): Promise<boolean> {
  try {
    merge(await inTurn(question));
    return true;
  } catch (problem) {
    complain(problem as ServiceError);
    return false;
  }
}

export const pick = (picks: TipPick[], isOn: boolean): Promise<boolean> => changeSome(() => ask({ type: 'pickTips', picks, isOn }));

/** Who would be written, with a yes of the person. */
export const willChange = ({ after, isEdited, isPicked }: ContactView): boolean => after !== null && (!isEdited || isPicked);

/** Keeps a choice about the contacts, and shows what it changes in the ones that are open. */
export async function changeContacts(choice: Partial<ContactSettings>): Promise<void> {
  if (!await saveSettings({ contacts: { ...get().settings.contacts, ...choice } })) return;
  const { open, running } = get().contacts;
  try {
    if (open && !running) {
      const now = await inTurn(() => ask({ type: 'contacts' }));
      if (now && get().contacts.open) take(now);
    }
    // Each server has its own password.
    if (!open && choice.address !== undefined) change({ door: await ask({ type: 'contactsDoor' }), problem: null });
  } catch (problem) {
    complain(problem as ServiceError);
  }
}

/* ---------- one contact, or the same company in many ---------- */

/** Opens a contact to be filled in, with this suggestion already in it. */
export async function edit(id: string, tip: string | null = null): Promise<void> {
  try {
    const fields = await inTurn(() => ask({ type: 'contactFields', id, tip }));
    change({ view: 'edit', editing: { id, fields }, back: id });
  } catch (problem) {
    complain(problem as ServiceError);
  }
}

/** It is here, and not in the form, so that nothing is lost when the person goes to another screen and comes back. */
export const fillIn = (fields: Partial<ContactFields>): void => {
  change(({ editing }) => (editing ? { editing: { ...editing, fields: { ...editing.fields, ...fields } } } : {}));
};

/** Takes in what the person wrote. Nothing goes to the account yet. */
export async function keepEdit(): Promise<void> {
  const { editing } = get().contacts;
  if (!editing) return;
  // Only something with a company can be one.
  const fields = { ...editing.fields, isCompany: editing.fields.isCompany && editing.fields.company.trim() !== '' };
  if (!await changeSome(async () => [await ask({ type: 'editContact', id: editing.id, fields })])) return;
  change(({ unfolded }) => ({ view: 'review', editing: null, unfolded: withOwn(unfolded) }));
}

/** Who was just edited, once: the keyboard goes back to that contact. */
export function takeBack(): string | null {
  const { back } = get().contacts;
  if (back !== null) change({ back: null });
  return back;
}

const withOwn = (unfolded: TipGroup[]): TipGroup[] => (unfolded.includes('own') ? unfolded : [...unfolded, 'own']);

export async function dropEdit(id: string): Promise<void> {
  if (await changeSome(async () => [await ask({ type: 'dropContactEdit', id })])) toast(texts().t('ct.t.dropped'));
}

export const choose = (ids: string[], isOn: boolean): void => {
  change(({ chosen }) => ({ chosen: isOn ? [...new Set([...chosen, ...ids])] : chosen.filter((id) => !ids.includes(id)) }));
};

export async function fillCompany(company: string): Promise<void> {
  const { chosen: ids } = get().contacts;
  if (!ids.length || !await changeSome(() => ask({ type: 'fillCompany', ids, company }))) return;
  change(({ unfolded }) => ({ chosen: [], unfolded: withOwn(unfolded) }));
  toast(texts().t('ct.t.filled', { n: ids.length }));
}

export function compare(compared: RepeatedView): void {
  change({ compared });
  set({ dialog: 'contactsCompare' });
}

/* ---------- companies found by the AI ---------- */

/** Shows what the AI would get. Nothing is sent. */
export async function askAboutAi(): Promise<void> {
  if (!get().ai.ready) { set({ dialog: 'key' }); return; }
  const { t } = texts();
  try {
    const question = await ask({ type: 'companyQuestion' });
    if (!question.names.length) { toast(t('ct.ai.nobody')); return; }
    change({ question });
    set({ dialog: 'contactsAi' });
  } catch (error) {
    const problem = error as ServiceError;
    complain(problem, problem.code === 'ai.keepsData' ? { label: t('ct.ai.choose'), run: () => { go('settings'); } } : null);
  }
}

let questions = 0;

export async function askAi(): Promise<void> {
  if (get().contacts.ai === 'asking') return;
  questions += 1;
  const mine = questions;
  set({ dialog: null });
  change({ ai: 'asking' });
  const isAwaited = () => mine === questions && get().contacts.ai === 'asking';
  try {
    const { contacts } = await ask({ type: 'askCompanies' });
    if (!isAwaited()) return;
    merge(contacts);
    change({ ai: 'asked' });
    toast(texts().t(contacts.length ? 'ct.ai.found' : 'ct.ai.none', { n: contacts.length }));
  } catch (error) {
    if (!isAwaited()) return;
    change({ ai: 'idle' });
    const problem = error as ServiceError;
    if (problem.code !== 'ai.cancelled') complain(problem);
  }
}

export function stopAi(): void {
  if (get().contacts.ai !== 'asking') return;
  change({ ai: 'idle' });
  void ask({ type: 'aiCancel' }).catch(() => undefined);
}

/* ---------- writing ---------- */

/** Asks for exactly what would be written, for the person to say yes or no. */
async function prepare(question: () => Promise<ContactsPlan>, about: Omit<ContactsJob, 'plan'>): Promise<void> {
  if (get().contacts.planning || get().contacts.running) return;
  change({ planning: true });
  try {
    const plan = await inTurn(question);
    change({ asked: { ...about, plan } });
    set({ dialog: 'contactsWrite' });
  } catch (problem) {
    complain(problem as ServiceError);
  }
  change({ planning: false });
}

export const planWriting = (): Promise<void> => prepare(() => ask({ type: 'planContacts' }), { type: 'write', copiedAt: null, from: 'review' });

export const planUndo = ({ id, createdAt }: { id: string; createdAt: string }, from: 'run' | 'copies'): Promise<void> =>
  prepare(() => ask({ type: 'planContactCopy', id }), { type: 'undo', copiedAt: createdAt, from });

/** How many contacts are as the person wanted. */
export const wellDone = ({ written }: Contacts): number => written?.fates.filter(({ type }) => type === 'changed' || type === 'adjusted').length ?? 0;

/** Writes what the person has just said yes to. It is never tried again by itself. */
export async function writeContacts(): Promise<void> {
  const { asked, running } = get().contacts;
  if (!asked || running) return;
  stopAi();
  set({ dialog: null });
  change({ view: 'run', job: asked, asked: null, running: true, change: null, stopping: false, written: null, problem: null, copies: null });
  try {
    const written = await ask({ type: 'writeContacts', fingerprint: asked.plan.fingerprint });
    if (written.now) take(written.now);
    change({ written });
  } catch (problem) {
    change({ problem: problem as ServiceError });
  }
  change({ running: false });
  tellTheEnd();
}

/** Who went to another screen, or only hears, learns that it is over. */
function tellTheEnd(): void {
  const { t } = texts();
  const { contacts, step } = get();
  const n = wellDone(contacts);
  const text = t(!n ? 'ct.done.none' : contacts.job?.type === 'undo' ? 'ct.done.undone' : 'ct.done.written', { n });
  if (step === 'contacts') say(text);
  else toast(text, { label: t('ct.see'), run: () => { go('contacts'); } });
}

/** Lets the contact of the moment end, and leaves the others alone. */
export function stopWriting(): void {
  if (!get().contacts.running) return;
  change({ stopping: true });
  void ask({ type: 'stopContacts' }).catch(() => undefined);
}

/** Follows what the Rust side does with the account. */
export function hearContacts(step: ContactsStep): void {
  const { reading, running, change: before } = get().contacts;
  if (step.type === 'writing') {
    if (!running) return;
    change({ change: step.step });
    if (step.step.type !== before?.type) say(texts().t(`ct.run.${step.step.type}`));
  } else if (reading) {
    // The password was taken, so there is nothing to correct at the door any more.
    change(step.type === 'entering' ? { step } : { step, view: 'reading' });
  }
}

/* ---------- copies ---------- */

export async function openContactCopies(): Promise<void> {
  try {
    const copies = await ask({ type: 'contactCopies' });
    change(({ copy }) => ({ view: 'copies', copies, copy: copies.copies.some((one) => one.copy.id === copy) ? copy : (copies.copies[0]?.copy.id ?? null) }));
  } catch (problem) {
    complain(problem as ServiceError);
  }
}
