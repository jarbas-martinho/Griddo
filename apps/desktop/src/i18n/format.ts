export type Values = Readonly<Record<string, string | number>>;

/**
 * Fills in a text. `{name}` is a value and `{n|one|many}` picks a form by the number `n`, which
 * `#` writes inside the form for many. Numbers get the separators of the language.
 */
export function format(text: string, values: Values, language: string): string {
  const shown = (key: string) => {
    const value = values[key];
    return typeof value === 'number' ? value.toLocaleString(language) : (value ?? '');
  };
  return text
    .replace(/\{(\w+)\|([^|}]*)\|([^}]*)\}/g, (_, key: string, one: string, many: string) =>
      Number(values[key]) === 1 ? one : many.replace('#', () => shown(key)))
    .replace(/\{(\w+)\}/g, (_, key: string) => shown(key));
}
