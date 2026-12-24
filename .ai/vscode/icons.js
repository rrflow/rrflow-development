// The plugin's own icons: drawn here, 24 by 24, one stroke weight, coloured by
// the text around them. A page carries the set once and shows an icon by name,
// so a thousand rows cost one drawing each.
'use strict';

const ICONS = {
  // Places
  folder: '<path d="M3 7.5a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2V17a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
  'folder-open':
    '<path d="M3 17V7.5a2 2 0 0 1 2-2h4l2 2h7a2 2 0 0 1 2 2V10"/><path d="M3 17l2.2-5.6A1.5 1.5 0 0 1 6.6 10.5H20a1 1 0 0 1 .9 1.4L19 17a2 2 0 0 1-1.9 1.3H4.3A1.3 1.3 0 0 1 3 17z"/>',
  boundary: '<rect x="3.5" y="3.5" width="17" height="17" rx="3"/><path d="M3.5 9.5h17M9.5 9.5v11"/>',
  // Files
  file: '<path d="M7 3.5h7l4 4V19a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 6 19V5a1.5 1.5 0 0 1 1-1.5z"/><path d="M14 3.5v4h4"/>',
  code: '<path d="M7 3.5h7l4 4V19a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 6 19V5a1.5 1.5 0 0 1 1-1.5z"/><path d="M10.5 12l-2 2 2 2M13.5 12l2 2-2 2"/>',
  entry: '<path d="M12 3.5l8 4.5v8l-8 4.5-8-4.5V8z"/><path d="M12 12l8-4M12 12v8.5M12 12L4 8"/>',
  settings: '<circle cx="12" cy="12" r="3"/><path d="M12 3.5v3M12 17.5v3M3.5 12h3M17.5 12h3M6 6l2.1 2.1M15.9 15.9L18 18M6 18l2.1-2.1M15.9 8.1L18 6"/>',
  test: '<path d="M9.5 3.5h5M10.5 3.5v5.2L5.6 17.5A2 2 0 0 0 7.4 20.5h9.2a2 2 0 0 0 1.8-3L13.5 8.7V3.5"/><path d="M8 14.5h8"/>',
  page: '<path d="M7 3.5h7l4 4V19a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 6 19V5a1.5 1.5 0 0 1 1-1.5z"/><path d="M9 12h6M9 15.5h6M9 8.5h2.5"/>',
  // What is inside a file
  function: '<circle cx="12" cy="12" r="8.5"/><path d="M9 16.5c1.6 0 2-1 2.3-2.6l.9-4.3c.3-1.6.9-2.6 2.5-2.6M9.5 11.5h5"/>',
  shape: '<rect x="4" y="4" width="16" height="16" rx="2"/><path d="M4 9.5h16M4 14.5h16"/>',
  choice: '<path d="M12 3.5v6M12 9.5l-6 5M12 9.5l6 5"/><circle cx="6" cy="17" r="2.5"/><circle cx="18" cy="17" r="2.5"/>',
  contract: '<path d="M6 4.5h12v15l-3-2-3 2-3-2-3 2z"/><path d="M9 9h6M9 12.5h6"/>',
  behaviour: '<path d="M4 12h5l2-6 3 12 2-6h4"/>',
  constant: '<circle cx="12" cy="12" r="8.5"/><path d="M9 10h6M9 14h6"/>',
  part: '<rect x="3.5" y="3.5" width="7" height="7" rx="1.5"/><rect x="13.5" y="3.5" width="7" height="7" rx="1.5"/><rect x="3.5" y="13.5" width="7" height="7" rx="1.5"/><rect x="13.5" y="13.5" width="7" height="7" rx="1.5"/>',
  // Marks
  open: '<path d="M10 5.5H6A1.5 1.5 0 0 0 4.5 7v11A1.5 1.5 0 0 0 6 19.5h11a1.5 1.5 0 0 0 1.5-1.5v-4"/><path d="M13.5 4.5h6v6M19.5 4.5l-8 8"/>',
  public: '<circle cx="12" cy="12" r="8.5"/><path d="M3.5 12h17M12 3.5c3 3 3 14 0 17M12 3.5c-3 3-3 14 0 17"/>',
};

/** Every icon, once, for the top of a page. It takes no room on screen. */
function sprite() {
  const symbols = Object.entries(ICONS)
    .map(([name, shape]) => `<symbol id="i-${name}" viewBox="0 0 24 24">${shape}</symbol>`)
    .join('');
  return `<svg xmlns="http://www.w3.org/2000/svg" width="0" height="0" style="position:absolute" aria-hidden="true">${symbols}</svg>`;
}

/** One icon by name, at the size of the text beside it. An unknown name is a plain file. */
function icon(name, label) {
  const known = Object.hasOwn(ICONS, name) ? name : 'file';
  const said = label ? ` role="img" aria-label="${String(label).replace(/[<>"&]/g, '')}"` : ' aria-hidden="true"';
  return `<svg class="i i-${known}" width="16" height="16"${said}><use href="#i-${known}"/></svg>`;
}

/** The styling every icon shares. */
const STYLE =
  '.i { fill: none; stroke: currentColor; stroke-width: 1.6; stroke-linecap: round; stroke-linejoin: round; vertical-align: -3px; flex: none; }';

module.exports = { ICONS, sprite, icon, STYLE };
