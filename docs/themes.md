# Build a theme

A theme can change the colours, or rebuild the whole panel: the menu, every page, the cards, the console
and the sign-in page. The panel's own files are never changed, so updates do not break it, and
`byp theme classic` always brings the panel's own look back.

## Only colours, fonts and a logo

    byp create my-look --template theme
    cd my-look
    byp dev --lab

Everything is in `dist/theme.css`. No Node, no build.

## The whole panel

    byp create my-panel --template layout
    cd my-panel
    byp dev --lab

You need Node 22.12 or newer, or Docker; `byp` finds out which one is there. You start with a panel that
is already rebuilt: a menu at the side, servers as cards, a new console page and a new sign-in page.
Every save is built and installed again.

| Where | What |
|---|---|
| `src/theme.css` | Colours and sizes: `.dark` and `.light` are the two looks |
| `src/views/Frame.tsx` | The frame of every page with the main menu (`layout.app`) |
| `src/views/ServerFrame.tsx`, `ConsolePage.tsx` | Around the pages of a server, and its console |
| `src/views/ServerGrid.tsx`, `ServerCard.tsx` | The servers on the dashboard |
| `src/views/SignInLayout.tsx` | The sign-in page |
| `src/parts.ts` | Which parts your theme draws |

`byp lab` starts a practice panel on your machine (Docker). `--lab` uses it.

### Find a part and make it yours

    byp parts               all 78 parts: 5 frames, 22 pages, 51 pieces
    byp parts console       only those with "console" in their name
    byp take page.server.backups

`take` copies the panel's own source of that part into a folder under `src/views`, says where, and puts it to use. It looks the same
until you change it. `src/parts.ts` lists what your theme draws itself; delete a line and the panel draws
that part again.

### How a part is written

```tsx
import { View, type ViewProps } from '@pterodactyl/sdk/theme';

export default function ServerFrame({ model, Default }: ViewProps<'layout.server'>) {
    return (
        <>
            <h1>{model.name}</h1>
            <Default />
        </>
    );
}
```

- `model` has the data and the actions. Permissions and requests stay with the panel.
- `<Default />` draws what was there before. Use it to add around a part, leave it out to replace it.
- `<View name="server.power" />` puts another part here. Move parts between pages this way.
- `<Slot name="dashboard.before" />` is a place where extensions add something. **Keep the places** of a part
  you replace, or what they add disappears.
- Parts named `server.` only work on the pages of a server.

### Settings for owners

Under `theme.settings` in `extension.json`: `color`, `select`, `toggle`, `number`, `text` and `image`. The panel
draws the form under Admin, Themes. A setting writes a colour or size (`token`) or an attribute on the page
(`attribute`) that your CSS reads, as `menu` does in the template.

### Before you share it

    byp validate
    byp package

`validate` looks for mistakes in the code, draws every part of yours with the panel's own test data, and names
lost places, parts where they cannot work, and text that is hard to read. `package` does the same and
makes the file. Text that nobody could read stops it; text that is only hard to read, or a missing description,
is a note and stays your choice. Your sources stay with you; only the built files are in it.

## All colours and sizes

Write them under `.dark` and `.light` in `src/theme.css` or `dist/theme.css`. In classes, `--card` is `bg-card`, `text-card` or
`border-card`. An extension uses the same names, in CSS with `var(--card)`.

**Areas and text**

| Name | Where |
|---|---|
| `--background`, `--foreground` | The page, and its text |
| `--card`, `--card-foreground` | Boxes and rows, and text on them |
| `--popover`, `--popover-foreground` | Menus, hints, what lies under the mouse |
| `--muted`, `--muted-foreground` | Quiet areas such as table heads; quiet text and icons |
| `--sunken` | What lies deeper than a box: bars, bits of code |
| `--border` | Lines |
| `--input`, `--input-border` | Fields and their edge |
| `--ring` | The line around what the keyboard is on |

