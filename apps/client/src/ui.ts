const focus = "focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-green-700 dark:focus-visible:outline-green-400";

export const muted = "text-sm text-neutral-600 dark:text-neutral-400";
export const field = `rounded-md border border-neutral-400 bg-white px-2 py-1 text-sm disabled:opacity-50 dark:border-neutral-600 dark:bg-neutral-800 ${focus}`;
export const button = `rounded-md border border-neutral-400 px-3 py-1 text-sm hover:bg-neutral-100 disabled:opacity-50 dark:border-neutral-600 dark:hover:bg-neutral-800 ${focus}`;
export const primary = `rounded-md bg-green-800 px-4 py-2 font-medium text-white hover:bg-green-900 disabled:opacity-50 dark:bg-green-700 dark:hover:bg-green-800 ${focus}`;
export const link = `underline underline-offset-2 ${focus}`;
export const navButton = `rounded-md px-3 py-1 text-sm text-neutral-600 hover:bg-neutral-100 aria-[current=page]:bg-neutral-200 aria-[current=page]:font-medium aria-[current=page]:text-neutral-900 dark:text-neutral-400 dark:hover:bg-neutral-800 dark:aria-[current=page]:bg-neutral-700 dark:aria-[current=page]:text-white ${focus}`;
