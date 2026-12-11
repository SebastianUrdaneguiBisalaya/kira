/**
 * Highlights every component that renders, to spot needless re-renders while testing by hand.
 * Vite loads this before the app only in development; it never reaches a build.
 */
import { scan } from "react-scan";

scan({ enabled: true, showToolbar: true });
