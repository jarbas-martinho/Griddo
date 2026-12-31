import { act, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, test } from 'vitest';
import type { AppHealth, HealthHistory, HealthView, ServiceRequest } from '../service/types';
import { FakeService, homeOf, installed, settle } from '../test/fake';
import { arrive } from '../state/phone';
import { chosen } from '../state/clean';
import { get, set } from '../state/store';
import { listenToWork } from '../state/work';
import { HealthStep } from './health';

const app = (name: string, change: Partial<AppHealth> = {}): AppHealth =>
  ({ bundleId: `com.example.${name}`, name, offloaded: false, appBytes: 100e6, dataBytes: 50e6, reading: 'told', ...change });
const VIEW: HealthView = {
  at: '2026-12-24T12:00:00Z', condition: { type: 'answer', value: { batteryPercent: 82, totalBytes: 128e9, freeBytes: null } }, diagnostics: { type: 'notValidated' },
  apps: [app('Chat'), app('Late', { dataBytes: null, reading: 'waiting' }), app('Broken', { dataBytes: null, reading: 'failed' }), app('Quiet', { dataBytes: null, reading: 'notTold' })],
  measured: 4, complete: true, stoppedBy: null,
  growth: { since: '2026-12-01T12:00:00Z', free: -3.4e9, apps: [
    { bundleId: 'com.example.Chat', presence: 'stayed', data: 1.2e9, app: -80e6 }, { bundleId: 'com.example.old', presence: 'removed', data: null, app: null },
    { bundleId: 'com.example.Quiet', presence: 'stayed', data: 0, app: 0 },
  ] },
};
const HISTORY: HealthHistory = { space: [], kept: [{ key: 'k1', count: 3, last: null }], this: 'k1' };
let service: FakeService;
const plain = (text: string | null) => (text ?? '').replace(/\s/g, ' ');
const press = async (name: string | RegExp) => {
  await userEvent.click(screen.getByRole('button', { name }));
  await act(settle);
};

beforeEach(async () => {
  service = new FakeService({
    health: null, healthHistory: HISTORY, measureHealth: VIEW, forgetHealth: { ...HISTORY, kept: [] }, stopHealth: null,
    cleanup: [installed('old', { suggestion: { type: 'notUsedFor', days: 40 } })],
    saveSettings: ({ settings }: Extract<ServiceRequest, { type: 'saveSettings' }>) => settings,
  });
  arrive(homeOf());
  await settle();
  set({ step: 'health' });
  render(<HealthStep />);
  await act(settle);
});

test('what is missing, what failed and what was not asked yet have words of their own, and never a zero', async () => {
  expect(service.requests('measureHealth')).toHaveLength(0);
  await press('Medir agora');
  const row = (name: string) => plain(screen.getByRole('row', { name: new RegExp(name) }).textContent);
  expect(row('Late')).toContain('Ainda não medido');
  expect(row('Broken')).toContain('Falha na leitura');
  expect(row('Quiet')).toContain('Não informado pelo iPhone');
  expect(screen.getByText('Espaço livre').closest('div')).toHaveTextContent('Não informado pelo iPhone');
  expect(screen.getByText('82%')).toBeInTheDocument();
  await press('Diagnóstico avançado');
  expect(screen.getAllByText('Leitura ainda não validada')).toHaveLength(4);
});

test('the growth tells the data from the app', async () => {
  await press('Medir agora');
  const list = within(screen.getByRole('region', { name: 'O que mais cresceu' }));
  expect(list.getAllByRole('listitem').map((item) => plain(item.textContent))).toEqual([
    'ChatOs dados do app aumentaram 1,2 GB desde a última medição. O aplicativo em si diminuiu 80 MB.', 'com.example.oldApp removido desde a última medição.',
  ]);
});

test('the history is off until the person wants it, and erasing asks once more', async () => {
  expect(screen.getByRole('switch', { name: 'Guardar histórico neste computador' })).not.toBeChecked();
  await userEvent.click(screen.getByRole('switch'));
  await act(settle);
  expect(service.requests('saveSettings')[0]?.settings.health.keepHistory).toBe(true);
  await press('Apagar histórico');
  expect(service.requests('forgetHealth')).toHaveLength(0);
  await press('Apagar de vez');
  expect(service.requests('forgetHealth')).toEqual([{ type: 'forgetHealth', key: 'k1' }]);
});

test('nothing is erased while it measures, and a request to stop that was not heard goes again', async () => {
  const quiet = listenToWork();
  let end: (view: HealthView) => void = () => undefined;
  service.answers.measureHealth = () => new Promise<HealthView>((resolve) => { end = resolve; });
  await press('Medir agora');
  expect(screen.getByRole('button', { name: 'Apagar histórico' })).toBeDisabled();
  await press('Parar');
  expect(screen.getByRole('button', { name: 'Parando' })).toBeDisabled();
  await act(async () => { service.tell({ type: 'health', view: VIEW }); await settle(); });
  expect(service.requests('stopHealth')).toHaveLength(2);
  await act(async () => { end({ ...VIEW, complete: false, stoppedBy: 'health.stopped' }); await settle(); });
  expect(screen.getByRole('button', { name: 'Apagar histórico' })).toBeEnabled();
  quiet();
});

test('the cleanup opens from here with nothing checked', async () => {
  expect(chosen(get())).toHaveLength(1);
  await press('Abrir a limpeza');
  expect(get().step).toBe('clean');
  expect(chosen(get())).toHaveLength(0);
});
