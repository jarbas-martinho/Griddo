import { useCallback, useState } from 'react';
import type { Box } from './fit';

/** Measures an element and follows its changes. It is empty until the first measure. */
export function useBox(): [Box, (element: HTMLElement | null) => (() => void) | undefined] {
  const [box, setBox] = useState<Box>({ width: 0, height: 0 });
  const measure = useCallback((element: HTMLElement | null) => {
    if (!element) return undefined;
    const observer = new ResizeObserver(() => { setBox({ width: element.clientWidth, height: element.clientHeight }); });
    observer.observe(element);
    return () => { observer.disconnect(); };
  }, []);
  return [box, measure];
}
