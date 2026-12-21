// E04-REQ-67 — the words of the new data that wait beside a study.
import type { NewData, ShownValue } from './commands.ts';
import { amount, t } from './text.svelte.ts';

/** The band: the newest year new to the study, or revised figures alone; the judgments are
 * unchanged either way. */
export function bandText(data: NewData): string {
	return data.year === null
		? t('new-data-revised')
		: t('new-data-year', { year: String(data.year) });
}

/** A value of a line of "Review", with its currency; a dash for a new figure. */
export function shownValue(value: ShownValue | null): string {
	return value ? `${amount(value.value)} ${value.currency}` : t('new-data-none');
}
