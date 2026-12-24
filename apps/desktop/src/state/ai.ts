import type { AiSettings, AiView } from '../service/types';

const HERE = ['localhost', '127.0.0.1', '[::1]'];

/** `URL.parse` does the same, but it is too new for some of the systems that Griddo runs on. */
export function asUrl(address: string): URL | null {
  try {
    return new URL(address);
  } catch {
    return null;
  }
}

/** Who gets what is sent to the AI, and whether it is a program of this computer. */
export function aiPlace({ providers, provider }: AiView, { addresses }: AiSettings): { name: string; here: boolean } {
  const chosen = providers.find(({ id }) => id === provider);
  const address = addresses[provider] || (chosen?.address ?? '');
  const url = asUrl(address);
  return { name: chosen?.name ?? url?.host ?? address, here: HERE.includes(url?.hostname ?? '') };
}
