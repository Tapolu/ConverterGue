/* Di HP sasaran sentuh 48px. */
const control = "h-8 rounded-md text-sm disabled:opacity-50 phone:h-12 phone:text-base";
const raised = "shadow-sm enabled:active:translate-y-px enabled:active:shadow-none";

export const muted = "text-sm text-soft";
export const input = `${control} border border-edge bg-canvas px-2.5 shadow-sm`;
export const field = `${input} pr-7`;
export const button = `${control} ${raised} border border-edge bg-canvas px-3 whitespace-nowrap enabled:hover:bg-hover`;
export const primary = `h-10 rounded-md bg-accent px-6 text-sm font-semibold whitespace-nowrap text-on-accent ${raised} enabled:hover:bg-accent-hover disabled:opacity-50 phone:h-12 phone:text-base`;
export const iconButton = "grid size-8 place-items-center rounded-md text-soft enabled:hover:bg-hover enabled:hover:text-ink disabled:opacity-50 phone:size-12";
export const link = "font-medium text-accent underline underline-offset-2 hover:text-accent-hover phone:py-2";
export const navButton = "h-8 rounded-md px-4 text-sm font-medium text-ink hover:bg-canvas/60 aria-[current=page]:bg-accent aria-[current=page]:font-semibold aria-[current=page]:text-on-accent";
export const heading = "text-sm font-semibold text-accent";
export const panel = "card rounded-lg";
/** Lebar isi yang sama di semua halaman. */
export const column = "mx-auto w-full max-w-5xl";
