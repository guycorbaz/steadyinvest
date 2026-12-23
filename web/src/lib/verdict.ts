// The words of the verdict bar and of the proposed projection (E03-REQ-69 to 82). Every figure
// comes from the server (AD-10); these functions only choose the words and the separators. A
// zone is named as a zone, never as advice (INV-8).
import type {
	ProjectionStart,
	StartFallback,
	StartShown,
	Blocker,
	ComparedRow,
	Criterion,
	Criteria,
	Difference,
	OpenSplit,
	Position,
	Proposal,
	Ratio,
	Refusal,
	Rereading,
	Study,
	UpdateFailure,
	Verdict
} from './commands.ts';
import { amount, causeText, momentDay, shortDay, t } from './text.svelte.ts';

/** The zone name, or where the price stands outside the forecast range. */
export function positionText(position: Position): string {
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

/** The zone at the latest price (story 3.13): « provisional » beside it while the price is stale or
 * a split waits, which is then said as the reason. */
export function zoneNowText(zone: Position, provisional: boolean, splitWaiting: boolean): string {
	const shown = positionText(zone);
	if (splitWaiting) return t('studies-zone-split', { zone: shown });
	return provisional ? t('studies-zone-provisional', { zone: shown }) : shown;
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
			if (reason === 'waiting_split') return t('verdict-reason-waiting-split');
			// E04-REQ-77 — the verdict stays on the facts accepted before the review.
			if (reason === 'review') return t('verdict-reason-review');
			if (reason === 'missing') return t('verdict-reason-missing');
			if (reason === 'to_review') return t('verdict-reason-to-review');
			if (reason === 'proposed') return t('verdict-reason-proposed');
			if (reason === 'stale') return t('verdict-reason-stale');
			return t('verdict-reason-low-confidence');
		})
		.join(' · ');
}

/** Whether the bar shows the full colour of the zone (screens §4): only for a validated study
 * whose every input is checked and fresh; a draft and a changed study are provisional. */
export function isFull(verdict: Verdict, state: Study['state']): boolean {
	return verdict.integrity === 'full' && state === 'validated';
}

/** The integrity of the verdict in text, never by colour alone (E03-REQ-82): "Provisional" with
 * the date of its data, and why — an input not checked or stale, or a study not validated. */
export function integrityText(
	verdict: Verdict,
	price: Study['price'],
	state: Study['state']
): string {
	if (isFull(verdict, state)) return t('verdict-full');
	const parts = [t('verdict-provisional')];
	if (price) parts.push(t('verdict-data-of', { date: shortDay(price.date) }));
	if (verdict.reasons.length > 0) parts.push(reasonsText(verdict.reasons));
	if (state === 'draft') parts.push(t('verdict-reason-draft'));
	// A changed study says so once, in its state line below, with who validated and who changed
	// it (UX review 2026-12-18, item 6).
	return parts.join(' · ');
}

/** The price and its date, marked in text when it is stale (E04-REQ-51), or that there is none. */
export function priceText(price: Study['price']): string {
	return price
		? t(price.stale ? 'verdict-price-stale' : 'verdict-price', {
				value: amount(price.value),
				currency: price.currency,
				date: shortDay(price.date)
			})
		: t('verdict-no-price');
}

