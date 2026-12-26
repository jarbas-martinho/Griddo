import { beforeEach, describe, expect, test } from 'vitest';
import type { ContactsPlan, ContactsView, ContactsWritten } from '../service/types';
import { accountOf, contactOf, entryOf, fieldsOf, tipOf } from '../test/contacts';
import { AI, fails, FakeService, SETTINGS, settle } from '../test/fake';
import {
  askAboutAi, askAi, askToLeave, changeContacts, choose, dropEdit, edit, enter, fillCompany, fillIn, filterTips, fold, foldAll, groupsOf, isOn, keepEdit, leave, openContactCopies,
  openContacts, picksOf, planUndo, planWriting, readAgain, showWho, stopAi, stopReading, stopWriting, takeBack, wellDone, willChange, writeContacts,
} from './contacts';
import { get, set } from './store';
import { explainRefusedClose, listenToWork } from './work';

const LOGIN = { email: ' lia@example.com ', password: 'abcd-efgh-ijkl-mnop' };
const PLAN: ContactsPlan = {
  fingerprint: 'yes-1', gone: 0,
  contacts: [{ id: 'bia', name: 'Bia Prado', before: fieldsOf({ first: 'Bia' }), after: fieldsOf({ first: 'Bia', phones: [entryOf('+55 61 90000-0012')] }) }],
};
const COPY = { id: 'copy-1', createdAt: '2026-12-26T18:00:00Z', cards: 1, sha256: '00' };
const written = (change: Partial<ContactsWritten> = {}): ContactsWritten => ({ fates: [{ type: 'changed' }], copy: COPY, stoppedBy: null, now: accountOf({ copies: 1 }), ...change });
/** An answer that comes only when the test says so. */
function later<T>() {
  let give: (value: T) => void = () => undefined;
  let refuse: (problem: unknown) => void = () => undefined;
  const answer = new Promise<T>((resolve, reject) => { give = resolve; refuse = reject; });
  return { answer, give, refuse };
}

let service: FakeService;
const contacts = () => get().contacts;
const toastText = () => get().toast?.text;

beforeEach(() => {
  service = new FakeService({
    contacts: null, contactsDoor: { kept: null, canKeep: true }, enterContacts: accountOf(), readContacts: accountOf(), leaveContacts: null, stopContacts: null, aiCancel: null,
    saveSettings: ({ settings }) => settings, planContacts: PLAN, planContactCopy: PLAN, writeContacts: written(),
  });
  set({ step: 'contacts' });
});

const inside = async (view: ContactsView = accountOf()) => {
  service.answers.enterContacts = view;
  await enter(LOGIN, true);
};

describe('the door', () => {
  test('knows the account that is kept on this computer', async () => {
    service.answers.contactsDoor = { kept: 'lia@example.com', canKeep: true };
    await openContacts();
    expect(contacts()).toMatchObject({ view: 'door', door: { kept: 'lia@example.com' }, open: null });
    await enter(null, true);
    expect(service.requests('enterContacts')).toEqual([{ type: 'enterContacts', login: null, keep: true }]);
    expect(contacts()).toMatchObject({ view: 'review', email: 'lia@example.com', reading: false });
  });

  test('finds an account that was already open, and asks for it only once', async () => {
    service.answers.contacts = accountOf();
    await openContacts();
    expect(contacts()).toMatchObject({ view: 'review', open: { account: 'lia@example.com' } });
    await openContacts();
    expect(service.requests('contacts')).toHaveLength(1);
  });

  test('gives the password to the Rust side and never keeps it', async () => {
    await inside();
    expect(service.requests('enterContacts')[0]).toMatchObject({ login: LOGIN, keep: true });
    expect(JSON.stringify(get())).not.toContain(LOGIN.password);
  });

  test('says why nobody could enter, and may be tried again', async () => {
    service.answers.enterContacts = fails('account.wrongPassword');
    await enter(LOGIN, false);
    expect(contacts()).toMatchObject({ view: 'door', reading: false, problem: { code: 'account.wrongPassword' } });
    expect(get().spoken).toContain('A Apple não aceitou');
    await inside();
    expect(contacts()).toMatchObject({ view: 'review', problem: null });
  });

  test('is left at once when the person gives up, and a late answer changes nothing', async () => {
    const { answer, give } = later<ContactsView>();
    service.answers.enterContacts = () => answer;
    const entering = enter(LOGIN, true);
    stopReading();
    expect(contacts()).toMatchObject({ view: 'door', reading: false });
    expect(service.requests('stopContacts')).toHaveLength(1);
    give(accountOf());
    await entering;
    expect(contacts().open).toBeNull();
  });

  test('tells who went to another screen that the contacts are there', async () => {
    set({ step: 'settings' });
    await inside();
    expect(toastText()).toBe('Os contatos foram lidos.');
    get().toast?.action?.run();
    expect(get().step).toBe('contacts');
  });
});