**Buttons and states**. Each has a second one ending in `-foreground` for the text on it.

| Name | Where |
|---|---|
| `--primary`, `--primary-foreground` | The main button, what is chosen |
| `--secondary`, `--secondary-foreground` | Other buttons |
| `--accent`, `--accent-foreground` | The line under the open menu entry, notes, the loading bar |
| `--destructive`, `--destructive-foreground` | Delete, errors, offline |
| `--success`, `--success-foreground` | Worked, running |
| `--warning`, `--warning-foreground` | Careful, starting |
| `--caution`, `--caution-foreground` | The orange button |
| `--state-foreground` | Text on success and warning, unless they have their own |
| `--chart-1`, `--chart-2`, `--chart-3`, `--chart-4`, `--chart-5` | Charts and drawn profile pictures |

**The side menu**

| Name | Where |
|---|---|
| `--sidebar`, `--sidebar-foreground` | The menu and its text |
| `--sidebar-primary`, `--sidebar-primary-foreground` | The open entry |
| `--sidebar-accent`, `--sidebar-accent-foreground` | The entry under the mouse |
| `--sidebar-border`, `--sidebar-ring` | Its lines, and the keyboard line |

**Shape and sizes**

| Name | What |
|---|---|
| `--radius` | How round corners are. `rounded-sm` to `rounded-4xl` follow it |
| `--spacing` | The step all distances are made of. Smaller is tighter |
| `--font-sans`, `--font-header` | The font of text and of headings |
| `--layout-content-width`, `--layout-gutter`, `--layout-page-spacing` | Width of a page, room beside it, room above and below |
| `--layout-auth-width`, `--layout-sidebar-width` | Width of the sign-in box and of the side menu |
| `--shadow-navigation-active`, `--shadow-progress` | The line under the open menu entry, the glow of the loading bar |
| `--spinner-overlay-opacity` | How much shows through while something loads |

**The browser**

| Name | What |
|---|---|
| `--color-scheme` | `light` or `dark`, for the browser's own parts |
| `--theme-color` | The colour of the browser's bar on phones |
| `--selection`, `--selection-foreground` | Marked text |
| `--scrollbar-thumb`, `--scrollbar-thumb-fill`, `--scrollbar-track` | The scrollbar under the mouse, at rest, and its track |
| `--brand-logo` | The logo: `url(...)`, usually from a setting of type `image` |

**The console**

| Name | What |
|---|---|
| `--terminal-background`, `--terminal-foreground` | The console and its text |
| `--terminal-cursor` | The cursor |
| `--terminal-selection`, `--terminal-selection-foreground` | Marked text |
| `--terminal-ansi-black`, `-red`, `-green`, `-yellow`, `-blue`, `-magenta`, `-cyan`, `-white` | The colours servers write in |
| `--terminal-ansi-bright-black` and so on | The same eight, brighter |

**The file editor**

| Name | What |
|---|---|
| `--editor-background`, `--editor-foreground`, `--editor-border` | The editor, its text and lines |
| `--editor-caret`, `--editor-active-line`, `--editor-muted` | The cursor, the line it is in, line numbers |
| `--editor-selection`, `--editor-selected-foreground` | Marked text |
| `--editor-search-match`, `--editor-search-match-selected` | What a search found, and the one you are at |
| `--editor-tooltip`, `--editor-tooltip-border` | The list of suggestions |
| `--editor-panel-shadow`, `--editor-dialog-shadow` | Shadows of the search bar and of windows |
| `--editor-syntax-keyword`, `-name`, `-function`, `-constant`, `-definition`, `-type`, `-operator`, `-string`, `-invalid` | Code |

## Extensions follow the theme

Extensions that use the panel's parts and colours change with the theme by themselves. `byp validate`
tells an extension's author about colours no theme can change.

The makers' full reference is `node_modules/@pterodactyl/sdk/THEMES.md` in your project.