/** "Last update failed" with its cause (E04-REQ-42, 43): neutral, a fact about the data. */
export function updateFailedText(failure: UpdateFailure): string {
	const id = failure.splits ? 'update-failed-splits' : 'update-failed';
	return t(id, { cause: causeText(failure.cause) });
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
	const parts = [
		positionText(verdict.position),
		priceText(study.price),
		...(study.last_update ? [updateFailedText(study.last_update)] : []),
		t('verdict-ratio', { ratio: ratioText(verdict.ratio) }),
		returnText(verdict),
		integrityText(verdict, study.price, study.state)
	];
	// The state by its short name only: the names and days of the state line would make the live
	// region read an unchanged verdict again after each entry of another member.
	if (study.state === 'changed') parts.push(t('study-state-changed'));
	return parts.join(' · ');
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

/** The state of a study in text (E03-REQ-101): draft, or who validated it and when; once changed,
 * also who changed it last and when (the latest revision). */
export function stateText(study: Study): string {
	const v = study.validation;
	if (!v) return t('validation-draft');
	if (study.state === 'changed') {
		return t('validation-changed-by', {
			name: v.by,
			date: momentDay(v.at),
			changer: study.revision.author,
			changed: momentDay(study.revision.at)
		});
	}
	return t('validation-validated-by', { name: v.by, date: momentDay(v.at) });
}

/** A signed gap, as the server gives it: « +3.75 », « −0.12 ». */
function signed(gap: string): string {
	if (gap.startsWith('-')) return `−${amount(gap.slice(1))}`;
	return /^0(\.0*)?$/.test(gap) ? `±${amount(gap)}` : `+${amount(gap)}`;
}

/** E01-REQ-38 to 41 — the validation read again under the current method: unchanged, or the range
 * moved, by how much, to review or confirmed by whom. */
export function rereadText(r: Rereading): string {
	const when = { method: r.method_version, date: momentDay(r.at) };
	const others = r.other_changes.length
		? ' ' +
			t('study-reread-others', {
				list: r.other_changes
					.map((k) => t(`study-reread-other-${k.replaceAll('_', '-')}`))
					.join(', ')
			})
		: '';
	if (!r.range_moved) return t('study-reread-unchanged', when) + others;
	// Moved, without the figures to say how: never « unchanged » beside « Confirm ».
	const moved =
		r.kept && r.now && r.change
			? t('study-reread-moved', {
					...when,
					low_from: amount(r.kept.low),
					low_to: amount(r.now.low),
					low_by: signed(r.change.low),
					buy_from: amount(r.kept.buy_top),
					buy_to: amount(r.now.buy_top),
					buy_by: signed(r.change.buy_top),
					hold_from: amount(r.kept.hold_top),
					hold_to: amount(r.now.hold_top),
					hold_by: signed(r.change.hold_top),
					high_from: amount(r.kept.high),
					high_to: amount(r.now.high),
					high_by: signed(r.change.high)
				})
			: t('study-reread-moved-unknown', when);
	const after =
		r.confirmed_by && r.confirmed_at
			? t('study-reread-confirmed', { name: r.confirmed_by, date: momentDay(r.confirmed_at) })
			: t('study-reread-to-review');
	return `${moved}${others} ${after}`;
}

/** The judgment that a proposed blocker leads to: the high estimate is proposed because the EPS
 * growth that gives it is not judged, so the item leads to that growth (UX review, item 1). Keyed
 * by the field's identity (checklist §2). */
export function proposedSource(field: string): string {
	return field === 'estimated_high_eps' ? 'projected_eps_growth_pct' : field;
}

/** The name of each of the four criteria (E03-REQ-103). */
export function criterionName(criterion: keyof Criteria): string {
	switch (criterion) {
		case 'ratio':
			return t('criterion-ratio');
		case 'relative_value':
			return t('criterion-relative-value');
		case 'low_zone':
			return t('criterion-low-zone');
		default:
			return t('criterion-appreciation');
	}
}

/** A criterion stated as a fact. */
export function criterionText(value: Criterion): string {
	if (value === 'met') return t('criterion-met');
	if (value === 'unmet') return t('criterion-unmet');
	if (value === 'unknown') return t('criterion-unknown');
	return t('criterion-withheld');
}

export const CRITERIA = ['ratio', 'relative_value', 'low_zone', 'appreciation'] as const;

/** What differs from the validation enough for the band (E03-REQ-104), in one sentence. */
export function bandText(study: Study): string | null {
	const v = study.validation;
	if (!v || v.differences.length === 0) return null;
	const list = v.differences
		.map((d: Difference) => {
			if (d === 'zone') return t('validation-difference-zone');
			if (d === 'method') return t('validation-difference-method');
			// E04-REQ-82 — the data that wait: the newest new year, or revised figures.
			if (d === 'new_data') {
				const year = study.new_data?.year ?? null;
				return year === null
					? t('validation-difference-new-data-revised')
					: t('validation-difference-new-data-year', { year: String(year) });
			}
			return t('validation-difference-criterion', { criterion: criterionName(d) });
		})
		.join(', ');
	return t('validation-band', { date: momentDay(v.at), list });
}

/** The name of a figure of the comparison (E03-REQ-105). */
export function rowName(key: ComparedRow['key']): string {
	if (key.startsWith('criterion_')) {
		return criterionName(key.slice('criterion_'.length) as keyof Criteria);
	}
	return t(`validation-row-${key.replaceAll('_', '-')}`);
}

/** One side of a figure of the comparison, in words; `—` when there is none. */
export function rowValue(row: ComparedRow, side: 'validated' | 'present'): string {
	// No present figures: each validated one stands beside "—".
	if (row[side] === null) return t('study-none');
	switch (row.key) {
		case 'position':
			return positionText(row[side]);
		case 'ratio':
			return ratioText(row[side]);
		case 'method':
			return row[side];
		case 'start':
			return startText(row[side]);
		case 'criterion_ratio':
		case 'criterion_relative_value':
		case 'criterion_low_zone':
		case 'criterion_appreciation':
			return criterionText(row[side]);
		default: {
			const value = row[side];
			if (value === null) return t('study-none');
			const percent = ['relative_value', 'appreciation', 'total_return'].includes(row.key);
			return percent ? `${amount(value)} %` : amount(value);
		}
	}
}

/** What blocks a validation, grouped as the panel lists it (E03-REQ-91): one item for the
 * figures of each kind, one for each judgment, each leading to its first place. */
export function blockerItems(
	blockers: Blocker[],
	judgment: (field: string) => string
): { key: string; text: string; place: Blocker }[] {
	const items: { key: string; text: string; place: Blocker }[] = [];
	const counted = new Map<string, { count: number; place: Blocker }>();
	for (const b of blockers) {
		if (b.kind === 'suspicious' || b.kind === 'to_review' || b.kind === 'missing' || b.kind === 'currency') {
			const seen = counted.get(b.kind);
			if (seen) seen.count += 1;
			else {
				const entry = { count: 1, place: b };
				counted.set(b.kind, entry);
				items.push({ key: b.kind, text: '', place: b });
			}
			continue;
		}
		if (b.kind === 'waiting_split') {
			const text = t('validation-blocker-waiting-split', splitNames(b));
			items.push({ key: `${b.kind}:${b.date}`, text, place: b });
			continue;
		}
		const key = 'field' in b ? `${b.kind}:${b.field}` : b.kind;
		let text: string;
		switch (b.kind) {
			case 'proposed':
				text = t('validation-blocker-proposed', {
					judgment: judgment(proposedSource(b.field)),
					result: judgment(b.field)
				});
				break;
			case 'empty_judgment':
				text = t('validation-blocker-empty', { judgment: judgment(b.field) });
				break;
			default:
				text = t(`validation-blocker-${b.kind.replaceAll('_', '-')}`);
		}
		items.push({ key, text, place: b });
	}
	for (const item of items) {
		const seen = counted.get(item.key);
		if (!seen) continue;
		const id = `validation-blocker-${item.key.replaceAll('_', '-')}`;
		item.text = t(id, { count: seen.count });
	}
	return items;
}

/** The ratio of a split, new shares first, and its date, in the formats of the member. */
export const splitNames = (split: {
	new_shares: string;
	old_shares: string;
	date: string;
	symbol?: string;
}) => ({
	ratio: `${amount(split.new_shares)}:${amount(split.old_shares)}`,
	date: shortDay(split.date),
	symbol: split.symbol ?? ''
});

/** E04-REQ-85 — the name of a per-share value that a split moves: a judgment, or a typed figure
 * with its year. */
export function perShareName(value: { name: string; year: number | null }): string {
	const names: Record<string, string> = {
		estimated_high_eps: 'study-j-estimated-high-eps',
		estimated_low_eps: 'study-j-estimated-low-eps',
		recent_severe_low: 'study-j-recent-severe-low',
		present_full_year_dividend: 'study-j-present-full-year-dividend',
		eps: 'study-kind-eps',
		high_price: 'study-kind-high-price',
		low_price: 'study-kind-low-price',
		dividend_per_share: 'study-kind-dividend',
		book_value_per_share: 'study-kind-book-value'
	};
	const name = names[value.name] ? t(names[value.name]!) : value.name;
	return value.year === null ? name : `${name} ${value.year}`;
}

/** A refusal about a split, its date in the member's format and its figure named. */
export function splitRefusalText(refusal: Refusal): string {
	if (refusal.code === 'split_beside_another') {
		const date = String(refusal.params.date ?? '');
		const [n = '', o = ''] = String(refusal.params.ratio ?? '').split(':');
		return t('error-split-beside-another', {
			date: shortDay(date),
			ratio: `${amount(n)}:${amount(o)}`
		});
	}
	if (refusal.code === 'split_figure_missing') {
		const figure = perShareName({ name: String(refusal.params.figure ?? ''), year: null });
		return t('error-split-figure-missing', { figure, year: String(refusal.params.year ?? '') });
	}
	// In the question of a split, what to do next (review of #335).
	if (refusal.code === 'study_locked') {
		return t('split-error-study-locked', { name: String(refusal.params.name ?? '') });
	}
	if (refusal.code === 'stale_version') return t('split-error-stale-version');
	return refusal.text();
}

/** E04-REQ-29 — what a split to decide suspends, or that it is only announced. */
export function splitText(split: OpenSplit): string {
	const names = splitNames(split);
	if (split.state === 'announced') return t('split-announced', names);
	if (split.state === 'unlisted') return t('split-unlisted', names);
	return t('split-waiting', names);
}

/** E01-REQ-23 — the name of a starting point. */
export function startName(start: ProjectionStart): string {
	if (start === 'latest_fiscal_year') return t('study-j-start-fiscal');
	if (start === 'trend_line') return t('study-j-start-line');
	return t('study-j-start-ttm');
}

/** dd.mm.yyyy of a `YYYY-MM-DD` day. */
const dayOf = (iso: string) => iso.split('-').reverse().join('.');

/** E01-REQ-26 — the start of a projection in words, with why the trailing twelve months did
 * not serve; the server gives every figure. */
export function startText(start: StartShown | null | undefined): string {
	if (!start) return '—';
	const why = (f: StartFallback | null | undefined) => {
		if (!f) return '';
		switch (f.reason) {
			case 'no_ttm':
				return t('study-start-fallback-no-ttm');
			case 'ttm_not_positive':
				return t('study-start-fallback-ttm-not-positive');
			case 'ttm_other_currency':
				return t('study-start-fallback-ttm-other-currency', {
					ttm: f.ttm,
					statements: f.statements
				});
			case 'ttm_older_than_latest_year':
				return t('study-start-fallback-ttm-older');
			case 'ttm_sales_not_same_end':
				return t('study-start-fallback-ttm-sales-not-same-end');
			case 'ttm_sales_not_collected':
				return t('study-start-fallback-ttm-sales-not-collected');
		}
	};
	const withWhy = (main: string, f: StartFallback | null | undefined) => {
		const reason = why(f);
		return reason ? `${main} (${reason})` : main;
	};
	if (start.none !== undefined) {
		if (start.none === 'no_usable_year') return t('study-start-none-no-year');
		if (start.none === 'no_line') return t('study-start-none-no-line');
		return withWhy(t('study-start-none-not-positive'), start.fallback);
	}
	const value = amount(start.value ?? '');
	const year = String(start.year);
	const main =
		start.basis === 'trailing_twelve_months'
			? start.period_end
				? t('study-start-ttm', { date: dayOf(start.period_end), value })
				: t('study-start-ttm-undated', { value })
			: start.basis === 'latest_fiscal_year'
				? t('study-start-fiscal', { year, value })
				: t('study-start-line', { year, value });
	const notes = [why(start.fallback)];
	if (start.left_out?.length) {
		notes.push(t('study-start-left-out', { years: start.left_out.join(', ') }));
	}
	const said = notes.filter((n) => n !== '');
	return said.length ? `${main} (${said.join('; ')})` : main;
}

