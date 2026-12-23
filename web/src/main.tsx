import "@fontsource-variable/instrument-sans/standard.css";
import "@fontsource-variable/instrument-sans/standard-italic.css";
import "@fontsource-variable/jetbrains-mono/wght.css";
import { prefs } from "./ui/prefs";
import { loadLanguage } from "./text";

// The language first, because names and titles are read as the app loads.
await loadLanguage(prefs().language);
const { start } = await import("./start");
start();
