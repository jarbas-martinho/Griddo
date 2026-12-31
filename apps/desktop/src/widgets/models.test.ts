import { expect, test } from 'vitest';
import { MAKER, type WidgetAnswers } from '../state/store';
import { isAtLeast, requestFor, WIDGET_MODELS } from './models';

const answers = (change: Partial<WidgetAnswers> = {}): WidgetAnswers => ({ ...MAKER.answers, ...change });

test('the request starts with the words of the model and only has what the person chose', () => {
  expect(requestFor('morning', answers()).split('\n')).toEqual([
    'Crie um widget para a Tela de Início do iPhone com minhas três prioridades de hoje. Permita marcar cada uma como concluída, se disponível. Comece com tarefas de exemplo.',
    'Tamanho do widget: Médio.', 'Escreva os textos do widget em português do Brasil.', 'Aparência: acompanhe o modo claro ou escuro do iPhone.',
  ]);
  const full = requestFor('morning', answers({ goal: ' começar bem ', sample: 'ler', action: 'marcar', look: 'contrast', size: 'large' }));
  for (const words of ['Objetivo: começar bem\n', 'Dados de exemplo: ler', 'Ação principal ao tocar: marcar', 'contraste alto', 'Grande']) expect(full).toContain(words);
});

test('what the model leaves blank stays marked until the person fills it in', () => {
  expect(requestFor('countdown', answers())).toContain('os dias até [evento] em [data]');
  expect(requestFor('countdown', answers({ blanks: { event: 'a viagem', date: '3 de maio' } }))).toContain('os dias até a viagem em 3 de maio');
});

test('every model speaks the language of the widget', () => {
  for (const { id } of WIDGET_MODELS) {
    expect(requestFor(id, answers({ language: 'en-US' })), id).toMatch(/^Create a widget .*/);
    expect(requestFor(id, answers()), id).toMatch(/^Crie um widget .*/);
  }
});

test('versions of iOS are compared by their numbers', () => {
  expect(isAtLeast('26.4', '26.4')).toBe(true);
  expect(isAtLeast('26.10.1', '26.4')).toBe(true);
  expect(isAtLeast('27', '26.4')).toBe(true);
  expect(isAtLeast('26.3.9', '26.4')).toBe(false);
});
