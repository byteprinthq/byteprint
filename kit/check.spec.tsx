// Written by byp. It is replaced on every check, so change nothing here.
// Draws every part this theme changes with the panel's own test data, and looks for parts put where they cannot work.
import { existsSync, readFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { afterEach, beforeAll, describe, test } from 'vitest';
import { preloadTheme, renderView } from '@pterodactyl/sdk/testing';
import theme from '../src/theme';

type Part = { context: string; fixtures: string[] };
const all: Record<string, Part> = JSON.parse(readFileSync('node_modules/@pterodactyl/sdk/views.json', 'utf8'));
// A small piece, such as the address on a card, has no data of its own and is drawn with the part it sits in.
const mine = Object.keys((theme as { views?: object }).views ?? {}).filter((name) => all[name]?.fixtures.length);
let drawn: { unmount(): void } | undefined;

beforeAll(() => preloadTheme([theme]));
afterEach(() => {
    const last = drawn;
    drawn = undefined;
    last?.unmount();
});

describe.each(mine)('%s', (name) => {
    test.each(all[name].fixtures)('with test data "%s"', (fixture) => {
        drawn = renderView(name as never, { themes: [theme], fixture } as never) as never;
    });
});

const texts = new Map<string, string>();
const textOf = (file: string) => texts.get(file) ?? texts.set(file, readFileSync(file, 'utf8')).get(file)!;

/** The file and every file of the theme it imports. */
function reach(file: string, seen = new Map<string, string>()) {
    const found = ['', '.tsx', '.ts', '/index.tsx', '/index.ts'].map((end) => file + end).find((path) => /\.tsx?$/.test(path) && existsSync(path));
    if (!found || seen.has(found)) return seen;
    const text = textOf(found);
    seen.set(found, text);
    for (const [, next] of text.matchAll(/(?:from\s+|import\s*\(\s*)['"](\.{1,2}\/[^'"]+)['"]/g)) reach(resolve(dirname(found), next), seen);
    return seen;
}

test('every part is where it can work', () => {
    const list = readFileSync('src/parts.ts', 'utf8');
    const lazy = [...list.matchAll(/'([\w.]+)':\s*lazyView\(\(\)\s*=>\s*import\('([^']+)'\)/g)].map(([, part, from]) => [part, from]);
    const plain = [...list.matchAll(/^import (\w+) from '(\.[^']+)'/gm)].flatMap(([, as, from]) =>
        [...list.matchAll(new RegExp(`'([\\w.]+)':\\s*${as}\\b`, 'g'))].map(([, part]) => [part, from]));
    const wrong: string[] = [];
    for (const [part, from] of [...lazy, ...plain]) {
        for (const [file, text] of reach(resolve('src', from))) {
            for (const [, inner] of text.matchAll(/<View\s[^>]*?name=\{?['"]([\w.]+)['"]/g)) {
                const needs = all[inner]?.context;
                if (needs && needs !== 'app' && needs !== all[part]?.context) {
                    wrong.push(`${inner} is inside ${part} (${file.replace(/\\/g, '/').split('/src/').pop()}). It only works on ${needs} pages: put it in layout.${needs} or a page there.`);
                }
            }
        }
    }
    if (wrong.length) throw new Error(wrong.join('\n'));
});
