import { useCallback, useState } from 'react';

/** Whether an element has been near the window, and what watches it. */
export function useSight(near = '400px'): [boolean, (element: HTMLElement | null) => (() => void) | undefined] {
  const [seen, setSeen] = useState(false);
  const watch = useCallback((element: HTMLElement | null) => {
    if (!element) return undefined;
    const observer = new IntersectionObserver((entries) => {
      if (entries.some(({ isIntersecting }) => isIntersecting)) setSeen(true);
    }, { rootMargin: near });
    observer.observe(element);
    return () => { observer.disconnect(); };
  }, [near]);
  return [seen, watch];
}
