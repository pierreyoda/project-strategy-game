export const menuMotionKey = "asterra:menu-motion";
export const mapParticlesKey = "asterra:map-particles";
export const enabled = (key: string) => localStorage.getItem(key) !== "false";
