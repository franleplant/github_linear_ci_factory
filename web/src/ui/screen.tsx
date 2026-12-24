import { type ComponentType, lazy, useState } from "react";

/** A screen whose code comes when it is wanted. `ready` fetches it before that. */
export type Screen = ComponentType & { ready: () => void };

/**
 * Like `lazy`, but if the code is here already the screen is drawn at once. With `lazy` there would
 * be a waiting state first, even for nothing, and React then keeps that for 300 ms.
 */
export function screen(load: () => Promise<ComponentType>): Screen {
  let here: ComponentType | undefined;
  let coming: Promise<ComponentType> | undefined;
  const get = () => {
    coming ??= load().then((c) => (here = c));
    // Asked for again the next time, because the connection may be back then.
    coming.catch(() => (coming = undefined));
    return coming;
  };
  const Later = lazy(() => get().then((c) => ({ default: c })));
  function Shown() {
    // The same one for as long as it is shown. Another one would lose what was typed into it.
    const [Page] = useState<ComponentType>(() => here ?? Later);
    return <Page />;
  }
  return Object.assign(Shown, { ready: () => void get().catch(() => undefined) });
}
