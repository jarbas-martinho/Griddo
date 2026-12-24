export type Platform = 'windows' | 'macos' | 'linux';

/** The system that this window is running on, as the engine of the window tells it. */
export function platform(agent = navigator.userAgent): Platform {
  if (agent.includes('Windows')) return 'windows';
  return agent.includes('Mac') ? 'macos' : 'linux';
}
