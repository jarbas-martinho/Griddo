import { act, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, test, vi } from 'vitest';
import { ContactsAiDialog } from '../dialogs/contacts-ai';
import { ContactsCompareDialog } from '../dialogs/contacts-compare';
import { ContactsLeaveDialog } from '../dialogs/contacts-leave';
import { ContactsWriteDialog } from '../dialogs/contacts-write';
import { connectBridge } from '../service';
import type { ContactFate, ContactsPlan, ContactsStep as Progress, ContactsView, ContactsWritten } from '../service/types';
import { enter, writeContacts } from '../state/contacts';
import { get, set, useApp } from '../state/store';
import { listenToWork } from '../state/work';
import { accountOf, contactOf, entryOf, fieldsOf, tipOf } from '../test/contacts';
import { AI, fails, FakeService, SETTINGS, settle } from '../test/fake';
import { ContactsStep } from './contacts';

const COPY = { id: 'copy-1', createdAt: '2026-12-26T18:00:00Z', cards: 2, sha256: '00' };
const planned = (name: string) => ({ id: name.toLowerCase(), name, before: fieldsOf({ first: name.toUpperCase() }), after: fieldsOf({ first: name }) });
const PLAN: ContactsPlan = { fingerprint: 'yes-1', gone: 0, contacts: [planned('Bia'), planned('Caio')] };
const written = (fates: ContactFate[], change: Partial<ContactsWritten> = {}): ContactsWritten => ({ fates, copy: COPY, stoppedBy: null, now: accountOf({ copies: 1 }), ...change });

let service: FakeService;
const button = (name: string | RegExp) => screen.getByRole('button', { name });
const field = (name: string) => screen.getByRole('textbox', { name });
const box = (name: string | RegExp) => screen.getByRole('checkbox', { name });
const title = () => screen.getByRole('heading', { level: 1 });
const sheet = () => within(screen.getByRole('complementary'));
const dialog = () => within(screen.getByRole('dialog'));
const press = (name: string | RegExp) => userEvent.click(button(name));

/** The screen with the dialog that is open, as the window has them. */
function Window() {
  const open = useApp((state) => state.dialog);
  return (
    <>
      <ContactsStep />
      {open === 'contactsAi' && <ContactsAiDialog />}{open === 'contactsCompare' && <ContactsCompareDialog />}
      {open === 'contactsLeave' && <ContactsLeaveDialog />}{open === 'contactsWrite' && <ContactsWriteDialog />}
    </>
  );
}

beforeEach(() => {
  service = new FakeService({
    contacts: null, contactsDoor: { kept: null, canKeep: true }, enterContacts: accountOf(), readContacts: accountOf(), leaveContacts: null, stopContacts: null, aiCancel: null,
    saveSettings: ({ settings }) => settings, planContacts: PLAN, planContactCopy: PLAN, writeContacts: written([{ type: 'changed' }, { type: 'changed' }]),
  });
  set({ step: 'contacts' });
});

async function show(view?: ContactsView) {
  if (view) {
    service.answers.enterContacts = view;
    await enter({ email: 'lia@example.com', password: 'abcd-efgh-ijkl-mnop' }, true);
  }
  const shown = render(<Window />);
  await act(settle);
  return shown;
}

