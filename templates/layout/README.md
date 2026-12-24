# __NAME__

A theme that rebuilds the whole Pterodactyl v2 panel, made with Byteprint.

    byp dev                 show it on a test panel; every save is built and installed again
    byp parts               every part of the panel you can rebuild
    byp take <part>         copy one of them here, to change it
    byp validate            draw every part with test data and look for mistakes
    byp package             make the file you share

| File | What it is |
| --- | --- |
| `src/parts.ts` | which parts this theme draws itself |
| `src/views/Frame.tsx` | the menu and everything around the page |
| `src/views/` | one file for each part |
| `src/theme.css` | colours, fonts, spacing |
| `extension.json` | name, version, and the settings owners see |
