// Platform details for small UI differences between macOS and Windows.
const ua = typeof navigator === 'undefined' ? '' : navigator.userAgent;

export const isMac = /Macintosh|Mac OS X/.test(ua);
export const isWindows = /Windows/.test(ua);
/** Shortcut modifier label: ⌘ on macOS, Ctrl elsewhere. */
export const modKey = isMac ? '⌘' : 'Ctrl';
/**
 * Direct "Save PDF" is built on macOS's print system. On Windows, Print opens the WebView2 print
 * dialog where "Microsoft Print to PDF" saves a PDF.
 */
export const canSavePdf = isMac;
