import 'react';

declare module 'react' {
  interface CSSProperties {
    /** The variables of the stylesheet that a component gives a value to. */
    [variable: `--${string}`]: string | number | undefined;
  }
}
