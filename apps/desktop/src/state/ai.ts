import type { AiSettings, AiView } from '../service/types';

const HERE = ['localhost', '127.0.0.1', '[::1]'];

/** Who gets what is sent to the AI, and whether it is a program of this computer. */
export function aiPlace({ providers, provider }: AiView, { addresses }: AiSettings): { name: string; here: boolean } {
  const chosen = providers.find(({ id }) => id === provider);
  const address = addresses[provider] || (chosen?.address ?? '');
  const url = URL.parse(address);
  return { name: chosen?.name ?? url?.host ?? address, here: HERE.includes(url?.hostname ?? '') };
}
