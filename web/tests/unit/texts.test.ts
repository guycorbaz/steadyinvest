// Every text that the pages and the refusals of the server use exists in the catalogue, and no page
// holds a sentence of its own.
import { FluentResource } from '@fluent/bundle';
import { globSync, readFileSync } from 'node:fs';
import { expect, test } from 'vitest';

const read = (path: string) => readFileSync(path, 'utf8');
const pages = globSync('src/**/*.{svelte,ts}');
const texts = new Set(new FluentResource(read('../locales/en/app.ftl')).body.map((m) => m.id));

function codesOfTheServer(): string[] {
	const sources = read('../crates/server/src/answers.rs') + read('../crates/server/src/routes.rs');
	const codes = [...sources.matchAll(/(?:StatusCode::\w+,\s*|\bbad\()"(\w+)"/g)].map((m) => m[1]!);
	return [...new Set(codes)];
}

test('the pages use texts that exist', () => {
	const used = pages.flatMap((page) =>
		[...read(page).matchAll(/\bt\(\s*'([\w-]+)'/g)].map((m) => m[1]!)
	);
	expect(used.length).toBeGreaterThan(20);
	expect(used.filter((id) => !texts.has(id))).toEqual([]);
});

test('the names put together at run time exist', () => {
	const levels = [...read('../crates/services/src/access.rs').matchAll(/=> "(\w+)",/g)].map(
		(m) => `access-level-${m[1]!.replaceAll('_', '-')}`
	);
	expect(levels).toHaveLength(3);
	levels.push(...levels.map((id) => id.replace('access-level', 'accounts-level')));
	const kinds = [...read('../crates/store/src/backup.rs').matchAll(/=> "([a-z-]+)",/g)];
	expect(kinds).toHaveLength(4);
	levels.push(...kinds.map((m) => `backups-kind-${m[1]}`));
	const updates = read('../crates/services/src/updates.rs');
	const codes = (name: string) => {
		const [, body] = updates.split(new RegExp(`impl ${name} \\{`));
		const matched = body!.slice(0, body!.indexOf('\n}')).matchAll(/Self::\w+ => "(\w+)"/g);
		return [...matched].map((m) => m[1]!.replaceAll('_', '-'));
	};
	expect(codes('Cause')).toHaveLength(15);
	expect(codes('RunKind')).toContain('manual');
	levels.push(...codes('Cause').map((code) => `cause-${code}`));
	levels.push(...codes('RunKind').map((code) => `runs-kind-${code}`));
	const languages = globSync('*', { cwd: '../locales' }).map((code) => `language-${code}`);
	expect(languages).toHaveLength(2);
	expect([...levels, ...languages].filter((id) => !texts.has(id))).toEqual([]);
});

test('each refusal has a text', () => {
	const own = pages.flatMap((page) =>
		[...read(page).matchAll(/new (?:server\.)?Refusal\('(\w+)'/g)].map((m) => m[1]!)
	);
	const codes = [...codesOfTheServer(), ...own];
	expect(codes).toContain('wrong_sign_in');
	expect(codes).toContain('invalid_name');
	expect(codes).toContain('passwords_differ');
	expect(codes.filter((c) => !texts.has(`error-${c.replaceAll('_', '-')}`))).toEqual([]);
});

test('no page holds a sentence of its own', () => {
	const found = pages
		.filter((page) => page.endsWith('.svelte'))
		.flatMap((page) => {
			const markup = read(page)
				.replace(/<script[\s\S]*?<\/script>|<!--[\s\S]*?-->/g, '')
				.replace(/=>/g, '');
			return [...markup.matchAll(/>([^<>{}]*\p{L}{2,}[^<>{}]*)</gu)].map((m) => `${page}: ${m[1]}`);
		});
	expect(found).toEqual([]);
});