describe('an account that is read', () => {
  test('shows how far it is, only while it is read', async () => {
    const stop = listenToWork();
    const { answer, give } = later<ContactsView>();
    service.answers.enterContacts = () => answer;
    const entering = enter(LOGIN, true);
    service.tell({ type: 'contacts', step: { type: 'entering' } });
    expect(contacts()).toMatchObject({ view: 'door', step: { type: 'entering' } });
    service.tell({ type: 'contacts', step: { type: 'reading', number: 5, total: 9 } });
    expect(contacts()).toMatchObject({ view: 'reading', step: { number: 5 } });
    give(accountOf());
    await entering;
    service.tell({ type: 'contacts', step: { type: 'looking' } });
    expect(contacts().view).toBe('review');
    stop();
  });

  test('stays as it was when it cannot be read again', async () => {
    await inside();
    service.answers.readContacts = fails('account.unreachable');
    await readAgain();
    expect(contacts()).toMatchObject({ view: 'review', open: { account: 'lia@example.com' }, problem: null });
    expect(toastText()).toContain('Não foi possível falar com o iCloud');
  });

  test('keeps saying who lost what was written, until it is read again', async () => {
    await inside();
    service.answers.readContacts = accountOf({ lostEdits: ['Bia Prado'] });
    await readAgain();
    expect(contacts().lost).toEqual(['Bia Prado']);
    service.answers.contacts = accountOf();
    await changeContacts({ areaCode: '61' });
    expect(contacts().lost).toEqual(['Bia Prado']);
    service.answers.readContacts = accountOf();
    await readAgain();
    expect(contacts().lost).toEqual([]);
  });
});

describe('leaving', () => {
  test('forgets everything and goes back to the door', async () => {
    await inside();
    askToLeave();
    await settle();
    expect(service.requests('leaveContacts')).toHaveLength(1);
    expect(contacts()).toMatchObject({ view: 'door', open: null, email: '' });
  });

  test('asks first when something that was written would be lost', async () => {
    await inside(accountOf({ contacts: [contactOf('Bia Prado', { isEdited: true, isPicked: true })] }));
    askToLeave();
    expect(get().dialog).toBe('contactsLeave');
    expect(service.requests('leaveContacts')).toHaveLength(0);
    await leave();
    expect(get().dialog).toBeNull();
    expect(contacts().open).toBeNull();
  });
});

describe('the suggestions', () => {
  test('go in groups, and what was written by hand takes their place', () => {
    const mixed = contactOf('Davi Reis', { tips: [tipOf({ id: 'a', reason: 'letters' }), tipOf({ id: 'b', reason: 'spaces', isOn: false })] });
    const own = contactOf('Nina Couto', { isEdited: true, isPicked: true, tips: [tipOf()] });
    const groups = groupsOf([mixed, own]);
    expect(groups.name.map(({ tip }) => tip?.id)).toEqual(['a', 'b']);
    expect(groups.country).toEqual([]);
    expect(groups.own).toEqual([{ contact: own, tip: null }]);
    expect([...groups.name, ...groups.own].map(isOn)).toEqual([true, false, true]);
    expect(picksOf([...groups.name, ...groups.own])).toEqual([{ contact: 'davi', tip: 'a' }, { contact: 'davi', tip: 'b' }, { contact: 'nina', tip: null }]);
  });

  test('change a contact only with a yes', () => {
    const after = fieldsOf({ first: 'Bia' });
    expect(willChange(contactOf('Bia'))).toBe(false);
    expect(willChange(contactOf('Bia', { after }))).toBe(true);
    expect(willChange(contactOf('Bia', { after, isEdited: true }))).toBe(false);
    expect(willChange(contactOf('Bia', { after, isEdited: true, isPicked: true }))).toBe(true);
  });

  test('start closed with everything in sight, and open in a filter', () => {
    filterTips('phones');
    expect(contacts().unfolded).toEqual(['country', 'ninthDigit', 'areaCode']);
    filterTips('all');
    expect(contacts().unfolded).toEqual([]);
    fold('company');
    expect(contacts().unfolded).toEqual(['company']);
    foldAll();
    expect(contacts().unfolded).toEqual([]);
    foldAll();
    expect(contacts().unfolded).toContain('repeated');
  });

  test('are worked out again with the area code of the person', async () => {
    await inside();
    service.answers.contacts = accountOf({ withoutAreaCode: 0, contacts: [] });
    await changeContacts({ areaCode: '61' });
    expect(service.requests('saveSettings')[0]?.settings.contacts).toEqual({ ...SETTINGS.contacts, areaCode: '61' });
    expect(contacts().open?.contacts).toEqual([]);
  });

  test('ask again who is kept when the server is another one', async () => {
    service.answers.contactsDoor = { kept: 'other@example.com', canKeep: true };
    await changeContacts({ address: 'https://dav.example.com' });
    expect(contacts().door?.kept).toBe('other@example.com');
    expect(service.requests('contacts')).toHaveLength(0);
  });
});

