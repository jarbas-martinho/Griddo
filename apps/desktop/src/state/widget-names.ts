import type { State } from './store';

/** The name that the person gave to a widget that is alone. One that is in a stack is told by the list of widgets. */
export const nicknameOf = ({ home }: State, item: string): string | null =>
  home?.widgets.widgets.find(({ at }) => at.item === item && at.member === null)?.nickname ?? null;