describe('the door', () => {
  test('takes an e-mail and an app password, and remembers them only with a yes', async () => {
    await show();
    expect(title()).toHaveTextContent('Seus contatos do iCloud');
    expect(button('Entrar e ler os contatos')).toBeDisabled();
    await userEvent.type(field('E-mail da conta Apple'), 'lia@example.com');
    await userEvent.type(screen.getByLabelText('Senha de app'), 'abcd-efgh-ijkl-mnop');
    expect(screen.getByLabelText('Senha de app')).toHaveAttribute('type', 'password');
    await userEvent.click(box(/Lembrar neste computador/));
    await press('Entrar e ler os contatos');
    await act(settle);
    expect(service.requests('enterContacts')).toEqual([{ type: 'enterContacts', login: { email: 'lia@example.com', password: 'abcd-efgh-ijkl-mnop' }, keep: false }]);
    expect(title()).toHaveTextContent('2 sugestões');
  });

  test('shows what was wrong and leaves what was typed', async () => {
    service.answers.enterContacts = fails('contacts.notAppPassword');
    await show();
    await userEvent.type(field('E-mail da conta Apple'), 'lia@example.com');
    await userEvent.type(screen.getByLabelText('Senha de app'), 'wrong');
    await press('Entrar e ler os contatos');
    await act(settle);
    expect(sheet().getByText(/Isto não parece uma senha de app, e nada foi enviado/)).toBeVisible();
    expect(field('E-mail da conta Apple')).toHaveValue('lia@example.com');
    expect(screen.getByLabelText('Senha de app')).toHaveValue('wrong');
  });

  test('enters the account that is kept with one click, or another one', async () => {
    service.answers.contactsDoor = { kept: 'lia@example.com', canKeep: true };
    await show();
    expect(sheet().getByText('lia@example.com')).toBeVisible();
    expect(button('Entrar e ler os contatos')).toBeEnabled();
    await press('Usar outra conta');
    expect(field('E-mail da conta Apple')).toBeVisible();
    expect(button('Entrar e ler os contatos')).toBeDisabled();
  });

  test('never promises to remember where there is no safe place', async () => {
    service.answers.contactsDoor = { kept: null, canKeep: false };
    await show();
    expect(screen.queryByRole('checkbox')).toBeNull();
    expect(sheet().getByText(/não tem onde guardar a senha/)).toBeVisible();
  });

  test('opens the page where the password is made', async () => {
    const open = vi.fn(() => Promise.resolve());
    connectBridge({ ask: (request) => service.ask(request), listen: () => () => undefined, openKeyPage: open, openCopiesFolder: open, openContactCopiesFolder: open, openPasswordPage: open, openClaudePage: open, chooseExportFolder: () => Promise.resolve(null) });
    await show();
    await press('account.apple.com');
    expect(open).toHaveBeenCalledOnce();
  });

  test('asks for a user name when the server is another one', async () => {
    set({ settings: { ...SETTINGS, contacts: { ...SETTINGS.contacts, address: 'https://dav.example.com' } } });
    await show();
    expect(field('Usuário da conta')).toBeVisible();
  });
});

test('reading shows how many are here, and may be given up', async () => {
  const stop = listenToWork();
  service.answers.enterContacts = () => new Promise(() => undefined);
  await show();
  await userEvent.type(field('E-mail da conta Apple'), 'lia@example.com');
  await userEvent.type(screen.getByLabelText('Senha de app'), 'abcd-efgh-ijkl-mnop');
  await press('Entrar e ler os contatos');
  act(() => { service.tell({ type: 'contacts', step: { type: 'reading', number: 20, total: 65 } }); });
  expect(title()).toHaveTextContent('Lendo a sua conta');
  expect(screen.getAllByText('20 de 65').length).toBeGreaterThan(0);
  await press('Cancelar');
  expect(title()).toHaveTextContent('Seus contatos do iCloud');
  stop();
});

