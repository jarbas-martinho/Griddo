import { beforeEach, describe, expect, test, vi } from 'vitest';
import type { Home, WidgetView } from '../service/types';
import { aftermathOf, COPY, draftOf, fails, FakeService, homeOf, layoutOf, settle, viewOf } from '../test/fake';
import { arrive } from './phone';
import { get } from './store';
import { answer, copyRequest, findNew, finishMaking, nameWidget, pickModel, planChange, request, rewrite, showMaker, whereIs, writeChange } from './widgets';
import { translator } from '../i18n';

const widget = (item: string, change: Partial<WidgetView> = {}): WidgetView =>
  ({ at: { item, member: null }, app: 'Claude', icon: null, claude: 'unidentified', size: 'medium', nickname: null, hasChoice: true, ...change });
const after: Home = homeOf({ widgets: { widgets: [widget('claude')], doubts: [], canChange: true } }, layoutOf(['phone'], ['mail', 'claude']));
let service: FakeService;

beforeEach(async () => {
  service = new FakeService({ markWidgets: homeOf(), findWidgets: { home: after, new: [{ item: 'claude', member: null }], changed: [] } });
  arrive(homeOf());
  await settle();
});

describe('the way to a new widget', () => {
  test('reads the screens before the person leaves, once, and shows what came', async () => {
    pickModel('morning');
    expect(service.requests('markWidgets')).toHaveLength(0);
    showMaker('claude');
    showMaker('add');
    await settle();
    expect(service.requests('markWidgets')).toHaveLength(1);
    await findNew();
    expect(get().maker).toMatchObject({ view: 'found', found: { new: [{ item: 'claude' }] }, busy: false });
    expect(get().board.focus).toBe('item:claude');
    finishMaking();
    expect(get().maker).toMatchObject({ view: 'closed', marked: false });
  });

  test('tells when nothing is new and adds nothing', async () => {
    service.answers.findWidgets = { home: homeOf(), new: [], changed: [] };
    showMaker('add');
    await findNew();
    expect(get().maker.found).toEqual({ new: [], changed: [] });
    expect(service.asked.map(({ type }) => type)).not.toContain('addDemoWidget');
  });

  test('keeps the way open when the iPhone cannot be read', async () => {
    service.answers.findWidgets = fails('device.locked');
    showMaker('add');
    await findNew();
    expect(get().maker).toMatchObject({ view: 'add', busy: false, problem: { code: 'device.locked' } });
  });

  test('another iPhone starts without the reading of the first one, and keeps the request', async () => {
    pickModel('water');
    showMaker('claude');
    await settle();
    arrive(homeOf({ device: { ...homeOf().device, id: 'B' } }));
    expect(get().maker).toMatchObject({ model: 'water', marked: false, found: null });
  });
});

describe('the request', () => {
  test('is the one that the person wrote, until they ask for it to be made again', () => {
    pickModel('water');
    rewrite('my own words');
    answer({ goal: 'beber mais' });
    expect(request(get())).toBe('my own words');
    rewrite(null);
    expect(request(get())).toContain('Objetivo: beber mais');
  });

  test('is copied, or left selected where the system does not let it', async () => {
    pickModel('water');
    const writeText = vi.fn(() => Promise.resolve());
    vi.stubGlobal('navigator', { clipboard: { writeText } });
    await copyRequest(null);
    expect(writeText).toHaveBeenCalledWith(request(get()));
    expect(get().maker.copied).toBe(true);
    writeText.mockRejectedValue(new Error('no'));
    const field = document.createElement('textarea');
    const select = vi.spyOn(field, 'select');
    await copyRequest(field);
    expect(select).toHaveBeenCalled();
    vi.unstubAllGlobals();
  });
});

test('a name is only sent when it is another one', async () => {
  service.answers.nameWidget = { widgets: [widget('claude', { nickname: 'Manhã' })], doubts: [], canChange: true };
  service.answers.forgetNickname = { widgets: [widget('claude')], doubts: [], canChange: true };
  await nameWidget(widget('claude'), ' Manhã ');
  expect(service.requests('nameWidget')).toEqual([{ type: 'nameWidget', widget: { item: 'claude', member: null }, name: 'Manhã' }]);
  await nameWidget(widget('claude', { nickname: 'Manhã' }), 'Manhã');
  expect(service.requests('nameWidget')).toHaveLength(1);
  await nameWidget(widget('claude', { nickname: 'Manhã' }), '');
  expect(service.requests('forgetNickname')).toEqual([{ type: 'forgetNickname', name: 'Manhã' }]);
});

test('where a widget is comes in words', () => {
  arrive(after);
  expect(whereIs(get(), { item: 'claude', member: null }, translator('pt-BR'))).toBe('Tela 1, linha 1, coluna 2');
  expect(whereIs(get(), { item: 'claude', member: 1 }, translator('pt-BR'))).toBe('Tela 1, linha 1, coluna 2, 2º da pilha');
  expect(whereIs(get(), { item: 'gone', member: null }, translator('pt-BR'))).toBe('fora do desenho');
});

describe('a change inside the widgets', () => {
  beforeEach(() => {
    service.answers.planWidgetChange = { fingerprint: 'yes-1', items: [], after: viewOf(after.now.layout) };
    service.answers.writeWidgetChange = { outcome: 'done', home: { ...after, draft: draftOf(after.now.layout) }, aftermath: aftermathOf(), differences: [], backup: COPY };
  });

  test('is only written after its preview, with the yes for that preview', async () => {
    await writeChange();
    expect(service.requests('writeWidgetChange')).toHaveLength(0);
    await planChange({ type: 'duplicate', widget: 'claude' });
    await writeChange();
    expect(service.requests('writeWidgetChange')).toEqual([{ type: 'writeWidgetChange', fingerprint: 'yes-1' }]);
    expect(get().maker).toMatchObject({ plan: null, result: { outcome: 'done' } });
  });

  test('is not tried again by itself when it fails', async () => {
    service.answers.writeWidgetChange = fails('device.disconnected');
    await planChange({ type: 'duplicate', widget: 'claude' });
    await writeChange();
    await writeChange();
    expect(service.requests('writeWidgetChange')).toHaveLength(1);
    expect(get().maker).toMatchObject({ plan: null, problem: { code: 'device.disconnected' } });
  });
});
