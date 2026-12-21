// The words of the figures a check flags and of those typed by hand (E03-REQ-129, 133, 138, 141).
// The server sends codes and figures; the page writes the sentences in the member's language and
// number format (AD-16).
import type { SuspiciousReason, TypedFigure, YearlyKind } from './commands.ts';
import { amount, t } from './text.svelte.ts';

/** The name of a yearly figure. */
export function kindName(kind: YearlyKind): string {
	switch (kind) {
		case 'sales':
			return t('study-kind-sales');
		case 'eps':
			return t('study-kind-eps');
		case 'high_price':
			return t('study-kind-high-price');
		case 'low_price':
			return t('study-kind-low-price');
		case 'dividend_per_share':
			return t('study-kind-dividend');
		case 'pre_tax_profit':
			return t('study-kind-pre-tax-profit');
		default:
			return t('study-kind-book-value');
	}
}

/** A change as the member reads it, its sign always written: « −55.0 », « +90.5 ». */
function signed(change: string): string {
	return change.startsWith('-') ? `−${amount(change.slice(1))}` : `+${amount(change)}`;
}

/** Why a figure is suspicious, in words: « Sales 2009: −55.0 % from 2008 ». */
export function suspiciousText(figure: YearlyKind, year: number, reason: SuspiciousReason): string {
	const name = { figure: kindName(figure), year: String(year) };
	switch (reason.reason) {
		case 'change':
			return t('suspicious-change', {
				...name,
				change: signed(reason.change),
				from: String(reason.from)
			});
		case 'sign_change':
			return t('suspicious-sign-change', { ...name, from: String(reason.from) });
		case 'missing':
			return t('suspicious-missing', {
				...name,
				before: String(reason.before),
				after: String(reason.after)
			});
		case 'does_not_add_up':
			return t('suspicious-does-not-add-up', name);
		default:
			// The low is flagged when a member typed the high: each says its own side.
			return t(
				figure === 'low_price' ? 'suspicious-low-above-high' : 'suspicious-high-below-low',
				name
			);
	}
}

/** One figure typed by hand, as the line at the top of the study names it: « Sales 2019 (Anna) ». */
export const typedItem = (typed: TypedFigure) => {
	const item = t('typed-item', {
		figure: kindName(typed.figure),
		year: String(typed.year),
		author: typed.author ?? t('study-none')
	});
	// Outside the ten years: listed, so that nothing typed stays invisible (review pass 2).
	return typed.outside ? `${item}, ${t('typed-outside')}` : item;
};