describe('the suggestions', () => {
  test('start closed, with how many are marked', async () => {
    await show(accountOf());
    expect(button(/Falta o código do país\s*1 de 1/)).toHaveAttribute('aria-expanded', 'false');
    expect(screen.queryByRole('checkbox', { name: 'Gravar a mudança em Bia Prado' })).toBeNull();
    await press('Abrir todos');
    expect(box('Gravar a mudança em Bia Prado')).toBeChecked();
    expect(box('Gravar a mudança em Tiago Grupo Alvorada')).not.toBeChecked();
    expect(screen.getByText('“Grupo” é um tipo de empresa')).toBeVisible();
    expect(sheet().getByText('1 telefone ganha o código do país')).toBeVisible();
    expect(sheet().getByText(/1 sugestão depende de algo que só você sabe/)).toBeVisible();
    await press('Fechar todos');
    expect(button(/Falta o código do país/)).toHaveAttribute('aria-expanded', 'false');
  });

  test('are taken or left one by one, or all of a group', async () => {
    await show(accountOf());
    await press('Abrir todos');
    const left = contactOf('Bia Prado', { tips: [tipOf({ isOn: false })] });
    service.answers.pickTips = [left];
    await userEvent.click(box('Gravar a mudança em Bia Prado'));
    expect(service.requests('pickTips')).toEqual([{ type: 'pickTips', picks: [{ contact: 'bia', tip: 'tip-1' }], isOn: false }]);
    expect(box('Gravar a mudança em Bia Prado')).not.toBeChecked();
    expect(button('Nada marcado para gravar')).toBeDisabled();
    await userEvent.click(box('Marcar todos: Falta o código do país'));
    expect(service.requests('pickTips').at(-1)).toMatchObject({ isOn: true });
  });

  test('can be looked for by kind, and by name without accents', async () => {
    await show(accountOf());
    await press(/^Empresas/);
    expect(box('Gravar a mudança em Tiago Grupo Alvorada')).toBeVisible();
    expect(screen.queryByText(/Falta o código do país/)).toBeNull();
    await press(/^Tudo/);
    await userEvent.type(screen.getByRole('searchbox', { name: 'Procurar um contato' }), 'bia');
    expect(box('Gravar a mudança em Bia Prado')).toBeVisible();
    expect(screen.queryByRole('checkbox', { name: 'Gravar a mudança em Tiago Grupo Alvorada' })).toBeNull();
    await userEvent.type(screen.getByRole('searchbox'), 'xyz');
    expect(screen.getByText('Nenhuma sugestão com esse nome ou número.')).toBeVisible();
  });

  test('about the area code wait for the one of the person', async () => {
    await show(accountOf({ withoutAreaCode: 2 }));
    await press(/Falta o DDD/);
    expect(screen.getByText('2 telefones esperam pelo seu DDD.')).toBeVisible();
    service.answers.contacts = accountOf({ withoutAreaCode: 0 });
    await userEvent.type(field('Meu DDD'), '61{Enter}');
    await act(settle);
    expect(service.requests('saveSettings').at(-1)?.settings.contacts.areaCode).toBe('61');
    expect(screen.queryByText(/esperam pelo seu DDD/)).toBeNull();
  });

  test('never join the contacts that are repeated, and only compare them', async () => {
    const phones = [entryOf('+55 61 90000-0031')];
    await show(accountOf({
      contacts: [contactOf('Bruno Teles', { now: fieldsOf({ first: 'Bruno', phones }) }), contactOf('Beto Teles', { now: fieldsOf({ first: 'Beto', phones, company: 'Estúdio Lume' }), lists: ['Família'] })],
      repeated: [{ contacts: ['bruno', 'beto'], common: ['phone'] }],
    }));
    await press(/Podem ser a mesma pessoa/);
    await press('Comparar Bruno Teles, Beto Teles');
    expect(dialog().getByText('Mesmo telefone.')).toBeVisible();
    expect(dialog().getByText('Família')).toBeVisible();
    expect(dialog().getAllByRole('button')).toHaveLength(1);
    await userEvent.click(dialog().getByRole('button', { name: 'Fechar' }));
    expect(get().dialog).toBeNull();
  });

  test('may be none', async () => {
    await show(accountOf({ contacts: [contactOf('Bia Prado')] }));
    expect(title()).toHaveTextContent('Nada para arrumar');
    expect(screen.getByRole('heading', { name: 'Seus contatos estão em ordem' })).toBeVisible();
  });

  test('tell what was not understood, and what was lost', async () => {
    await show(accountOf({ unreadable: 1, lostEdits: ['Nina Couto'] }));
    expect(sheet().getByText(/1 contato tem um formato que o Griddo não entende, e fica como está/)).toBeVisible();
    expect(sheet().getByText(/Um contato mudou na conta depois que você editou.*Nina Couto\./)).toBeVisible();
  });
});

describe('all the contacts', () => {
  test('are shown as they would be, and may have the same company', async () => {
    await show(accountOf());
    await userEvent.click(screen.getByRole('radio', { name: /Todos os contatos/ }));
    expect(screen.getByText('+55 61 90000-0012')).toBeVisible();
    await press(/^Sem empresa/);
    expect(screen.queryByRole('button', { name: 'Editar o contato Otávio Lins' })).toBeNull();
    await userEvent.click(box('Escolher todos'));
    expect(title()).toHaveTextContent('2 contatos escolhidos');
    service.answers.fillCompany = [];
    await userEvent.type(screen.getByRole('combobox', { name: 'Empresa' }), 'Estúdio Lume');
    await press('Pôr em 2 contatos');
    await act(settle);
    expect(service.requests('fillCompany')).toEqual([{ type: 'fillCompany', ids: ['bia', 'tiago'], company: 'Estúdio Lume' }]);
    expect(title()).toHaveTextContent('2 sugestões');
  });
});

