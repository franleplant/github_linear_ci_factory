import "@fontsource-variable/geist";
import "@fontsource-variable/geist/wght-italic.css";
import "@fontsource-variable/geist-mono";
import "@fontsource-variable/archivo/wdth.css";
import { prefs } from "./ui/prefs";
import { loadLanguage } from "./text";

// The language first, because names and titles are read as the app loads.
await loadLanguage(prefs().language);
const { start } = await import("./start");
start();