describe('writing by hand', () => {
  const whole = fieldsOf({ first: 'Otávio', last: 'Lins', company: 'Escola Horizonte' });

  test('opens the contact, and only one that is right is taken in', async () => {
    await inside();
    service.answers.contactFields = whole;
    await edit('otávio');
    expect(contacts()).toMatchObject({ view: 'edit', editing: { id: 'otávio', fields: whole } });
    fillIn({ company: ' ', isCompany: true });
    service.answers.editContact = fails('contacts.noName');
    await keepEdit();
    expect(contacts()).toMatchObject({ view: 'edit', editing: { fields: { company: ' ' } } });
    service.answers.editContact = contactOf('Otávio Lins', { isEdited: true, isPicked: true });
    await keepEdit();
    expect(service.requests('editContact').at(-1)?.fields.isCompany).toBe(false);
    expect(contacts()).toMatchObject({ view: 'review', editing: null, unfolded: ['own'] });
    expect(contacts().open?.contacts.find(({ id }) => id === 'otávio')?.isEdited).toBe(true);
    expect(takeBack()).toBe('otávio');
    expect(takeBack()).toBeNull();
  });

  test('may be given up', async () => {
    await inside(accountOf({ contacts: [contactOf('Bia Prado', { isEdited: true, isPicked: true })] }));
    service.answers.dropContactEdit = contactOf('Bia Prado');
    await dropEdit('bia');
    expect(contacts().open?.contacts[0]?.isEdited).toBe(false);
    expect(toastText()).toContain('A edição foi embora');
  });

  test('puts the same company in the ones that are chosen', async () => {
    await inside();
    await fillCompany('Estúdio Lume');
    expect(service.requests('fillCompany')).toHaveLength(0);
    choose(['bia', 'tiago'], true);
    choose(['bia'], true);
    choose(['otávio'], true);
    choose(['otávio'], false);
    expect(contacts().chosen).toEqual(['bia', 'tiago']);
    service.answers.fillCompany = [contactOf('Bia Prado', { isEdited: true, isPicked: true })];
    await fillCompany('Estúdio Lume');
    expect(service.requests('fillCompany')).toEqual([{ type: 'fillCompany', ids: ['bia', 'tiago'], company: 'Estúdio Lume' }]);
    expect(contacts()).toMatchObject({ chosen: [], unfolded: ['own'] });
    expect(toastText()).toBe('Empresa posta em 2 contatos. Falta gravar.');
    choose(['bia'], true);
    showWho('withCompany');
    expect(contacts().chosen).toEqual([]);
  });
});

describe('the AI', () => {
  const question = { provider: 'One', address: 'https://one.example', model: 'model-1', instructions: 'rules', text: 'table', names: ['Aline | Nortelar | '] };
  beforeEach(() => { set({ ai: { ...AI, hasKey: true, ready: true } }); });

  test('needs a key first', async () => {
    set({ ai: AI });
    await askAboutAi();
    expect(get().dialog).toBe('key');
    expect(service.asked).toEqual([]);
  });

  test('gets nothing until the person has seen what goes', async () => {
    await inside();
    service.answers.companyQuestion = question;
    await askAboutAi();
    expect(get().dialog).toBe('contactsAi');
    expect(service.requests('askCompanies')).toHaveLength(0);
    service.answers.askCompanies = { contacts: [contactOf('Bia Prado', { tips: [tipOf({ reason: 'company' })] })], tokens: { input: 1, output: 1 } };
    await askAi();
    expect(contacts()).toMatchObject({ ai: 'asked' });
    expect(toastText()).toBe('A IA achou 1 nome que pode ser de empresa.');
  });

  test('is not asked about nobody, nor by a model that keeps what it gets', async () => {
    service.answers.companyQuestion = { ...question, names: [] };
    await askAboutAi();
    expect(get().dialog).toBeNull();
    expect(toastText()).toBe('Não há nomes para a IA olhar.');
    service.answers.companyQuestion = fails('ai.keepsData');
    await askAboutAi();
    expect(toastText()).toContain('guarda o que recebe');
    get().toast?.action?.run();
    expect(get().step).toBe('settings');
  });

  test('may be stopped, and then what it answers is not wanted', async () => {
    await inside();
    const { answer, refuse } = later<never>();
    service.answers.askCompanies = () => answer;
    const asking = askAi();
    stopAi();
    expect(service.requests('aiCancel')).toHaveLength(1);
    refuse(new Error('late'));
    await asking;
    expect(contacts().ai).toBe('idle');
    expect(get().toast).toBeNull();
  });
});

