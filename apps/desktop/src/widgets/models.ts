import { type TextKey, translator } from '../i18n';
import type { WidgetAnswers } from '../state/store';

export const WIDGET_SIZES = ['small', 'medium', 'large', 'extraLarge'] as const;
export type WidgetSize = (typeof WIDGET_SIZES)[number];
export type WidgetModelId = 'morning' | 'countdown' | 'water' | 'shopping' | 'week' | 'meeting' | 'blank';

interface WidgetModel {
  id: WidgetModelId;
  /** The one that the illustration and the request start with. */
  size: WidgetSize;
  /** What the request leaves for the person to fill in. */
  blanks: string[];
}

/** The gallery. The words of each one are in the texts, as `wm.<id>`. */
export const WIDGET_MODELS: WidgetModel[] = [
  { id: 'morning', size: 'medium', blanks: [] },
  { id: 'countdown', size: 'small', blanks: ['event', 'date'] },
  { id: 'water', size: 'small', blanks: ['cups'] },
  { id: 'shopping', size: 'medium', blanks: [] },
  { id: 'week', size: 'large', blanks: [] },
  { id: 'meeting', size: 'medium', blanks: [] },
  { id: 'blank', size: 'medium', blanks: [] },
];

export const modelOf = (id: WidgetModelId): WidgetModel => WIDGET_MODELS.find((model) => model.id === id) ?? { id, size: 'medium', blanks: [] };

export const isWidgetSize = (size: string): size is WidgetSize => (WIDGET_SIZES as readonly string[]).includes(size);

/** What the widgets made with Claude ask of the iPhone, as https://support.claude.com/en/articles/18999074 told on 2026-12-31. */
export const NEEDS = { ios: '26.4', extraLargeIos: '27' };

/** Whether a version of iOS, such as `26.4.1`, is at least another one. */
export function isAtLeast(version: string, least: string): boolean {
  const [has, needs] = [version, least].map((text) => text.split('.').map(Number));
  for (let place = 0; place < (needs?.length ?? 0); place += 1) {
    const [one, other] = [has?.[place] ?? 0, needs?.[place] ?? 0];
    if (one !== other) return one > other;
  }
  return true;
}

/**
 * Writes the request for Claude, in the language of the widget. It is made only of the model and of what the person
 * wrote: nothing about the iPhone goes in.
 */
export function requestFor(model: WidgetModelId, { goal, size, language, look, sample, action, blanks }: WidgetAnswers): string {
  const { t } = translator(language);
  const filled = Object.fromEntries(modelOf(model).blanks.map((blank) => [blank, blanks[blank]?.trim() || t(`wm.b.${blank}` as TextKey)]));
  const lines = [
    t(`wm.${model}.ask`, filled),
    goal.trim() && t('wr.goal', { a: goal.trim() }),
    isWidgetSize(size) && t('wr.size', { a: t(`wz.${size}`) }),
    t('wr.language'),
    t(`wr.look.${look}`),
    sample.trim() && t('wr.sample', { a: sample.trim() }),
    action.trim() && t('wr.action', { a: action.trim() }),
  ];
  return lines.filter(Boolean).join('\n');
}
