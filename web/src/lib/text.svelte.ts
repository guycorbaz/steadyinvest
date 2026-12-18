// The texts of the application, from the catalogue shared with the server.
import { FluentBundle, FluentResource, type FluentVariable } from '@fluent/bundle';
import english from '../../../locales/en/app.ftl?raw';
import french from '../../../locales/fr/app.ftl?raw';

export const LANGUAGES = ['en', 'fr'] as const;
export type Language = (typeof LANGUAGES)[number];

function bundle(language: Language, source: string): FluentBundle {
	const made = new FluentBundle(language, { useIsolating: false });
	const errors = made.addResource(new FluentResource(source));
	if (errors.length > 0) throw errors[0];
	return made;
}

const bundles: Record<Language, FluentBundle> = {
	en: bundle('en', english),
	fr: bundle('fr', french)
};

const REMEMBERED = 'steadyinvest-language';

// The pages before sign-in use the last language chosen in this browser, English at first.
function remembered(): Language {
	try {
		return localStorage.getItem(REMEMBERED) === 'fr' ? 'fr' : 'en';
	} catch {
		return 'en'; // the browser keeps nothing: private window or refused storage
	}
}

let current = $state<Language>(remembered());

export function language(): Language {
	return current;
}

export function useLanguage(chosen: Language): void {
	current = chosen;
	try {
		localStorage.setItem(REMEMBERED, chosen);
	} catch {
		// Nothing to do: the choice holds until the page closes.
	}
}

export function t(id: string, values: Record<string, FluentVariable> = {}): string {
	const message = bundles[current].getMessage(id);
	if (!message?.value) throw new Error(`no text for ${id}`);
	return bundles[current].formatPattern(message.value, values);
}

export function hasText(id: string): boolean {
	return bundles.en.hasMessage(id);
}

/** A moment in the language of the reader and the time zone of the browser. */
export function moment(at: string): string {
	// English with the day first, as the group is European.
	const format = new Intl.DateTimeFormat(current === 'en' ? 'en-GB' : 'fr-CH', {
		dateStyle: 'long',
		timeStyle: 'short'
	});
	return format.format(new Date(at));
}

/** A day without time, such as a trading session (`2026-12-17`), in the language of the reader. */
export function day(date: string): string {
	const format = new Intl.DateTimeFormat(current === 'en' ? 'en-GB' : 'fr-CH', {
		dateStyle: 'long',
		timeZone: 'UTC'
	});
	return format.format(new Date(`${date}T00:00:00Z`));
}

export const NUMBER_FORMATS = ['apostrophe', 'comma', 'space'] as const;
export type NumberFormat = (typeof NUMBER_FORMATS)[number];

/** The separators of each number format (E03-REQ-29): group, then decimal. */
const SEPARATORS: Record<NumberFormat, [string, string]> = {
	apostrophe: ["'", '.'],
	comma: [',', '.'],
	space: ['\u00a0', ',']
};

let shownFormat = $state<NumberFormat>('apostrophe');

export function numberFormat(): NumberFormat {
	return shownFormat;
}

export function useNumberFormat(chosen: NumberFormat): void {
	shownFormat = NUMBER_FORMATS.includes(chosen) ? chosen : 'apostrophe';
}

/** An exact decimal as the server sends it (`"12345.60"`), with the separators of the reader's
 * number format. Only the characters change: no floating point touches the value (AD-10). */
export function amount(value: string): string {
	return amountIn(shownFormat, value);
}

/** An exact decimal in a given number format. */
export function amountIn(chosen: NumberFormat, value: string): string {
	const [group, decimal] = SEPARATORS[chosen];
	const [whole = '', fraction] = value.split('.');
	const sign = whole.startsWith('-') ? '-' : '';
	const digits = whole.replace('-', '').replace(/\B(?=(\d{3})+$)/g, group);
	return sign + digits + (fraction === undefined ? '' : decimal + fraction);
}

/** A day (`2026-12-17`) as `17.12.2026`. */
export function shortDay(date: string): string {
	const [year, month, day] = date.split('-');
	return `${day}.${month}.${year}`;
}

/** A moment as `17.12.2026 14:05`, in the time zone of the browser. */
export function shortMoment(at: string): string {
	const d = new Date(at);
	const two = (n: number) => String(n).padStart(2, '0');
	return `${two(d.getDate())}.${two(d.getMonth() + 1)}.${d.getFullYear()} ${two(d.getHours())}:${two(d.getMinutes())}`;
}

/** The day of a moment as `17.12.2026`, in the time zone of the browser. */
export function momentDay(at: string): string {
	const d = new Date(at);
	const two = (n: number) => String(n).padStart(2, '0');
	return `${two(d.getDate())}.${two(d.getMonth() + 1)}.${d.getFullYear()}`;
}

/** The time of a moment as `14:07`, in the time zone of the browser. */
export function shortTime(at: string): string {
	const d = new Date(at);
	const two = (n: number) => String(n).padStart(2, '0');
	return `${two(d.getHours())}:${two(d.getMinutes())}`;
}