describe('editing a contact', () => {
  const now = fieldsOf({ first: 'Tiago', last: 'Grupo Alvorada', phones: [entryOf('+55 61 90000-0207')], birthday: '--05-12' });
  const open = async () => {
    await show(accountOf({ contacts: [contactOf('Tiago Grupo Alvorada', { now, lists: ['Obras'] })] }));
    service.answers.contactFields = now;
    await userEvent.click(screen.getByRole('radio', { name: /Todos os contatos/ }));
    await userEvent.click(screen.getAllByRole('button', { name: 'Editar o contato Tiago Grupo Alvorada' })[0] as HTMLElement);
    await act(settle);
  };

  test('moves the company out of the name', async () => {
    await open();
    expect(screen.getByText(/Listas: Obras\./)).toBeVisible();
    expect(button('Usar assim')).toBeDisabled();
    await press('Passar “Grupo Alvorada” para Empresa');
    expect(field('Empresa')).toHaveValue('Grupo Alvorada');
    expect(field('Empresa')).toHaveFocus();
    expect(field('Sobrenome')).toHaveValue('');
    expect(box('É uma empresa, não uma pessoa')).not.toBeChecked();
    expect(title()).toHaveTextContent('O que muda');
    service.answers.editContact = contactOf('Tiago Grupo Alvorada', { isEdited: true, isPicked: true, after: now });
    await press('Usar assim');
    await act(settle);
    expect(service.requests('editContact')[0]?.fields).toMatchObject({ first: 'Tiago', last: '', company: 'Grupo Alvorada', isCompany: false });
  });

  test('adds and takes out anything that a contact may have', async () => {
    await open();
    await press('E-mail');
    expect(field('E-mail 1')).toHaveFocus();
    await userEvent.type(field('E-mail 1'), 'tiago@');
    expect(sheet().getByText('Confira: “tiago@” parece incompleto.')).toBeVisible();
    await userEvent.type(field('E-mail 1'), 'example.com');
    await press('Endereço');
    await userEvent.type(field('Cidade'), 'Brasília');
    await press('Tirar Telefone 1');
    expect(sheet().getByText('sai do contato')).toBeVisible();
    expect(sheet().getByText(/O que sai fica na cópia/)).toBeVisible();
    await press('Anotações');
    await userEvent.type(field('Anotações'), 'Obra da escola');
    service.answers.editContact = contactOf('Tiago', { isEdited: true });
    await press('Usar assim');
    await act(settle);
    expect(service.requests('editContact')[0]?.fields).toMatchObject({
      phones: [], note: 'Obra da escola', emails: [{ line: null, label: { text: 'Home', isKnown: true }, value: 'tiago@example.com' }], addresses: [{ line: null, city: 'Brasília' }],
    });
  });

  test('takes a day without its year, and not a half of one', async () => {
    await open();
    const day = within(screen.getByRole('group', { name: 'Aniversário' }));
    expect(day.getByRole('combobox', { name: 'Mês' })).toHaveValue('05');
    await userEvent.type(day.getByRole('textbox', { name: 'Ano' }), '19');
    expect(sheet().getByText(/Falta uma parte da data/)).toBeVisible();
    expect(button('Usar assim')).toBeDisabled();
    await userEvent.type(day.getByRole('textbox', { name: 'Ano' }), '90');
    expect(button('Usar assim')).toBeEnabled();
    expect(sheet().getByText('12 de maio de 1990')).toBeVisible();
  });

  test('asks for a name or a company, and may be given up', async () => {
    await open();
    await userEvent.clear(field('Nome'));
    await userEvent.clear(field('Sobrenome'));
    expect(sheet().getByText(/Ponha um nome ou uma empresa/)).toBeVisible();
    expect(button('Usar assim')).toBeDisabled();
    await press('Cancelar');
    expect(service.requests('editContact')).toHaveLength(0);
    expect(document.activeElement).toHaveAccessibleName('Editar o contato Tiago Grupo Alvorada');
  });
});

