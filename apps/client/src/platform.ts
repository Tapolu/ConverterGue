import { createContext } from "react";

/** Di Android tidak ada folder, FFmpeg, atau "Buka lokasi"; hasil disimpan lewat dialog (ADR 0005). */
export const Android = createContext(false);
