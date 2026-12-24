export type Platform = 'windows' | 'macos' | 'linux';

/** The system that this window is running on, as the engine of the window tells it. */
export function platform(agent = navigator.userAgent): Platform {
  if (agent.includes('Windows')) return 'windows';
  return agent.includes('Mac') ? 'macos' : 'linux';
}

/** The key that goes with a letter in a shortcut. */
export const commandKey = () => (platform() === 'macos' ? '⌘' : 'Ctrl');
/** The key that makes the arrows move an icon. */
export const moveKey = () => (platform() === 'macos' ? '⌥' : 'Ctrl');
