// Without fonts: the default theme would preload Inter, which Brut never shows.
import DefaultTheme from "vitepress/theme-without-fonts";
import "@fontsource/ibm-plex-mono/latin-400.css";
import "@fontsource/ibm-plex-mono/latin-500.css";
import "@fontsource/ibm-plex-mono/latin-600.css";
import "@fontsource/ibm-plex-sans/latin-400.css";
import "@fontsource/ibm-plex-sans/latin-400-italic.css";
import "@fontsource/ibm-plex-sans/latin-500.css";
import "@fontsource/ibm-plex-sans/latin-600.css";
import "../../../web/src/tokens.css";
import "./brut.css";

export default DefaultTheme;
