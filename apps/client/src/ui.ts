const control = "h-8 rounded-md text-sm disabled:opacity-50";
const raised = "shadow-[0_2px_0_rgb(0_0_0/0.18)] enabled:active:translate-y-0.5 enabled:active:shadow-none";

export const muted = "text-sm text-soft";
export const input = `${control} border border-edge bg-canvas px-2.5 shadow-sm`;
export const field = `${input} pr-7`;
export const button = `${control} ${raised} border border-edge bg-canvas px-3 whitespace-nowrap enabled:hover:bg-hover`;
export const primary = `h-10 rounded-md bg-accent px-6 text-sm font-semibold whitespace-nowrap text-on-accent ${raised} enabled:hover:bg-accent-hover disabled:opacity-50`;
export const iconButton = "grid size-8 place-items-center rounded-md text-soft enabled:hover:bg-hover enabled:hover:text-ink disabled:opacity-50";
export const link = "font-medium text-accent underline underline-offset-2 hover:text-accent-hover";
export const navButton = "h-8 rounded-md px-4 text-sm font-medium text-white/85 hover:bg-white/15 hover:text-white focus-visible:outline-white aria-[current=page]:bg-white aria-[current=page]:font-semibold aria-[current=page]:text-brand";
export const heading = "text-sm font-semibold";
export const panel = "card rounded-lg";