describe('writing to the account', () => {
  test('asks with exactly what would be written, and writes only that', async () => {
    await inside();
    await planWriting();
    expect(get().dialog).toBe('contactsWrite');
    expect(contacts()).toMatchObject({ asked: { type: 'write', plan: PLAN }, planning: false });
    expect(service.requests('writeContacts')).toHaveLength(0);
    await writeContacts();
    expect(service.requests('writeContacts')).toEqual([{ type: 'writeContacts', fingerprint: 'yes-1' }]);
    expect(contacts()).toMatchObject({ view: 'run', running: false, asked: null, open: { copies: 1 } });
    expect(wellDone(contacts())).toBe(1);
    expect(get().spoken).toBe('1 contato arrumado');
    await writeContacts();
    expect(service.requests('writeContacts')).toHaveLength(1);
  });

  test('is never tried again by itself', async () => {
    await inside();
    service.answers.writeContacts = fails('contactCopy.file');
    await planWriting();
    await writeContacts();
    expect(service.requests('writeContacts')).toHaveLength(1);
    expect(contacts()).toMatchObject({ view: 'run', running: false, written: null, problem: { code: 'contactCopy.file' } });
    expect(wellDone(contacts())).toBe(0);
  });

  test('says why there is nothing to ask', async () => {
    await inside();
    service.answers.planContacts = fails('contacts.nothingChanges');
    await planWriting();
    expect(get().dialog).toBeNull();
    expect(contacts().planning).toBe(false);
    expect(toastText()).toBe('Nada mudaria neste contato.');
  });

  test('is followed, may be stopped, and keeps the window open', async () => {
    const stop = [listenToWork(), explainRefusedClose()];
    await inside();
    const { answer, give } = later<ContactsWritten>();
    service.answers.writeContacts = () => answer;
    await planWriting();
    const writing = writeContacts();
    service.tell({ type: 'contacts', step: { type: 'writing', step: { type: 'writing', number: 1, total: 1 } } });
    expect(contacts().change).toMatchObject({ type: 'writing', number: 1 });
    expect(get().spoken).toBe('Gravar no iCloud');
    service.refuseClose();
    expect(toastText()).toContain('contatos');
    // Nothing else starts in the middle.
    await readAgain();
    await leave();
    expect(service.requests('readContacts')).toHaveLength(0);
    expect(service.requests('leaveContacts')).toHaveLength(0);
    stopWriting();
    expect(service.requests('stopContacts')).toHaveLength(1);
    set({ step: 'help' });
    give(written({ fates: [{ type: 'notTried' }] }));
    await writing;
    expect(toastText()).toBe('Nenhum contato mudou');
    stop.forEach((end) => { end(); });
  });

  test('goes back to a copy with a plan of its own', async () => {
    await inside();
    const view = { folder: '/contacts', copies: [{ copy: COPY, names: ['Bia Prado'], different: 1, isDamaged: false }] };
    service.answers.contactCopies = view;
    await openContactCopies();
    expect(contacts()).toMatchObject({ view: 'copies', copies: view, copy: 'copy-1' });
    await planUndo(COPY, 'copies');
    expect(service.requests('planContactCopy')).toEqual([{ type: 'planContactCopy', id: 'copy-1' }]);
    expect(contacts().asked).toMatchObject({ type: 'undo', copiedAt: COPY.createdAt, from: 'copies' });
    await writeContacts();
    expect(get().spoken).toBe('1 contato voltou');
  });

  test('says why the copies cannot be listed', async () => {
    await inside();
    service.answers.contactCopies = fails('contactCopy.file');
    await openContactCopies();
    expect(contacts().view).toBe('review');
    expect(get().toast).not.toBeNull();
  });
});