describe('the AI', () => {
  test('shows every name before one is sent', async () => {
    set({ ai: { ...AI, hasKey: true, ready: true } });
    service.answers.companyQuestion = {
      provider: 'One', address: 'https://one.example', model: 'model-1', instructions: 'As regras', text: '1 | Aline | Nortelar | Vendas', names: ['Aline | Nortelar | Vendas', 'Bia | Prado | '],
    };
    await show(accountOf());
    await press(/Empresa escrita no nome/);
    await press('Procurar mais com IA');
    const names = within(dialog().getByRole('list', { name: 'Nomes que vão ser enviados' })).getAllByRole('listitem');
    expect(names.map((name) => name.textContent)).toEqual(['Aline Nortelar, Vendas', 'Bia Prado']);
    expect(dialog().getByText('O que vai para One')).toBeVisible();
    expect(service.requests('askCompanies')).toHaveLength(0);
    service.answers.askCompanies = () => new Promise(() => undefined);
    await userEvent.click(dialog().getByRole('button', { name: 'Enviar 2 nomes' }));
    expect(screen.getByText(/Procurando\./)).toBeVisible();
    await press('Cancelar');
    expect(service.requests('aiCancel')).toHaveLength(1);
  });
});

describe('writing', () => {
  const ask = async () => { await press('Conferir e gravar 1 contato'); await act(settle); };

  test('says what happens and what does not, and waits for a yes', async () => {
    await show(accountOf());
    await ask();
    expect(dialog().getByRole('heading', { name: 'Gravar 2 contatos no iCloud?' })).toBeVisible();
    expect(within(dialog().getByRole('list', { name: 'Contatos que vão mudar' })).getAllByRole('listitem').map((one) => one.textContent)).toEqual(['Bia', 'Caio']);
    expect(dialog().getByText('Nenhum contato é criado, juntado ou apagado.')).toBeVisible();
    await userEvent.click(dialog().getByRole('button', { name: 'Cancelar' }));
    expect(service.requests('writeContacts')).toHaveLength(0);
  });

  test('warns about what leaves a contact', async () => {
    service.answers.planContacts = { ...PLAN, gone: 0, contacts: [{ ...planned('Bia'), before: fieldsOf({ first: 'Bia', note: 'x' }) }] };
    await show(accountOf());
    await ask();
    expect(dialog().getByText('Algo vai sair deste contato e ficar só na cópia: Bia.')).toBeVisible();
  });

  test('follows each contact, and can be stopped', async () => {
    const stop = listenToWork();
    let give: (value: ContactsWritten) => void = () => undefined;
    service.answers.writeContacts = () => new Promise((resolve) => { give = resolve; });
    const tell = (step: Extract<Progress, { type: 'writing' }>['step']) => { act(() => { service.tell({ type: 'contacts', step: { type: 'writing', step } }); }); };
    await show(accountOf());
    await ask();
    await userEvent.click(dialog().getByRole('button', { name: 'Gravar 2 contatos' }));
    expect(title()).toHaveTextContent('Gravando no iCloud');
    tell({ type: 'writing', number: 2, total: 2 });
    const rows = () => screen.getAllByRole('row').slice(1).map((row) => within(row).getAllByRole('cell').at(-1)?.textContent);
    expect(rows()).toEqual(['Enviado, falta conferir', 'Gravando']);
    await press('Parar depois deste');
    expect(button('Vai parar depois deste')).toBeDisabled();
    expect(service.requests('stopContacts')).toHaveLength(1);
    await act(async () => { give(written([{ type: 'changed' }, { type: 'notTried' }])); await settle(); });
    expect(rows()).toEqual(['Gravado', 'Não mudou']);
    expect(title()).toHaveTextContent('1 contato arrumado');
    expect(sheet().getByText(/Você pediu para parar\. 1 contato ficou como estava/)).toBeVisible();
    stop();
  });

  const finish = async (answer: ContactsWritten | (() => never)) => {
    service.answers.writeContacts = answer;
    await show(accountOf());
    await ask();
    await act(async () => { await writeContacts(); });
  };

  test('never says that it is done when it does not know', async () => {
    await finish(written([{ type: 'changed' }, { type: 'unknown' }], { stoppedBy: 'account.timedOut', now: null }));
    expect(sheet().getByText(/O pedido de 1 contato pode ter chegado ou não/)).toBeVisible();
    expect(sheet().queryByText(/A conta foi lida de novo e confere/)).toBeNull();
    await press('Ler a conta de novo');
    expect(service.requests('readContacts')).toHaveLength(1);
    expect(service.requests('writeContacts')).toHaveLength(1);
  });

  test('says what the account changed by itself, refused or already had', async () => {
    await finish(written([{ type: 'adjusted', differences: [{ property: 'N', before: ['a'], after: ['Prado;Bia;;;'] }] }, { type: 'overtaken' }]));
    expect(screen.getByText('Gravado. A conta ajustou para: Prado Bia')).toBeVisible();
    expect(sheet().getByText(/O Griddo não gravou por cima/)).toBeVisible();
  });

  test('writes nothing without a copy', async () => {
    await finish(fails('contactCopy.file'));
    expect(title()).toHaveTextContent('Nenhum contato mudou');
    expect(sheet().getByText(/por isso nada foi gravado/)).toBeVisible();
    expect(screen.queryByRole('button', { name: 'Desfazer' })).toBeNull();
  });

  test('is undone with the copy from before, after another yes', async () => {
    await finish(written([{ type: 'changed' }, { type: 'changed' }]));
    await press('Desfazer');
    await act(settle);
    expect(service.requests('planContactCopy')).toEqual([{ type: 'planContactCopy', id: 'copy-1' }]);
    expect(dialog().getByRole('heading', { name: 'Voltar 2 contatos ao que eram?' })).toBeVisible();
    await userEvent.click(dialog().getByRole('button', { name: 'Voltar 2 contatos' }));
    await act(settle);
    expect(title()).toHaveTextContent('2 contatos voltaram');
  });
});

