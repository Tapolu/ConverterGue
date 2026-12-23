const control = "h-8 rounded-lg text-sm disabled:opacity-50";
const raised = "shadow-sm enabled:active:translate-y-px enabled:active:shadow-none";

export const muted = "text-sm text-soft";
export const input = `${control} border border-edge bg-canvas px-2.5 shadow-sm`;
export const field = `${input} pr-7`;
export const button = `${control} ${raised} border border-edge bg-canvas px-3 whitespace-nowrap enabled:hover:bg-hover`;
export const primary = `h-10 rounded-lg bg-linear-to-b from-accent to-accent-hover px-6 text-sm font-semibold whitespace-nowrap text-on-accent ${raised} enabled:shadow-md enabled:hover:brightness-110 disabled:opacity-50`;
export const iconButton = "grid size-8 place-items-center rounded-lg text-soft enabled:hover:bg-hover enabled:hover:text-ink disabled:opacity-50";
export const link = "font-medium text-accent underline underline-offset-2 hover:text-accent-hover";
export const navButton = "h-8 rounded-lg px-4 text-sm text-soft hover:text-ink aria-[current=page]:bg-canvas aria-[current=page]:font-semibold aria-[current=page]:text-accent aria-[current=page]:shadow-sm";
export const heading = "text-sm font-semibold";
export const panel = "card glass rounded-2xl";
