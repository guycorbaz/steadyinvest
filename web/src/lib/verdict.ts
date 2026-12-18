// The words of the verdict bar and of the proposed projection (E03-REQ-69 to 82). Every figure
// comes from the server (AD-10); these functions only choose the words and the separators. A
// zone is named as a zone, never as advice (INV-8).
import type { Proposal, Ratio, Study, Verdict } from './commands.ts';
import { amount, shortDay, t } from './text.svelte.ts';

/** The zone name, or where the price stands outside the forecast range. */
export function positionText(position: Verdict['position']): string {
	switch (position) {
		case 'buy':
			return t('verdict-zone-buy');
		case 'hold':
			return t('verdict-zone-hold');
		case 'sell':
			return t('verdict-zone-sell');
		case 'forecast_to_review':
			return t('verdict-below-low');
		case 'above_forecast_high':
			return t('verdict-above-high');
		default:
			return t('verdict-zone-unknown');
	}
}

/** `∞` for a ratio without downside, `—` for an unknown one (E03-REQ-81). */
export function ratioText(ratio: Ratio): string {
	if (ratio.kind === 'ratio') return amount(ratio.value);
	if (ratio.kind === 'unbounded') return '∞';
	return t('study-none');
}

/** Why a verdict is provisional, in words. */
export function reasonsText(reasons: Verdict['reasons']): string {
	return reasons
		.map((reason) => {
			if (reason === 'missing') return t('verdict-reason-missing');
			if (reason === 'to_review') return t('verdict-reason-to-review');
			if (reason === 'proposed') return t('verdict-reason-proposed');
			if (reason === 'stale') return t('verdict-reason-stale');
			return t('verdict-reason-low-confidence');
		})
		.join(' · ');
}

/** The integrity of the verdict in text, never by colour alone (E03-REQ-82): "Provisional" with
 * the date of its data, and why. */
export function integrityText(verdict: Verdict, price: Study['price']): string {
	if (verdict.integrity === 'full') return t('verdict-full');
	const parts = [t('verdict-provisional')];
	if (price) parts.push(t('verdict-data-of', { date: shortDay(price.date) }));
	if (verdict.reasons.length > 0) parts.push(reasonsText(verdict.reasons));
	return parts.join(' · ');
}

/** The price and its date, or that there is none. */
export function priceText(price: Study['price']): string {
	return price
		? t('verdict-price', {
				value: amount(price.value),
				currency: price.currency,
				date: shortDay(price.date)
			})
		: t('verdict-no-price');
}

/** The projected total return a year, or `—`. */
export function returnText(verdict: Verdict): string {
	const value = verdict.return == null ? t('study-none') : `${amount(verdict.return)} %`;
	return t('verdict-return', { value });
}

/** The whole bar in one sentence, as a screen reader hears it once a recalculation ends. */
export function verdictSummary(study: Study): string {
	const verdict = study.verdict;
	if (!verdict) return t('verdict-unavailable');
	return [
		positionText(verdict.position),
		priceText(study.price),
		t('verdict-ratio', { ratio: ratioText(verdict.ratio) }),
		returnText(verdict),
		integrityText(verdict, study.price)
	].join(' · ');
}

/** The proposed growth (E03-REQ-69). */
export function proposalText(proposal: NonNullable<Proposal>): string {
	return t('study-proposed', { growth: amount(proposal.growth) });
}

/** The warnings of a proposal, in text and never blocking (E03-REQ-70, 71). */
export function warningTexts(proposal: NonNullable<Proposal>): string[] {
	return proposal.warnings.map((warning) =>
		warning === 'fast_growth'
			? t('study-warning-fast-growth')
			: t('study-warning-irregular', { spread: amount(proposal.spread) })
	);
}

/** The latest EPS against the line (E03-REQ-76): the sign of the server's figure says the side. */
export function gapText(gap: string): string {
	if (/^-?0(\.0*)?$/.test(gap)) return t('study-gap-on');
	if (gap.startsWith('-')) return t('study-gap-below', { gap: amount(gap.slice(1)) });
	return t('study-gap-above', { gap: amount(gap) });
}