describe('the copies', () => {
  const copies = {
    folder: '/contacts',
    copies: [
      { copy: { ...COPY, id: 'copy-3' }, names: ['Bia', 'Caio'], different: 2, isDamaged: false },
      { copy: { ...COPY, id: 'copy-2' }, names: ['Bia', 'Caio'], different: 0, isDamaged: false },
      { copy: COPY, names: [], different: 0, isDamaged: true },
    ],
  };
  const open = async () => { await press(/^Cópias/); await act(settle); };

  test('go back only when something is different and the file is whole', async () => {
    service.answers.contactCopies = copies;
    await show(accountOf({ copies: 3 }));
    await open();
    const cards = screen.getAllByRole('radio');
    expect(cards.map((card) => card.getAttribute('aria-checked'))).toEqual(['true', 'false', 'false']);
    expect(button('Voltar 2 contatos')).toBeEnabled();
    await userEvent.click(cards[1] as HTMLElement);
    expect(sheet().getByText('Os contatos já estão iguais a esta cópia.')).toBeVisible();
    expect(button('Voltar a esta cópia')).toBeDisabled();
    await userEvent.click(cards[2] as HTMLElement);
    expect(sheet().getByText(/Esta cópia foi alterada ou está danificada/)).toBeVisible();
    expect(button('Voltar a esta cópia')).toBeDisabled();
    await press('Voltar às sugestões');
    expect(title()).toHaveTextContent('2 sugestões');
  });

  test('may be none yet', async () => {
    service.answers.contactCopies = { folder: '/contacts', copies: [] };
    await show(accountOf());
    await open();
    expect(screen.getByText('Ainda não há cópias')).toBeVisible();
  });
});

test('leaving asks first when something written would be lost', async () => {
  await show(accountOf({ contacts: [contactOf('Bia Prado', { isEdited: true, isPicked: true, after: fieldsOf({ first: 'Bia' }) })] }));
  await press('Sair da conta');
  expect(dialog().getByText(/A edição de 1 contato ainda não foi gravada/)).toBeVisible();
  await userEvent.click(dialog().getByRole('button', { name: 'Sair e perder' }));
  await act(settle);
  expect(title()).toHaveTextContent('Seus contatos do iCloud');
});
