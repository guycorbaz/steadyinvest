// Calls to the server. A refusal carries a code and its values, never a sentence.
import { amount, causeText, hasText, shortDay, t, type Language, type NumberFormat } from './text.svelte';

export type AccessLevel = 'read_only' | 'studies' | 'administrator';
export const ACCESS_LEVELS: AccessLevel[] = ['read_only', 'studies', 'administrator'];
export type Member = {
	name: string;
	access_level: AccessLevel;
	language: Language;
	must_change_password: boolean;
	number_format: NumberFormat;
	/** The growth chart's axes, saved for the member (story 3.11, E03-REQ-147). */
	chart_axes: ChartAxes;
};
/** One semi-log axis, as on the NAIC form, or sales left and the per-share values right. */
export type ChartAxes = 'one' | 'separate';
export type Installation = {
	version: string;
	needs_setup: boolean;
	member: Member | null;
};

/** The values of a refusal that are counts to show in the member's format (E04-REQ-115). */
const COUNTS = new Set(['used', 'budget']);

export class Refusal extends Error {
	constructor(
		readonly code: string,
		readonly params: Record<string, string | number> = {}
	) {
		super(code);
	}

	/** The sentence, in the language of the moment. A count of calls is written in the member's
	 * number format, as the "Data provider" page writes it. */
	text(): string {
		const id = `error-${this.code.replaceAll('_', '-')}`;
		const params = Object.fromEntries(
			Object.entries(this.params).map(([name, value]) => [
				name,
				COUNTS.has(name) && typeof value === 'number' ? amount(String(value)) : value
			])
		);
		// A day and a quantity of a refusal of the portfolio (E05-REQ-32, 36).
		if (typeof params.on === 'string') params.on = shortDay(params.on);
		if (this.code === 'rate_needed' && typeof params.date === 'string')
			params.date = shortDay(params.date);
		if (typeof params.session === 'string') params.session = shortDay(params.session);
		if (typeof params.held === 'string') params.held = amount(params.held);
		if (typeof params.missing === 'string') params.missing = amount(params.missing);
		// The split a refusal names (review of #375): its day and its ratio in the member's format.
		if (typeof params.split_date === 'string') params.split_date = shortDay(params.split_date);
		if (typeof params.ratio === 'string' && this.code === 'more_than_held_split_waiting') {
			const [n = '', o = ''] = params.ratio.split(':');
			params.ratio = `${amount(n)}:${amount(o)}`;
		}
		if (typeof params.proposed === 'string') params.proposed = amount(params.proposed);
		if (this.code === 'settled_above_net' && typeof params.max === 'string')
			params.max = amount(params.max);
		return hasText(id) ? t(id, params) : t('error-internal');
	}
}

// Longer than the server itself waits: past it, nobody answers any more.
const WAIT_MS = 35_000;

async function ask<T>(method: string, path: string, body?: unknown): Promise<T> {
	let response: Response;
	try {
		response = await fetch(`/app/${path}`, {
			method,
			headers: body === undefined ? {} : { 'content-type': 'application/json' },
			body: body === undefined ? undefined : JSON.stringify(body),
			signal: AbortSignal.timeout(WAIT_MS)
		});
	} catch {
		throw new Refusal('server_unreachable');
	}
	if (response.status === 204) return undefined as T;
	let answer;
	try {
		answer = await response.json();
	} catch {
		// Not this server's answer: a proxy speaks for it.
		throw new Refusal('server_unreachable');
	}
	if (!response.ok) throw new Refusal(answer.code ?? 'internal', answer.params);
	return answer;
}

export const readInstallation = () => ask<Installation>('GET', 'state');
export const signIn = (name: string, password: string) =>
	ask<{ member: Member }>('POST', 'sign-in', { name, password });
export const signOut = () => ask<void>('POST', 'sign-out');
export const setUp = (code: string, name: string, password: string, language: Language) =>
	ask<{ member: Member }>('POST', 'setup', { code, name, password, language });
export const saveLanguage = (language: Language) => ask<void>('PUT', 'language', { language });
export const saveNumberFormat = (number_format: NumberFormat) =>
	ask<void>('PUT', 'number-format', { number_format });
export const saveChartAxes = (chart_axes: ChartAxes) =>
	ask<void>('PUT', 'chart-axes', { chart_axes });
export const changePassword = (current: string | null, password: string) =>
	ask<void>('PUT', 'password', { current, password });

export type ListedMember = {
	id: string;
	name: string;
	access_level: AccessLevel;
	closed: boolean;
	you: boolean;
};
export const readMembers = () => ask<{ members: ListedMember[] }>('GET', 'members');
export const createMember = (name: string, access_level: AccessLevel) =>
	ask<{ name: string; temporary_password: string }>('POST', 'members', {
		name,
		access_level
	});
export const saveAccessLevel = (id: string, access_level: AccessLevel) =>
	ask<void>('PUT', `members/${id}/access-level`, { access_level });
export const resetPassword = (id: string) =>
	ask<{ temporary_password: string }>('POST', `members/${id}/password`);
export const closeMember = (id: string) => ask<void>('POST', `members/${id}/close`);

/** One request of an agent, from the log (E07-REQ-17). */
export type AgentRequest = {
	at: string;
	/** `null`: its address is no function. */
	function: string | null;
	status: number;
	/** The code of the refusal; `null` when it was served. */
	refusal: string | null;
};
export type AgentKey = {
	id: string;
	name: string;
	member: string;
	access_level: AccessLevel;
	member_closed: boolean;
	password_temporary: boolean;
	created_by: string;
	created_at: string;
	/** The latest request, served or refused. */
	last_used_at: string | null;
	revoked: { by: string; at: string } | null;
	requests: AgentRequest[];
};
export type AgentKeys = { keys: AgentKey[]; unknown_requests: AgentRequest[] };
export const readAgentKeys = () => ask<AgentKeys>('GET', 'agent-keys');
/** The answer holds the value of the key, which nothing gives again. */
export const createAgentKey = (name: string, member: string) =>
	ask<{ name: string; value: string }>('POST', 'agent-keys', { name, member });
export const revokeAgentKey = (id: string) => ask<void>('POST', `agent-keys/${id}/revocation`);

/** A candidate that an agent proposed (epic 7, story 4). Its name, text and links are the agent's,
 * untrusted: the page shows them as plain text. */
export type Candidate = {
	id: string;
	kind: 'candidate';
	symbol: string;
	company_name: string;
	text: string;
	links: string[];
	key: { name: string; revoked: boolean };
	proposed_at: string;
	decision: { kind: 'accepted' | 'rejected'; by: string; at: string } | null;
	/** The symbol is on the watchlist now. */
	listed: boolean;
};
/** A value that an agent proposed for a numeric judgment of a study (epic 7, story 5). Its text
 * and links are the agent's, untrusted; the value is checked by the server as a typed one. */
export type JudgmentProposal = {
	id: string;
	kind: 'judgment';
	study: string;
	symbol: string;
	company_name: string | null;
	field: DecimalJudgment;
	/** Exact decimals as text. */
	value: string;
	/** For a per-share value; `null` for a P/E or a growth. */
	currency: string | null;
	/** The revision that the agent read, and the value of the judgment in it. */
	study_version: number;
	value_then: string | null;
	/** The judgment in the latest revision of the study. */
	value_now: string | null;
	version_now: number;
	text: string;
	links: string[];
	key: { name: string; revoked: boolean };
	proposed_at: string;
	decision: {
		kind: 'accepted' | 'rejected';
		by: string;
		at: string;
		/** The revision that holds an accepted value; `null` when it was in use already. */
		revision: number | null;
	} | null;
};
export type AgentProposal = Candidate | JudgmentProposal;
export type Candidates = { proposals: AgentProposal[]; may_decide: boolean };
export const readProposals = () => ask<Candidates>('GET', 'proposals');
export type Decided = { symbol: string; listed_before: boolean };
export const acceptProposal = (id: string) => ask<Decided>('POST', `proposals/${id}/acceptance`);
export const rejectProposal = (id: string) => ask<Decided>('POST', `proposals/${id}/rejection`);

export type MailSettings = {
	host: string;
	port: number;
	encryption: string;
	user: string;
	sender: string;
};
export const readMail = () =>
	ask<{ settings: MailSettings | null; password_set: boolean }>('GET', 'mail');
/** With an empty password, the saved one stays. */
export const saveMail = (settings: MailSettings & { password: string }) =>
	ask<void>('PUT', 'mail', settings);
export const sendTestMail = (to: string) => ask<void>('POST', 'mail/test', { to });

export type BackupFile = {
	name: string;
	kind: string;
	at: string;
	bytes: number;
};
export type BackupState = {
	/** `stopped`: the server stopped before the backup ended; the page names that reason. */
	last: { at: string; reason: string | null; stopped: boolean } | null;
	files: BackupFile[];
	folder_reason: string | null;
	/** A backup is being written, nightly or requested. */
	running: boolean;
};
export const readBackups = () => ask<BackupState>('GET', 'backups');
/** Starts a backup and answers at once with its moment: its result comes under that moment. */
export const requestBackup = () => ask<{ at: string }>('POST', 'backups');
/** E03-REQ-117 — the PDF of a study, in the reader's language, and the name the server gives it;
 * a refusal as any other. */
export async function readStudyPdf(id: string): Promise<{ pdf: Blob; name: string }> {
	let response: Response;
	try {
		response = await fetch(`/app/studies/${encodeURIComponent(id)}/pdf`, {
			signal: AbortSignal.timeout(WAIT_MS)
		});
	} catch {
		throw new Refusal('server_unreachable');
	}
	if (!response.ok) {
		let answer;
		try {
			answer = await response.json();
		} catch {
			throw new Refusal('server_unreachable');
		}
		throw new Refusal(answer.code ?? 'internal', answer.params);
	}
	const disposition = response.headers.get('content-disposition') ?? '';
	const name = /filename="([^"]+)"/.exec(disposition)?.[1] ?? 'study.pdf';
	return { pdf: await response.blob(), name };
}
export const backupAddress = (name: string) => `/app/backups/${encodeURIComponent(name)}`;

/** Of the key, only whether one is saved. */
export const readProvider = () => ask<{ key_saved: boolean }>('GET', 'provider');
export const saveProviderKey = (key: string) => ask<void>('PUT', 'provider', { key });

/** An update of the prices from the provider, as the log keeps it. `stop` and `cause` are codes. */
export type Run = {
	id: string;
	kind: string;
	started_at: string;
	/** `null` while it is going, and for one that was cut with its server (`stop` says so). */
	ended_at: string | null;
	stop: string | null;
	updated: number;
	failed: { symbol: string; phase: string; cause: string }[];
	/** The currencies whose rate to CHF was not updated (E04-REQ-55). */
	rates_failed: { currency: string; cause: string }[];
	calls: number;
	/** The first and the last session that the run brought, `YYYY-MM-DD` (E04-REQ-60). */
	sessions: { first: string; last: string } | null;
};
/** A currency in use and its latest rate to CHF, an exact decimal as text; none while no run stored
 * one (E04-REQ-54). */
export type Rate = { currency: string; rate: string | null; session: string | null };
export type RunState = {
	budget: number;
	/** The pause of a run between two requests, in seconds (E04-REQ-100). */
	run_pause: number;
	/** The securities of the next run (E04-REQ-101). */
	securities: number;
	/** The currencies in use other than CHF, one request each in a run of all. */
	rates: Rate[];
	/** The statements are fetched at every run, not once a week (E04-REQ-62). */
	statements_daily: boolean;
	/** The calls of the provider's day, in universal time: runs and members together. */
	calls_today: number;
	limit_reached: boolean;
	running: boolean;
	/** The last 30, the latest first. */
	runs: Run[];
	/** Of every followed or studied security (E04-REQ-29). */
	open_splits: OpenSplit[];
};
/** A split to decide. */
export type OpenSplit = {
	id: string;
	symbol: string;
	study: string | null;
	date: string;
	new_shares: string;
	old_shares: string;
	/** `announced` suspends nothing before its date; `unlisted`: the provider lists it no longer. */
	state: 'announced' | 'waiting' | 'unlisted';
	/** It rebases the yearly highs and lows until a member decides. */
	in_use: boolean;
	/** "Keep": no longer listed and in use, so that nothing moves (the server's rule). */
	keeps: boolean;
};
/** E04-REQ-32 */
export const rejectSplit = (id: string) =>
	ask<void>('POST', `splits/${encodeURIComponent(id)}/rejection`);
/** E04-REQ-85 — what confirming a split does: each per-share judgment (by its field) and typed
 * figure (by its kind and year) of the study, before and after, as exact decimals in text. */
export type SplitQuestion = {
	id: string;
	symbol: string;
	study: string | null;
	date: string;
	new_shares: string;
	old_shares: string;
	/** `false`: "keep" of an entry no longer listed. */
	listed: boolean;
	/** `false`: the figures are on the new shares already, nothing is fetched nor divided. */
	rescales: boolean;
	/** "Keep", the rule of the line: no longer listed and in use. */
	keeps: boolean;
	values: { name: string; year: number | null; before: string; after: string }[];
};
export const readSplitQuestion = (id: string) =>
	ask<SplitQuestion>('GET', `splits/${encodeURIComponent(id)}/confirmation`);
/** E04-REQ-84 — confirm a waiting split, or keep one no longer listed. */
export const confirmSplit = (id: string) =>
	ask<void>('POST', `splits/${encodeURIComponent(id)}/confirmation`);
export const readRuns = () => ask<RunState>('GET', 'provider/runs');
/** Starts a run and answers at once with its identifier. */
export const startRun = () => ask<{ id: string }>('POST', 'provider/runs');
export const saveDailyBudget = (daily_calls: number) =>
	ask<void>('PUT', 'provider/budget', { daily_calls });
/** E04-REQ-100 — from the next run on. */
export const saveRunPause = (seconds: number) => ask<void>('PUT', 'provider/pause', { seconds });

/** E04-REQ-38 — the update time and the zone of the installation; `time` is null while off. The next
 * run is a day and a time of that zone. */
export type Schedule = {
	time: string | null;
	zone: string;
	/** False when the server does not know the saved zone: no scheduled run starts. */
	zone_known: boolean;
	next: { day: string; time: string } | null;
	suggested_time: string;
	suggested_zone: string;
};

export const readSchedule = () => ask<Schedule>('GET', 'provider/schedule');

/** E04-REQ-35, 37 — `null` turns scheduling off and keeps the zone. */
export const saveSchedule = (time: string | null, zone: string) =>
	ask<void>('PUT', 'provider/schedule', { time, zone });

/** A company as the provider names it; `null` for what it does not say. */
export type Company = {
	name: string | null;
	exchange: string | null;
	quote_currency: string;
	statement_currency: string | null;
};
/** Why the last update of a security failed (E04-REQ-41): the code of its cause, and whether
 * its split feed failed, so that no price was asked. */
export type UpdateFailure = { cause: string; splits: boolean };
/** Decimals travel as strings: the browser calculates nothing. */
export type WatchedSecurity = {
	symbol: string;
	company: Company | null;
	price: { value: string; currency: string; date: string } | null;
	/** The session of the price is more than 7 calendar days before today (E04-REQ-50). */
	stale: boolean;
	/** The last update of the security failed, and why (E04-REQ-42). */
	last_update: UpdateFailure | null;
	/** The day from which EODHD did not know the ticker on 7 runs in a row (E04-REQ-49). */
	not_found_since: string | null;
	/** Where the price stood at the latest validation of its study (E03-REQ-13). */
	zone: Position;
	followed_by: string;
	followed_at: string;
	study: string | null;
	/** That study is archived: the row says so beside its link (E03-REQ-195, 203). */
	study_archived: boolean;
	/** Its study has new data waiting (E04-REQ-68). */
	new_data: boolean;
	open_splits: OpenSplit[];
};
/** `study`: the study the security already has. */
export const lookUp = (ticker: string) =>
	ask<Company & { symbol: string; study: string | null }>('POST', 'securities/fetch', { ticker });
/** `unknown_zone`: the saved time zone that the server does not know; days count in
 * Europe/Zurich. */
export const readWatchlist = () =>
	ask<{ securities: WatchedSecurity[]; unknown_zone: string | null }>('GET', 'watchlist');
export const follow = (ticker: string) => ask<void>('POST', 'watchlist', { ticker });
export const stopFollowing = (ticker: string) => ask<void>('POST', 'watchlist/remove', { ticker });
/** "Update the selection" (E04-REQ-102): starts a run and answers at once with its identifier. */
export const updateSelection = (tickers: string[]) =>
	ask<{ id: string }>('POST', 'watchlist/update', { tickers });

/**
 * How a run of one security went (E04-REQ-106): done, failed with the code of its cause (`splits`:
 * its split feed could not be read, so no price was asked), or still going after 25 seconds.
 */
export type OneUpdate =
	| { state: 'done' }
	| { state: 'failed'; splits: boolean; cause: string }
	| { state: 'going' };
/** "Update" on a watchlist line (E04-REQ-103). */
export const updateOne = (ticker: string) => ask<OneUpdate>('POST', 'securities/update', { ticker });

/** A run of one security that did not update it: its cause, in the language of the moment. */
export class UpdateFailed extends Refusal {
	constructor(
		readonly symbol: string,
		readonly failure: { splits: boolean; cause: string }
	) {
		super('update_failed');
	}

	override text(): string {
		const cause = causeText(this.failure.cause);
		const id = this.failure.splits ? 'one-failed-splits' : 'one-failed';
		return t(id, { symbol: this.symbol, cause });
	}
}

export type StudyLine = {
	id: string;
	symbol: string;
	company_name: string | null;
	/** `null`: the study could not be calculated; the server's log says why. */
	state: 'draft' | 'validated' | 'changed' | null;
	/** The latest validation at the latest price (story 3.13); `null` for a draft. */
	zone: Position;
	ratio: Ratio | null;
	return: Figure;
	eps_growth: Figure;
	range: Figure;
	provisional: boolean | null;
	/** Why it is provisional: a split waits for a member. */
	split_waiting: boolean | null;
	/** The session of the latest known price, `YYYY-MM-DD`, and whether it is stale. */
	price_date: string | null;
	price_stale: boolean;
	validated_at: string | null;
	validated_by: string | null;
	editor: string | null;
	/** The number of notes, corrections included. */
	notes: number;
	/** New data waits beside it (E04-REQ-68). */
	new_data: boolean;
	/** E01-REQ-40 — its validation, read again under the current method, moved its range. */
	to_review: boolean;
	created_by: string;
	created_at: string;
	/** Archived: left out of the list unless « Show archived » is ticked (E03-REQ-193). */
	archived: Archiving | null;
};
/** Who archived a study, when, and why if they said (E03-REQ-187). */
export type Archiving = { by: string; at: string; reason: string | null };
export const readStudies = () => ask<{ studies: StudyLine[] }>('GET', 'studies');
export type NewStudy = {
	ticker: string;
	empty?: boolean;
	currency?: string;
	company_name?: string;
};
export const createStudy = (study: NewStudy) =>
	ask<{ id: string; existed: boolean }>('POST', 'studies', study);

/** One revision of a figure, for the details of a cell. */
export type FactRevision = {
	value: string;
	currency: string;
	at: string;
	author: string | null;
	revision: number;
};
/** A fact cell: `value` rounded for display, `exact` as stored. */
export type FactCell = FactRevision & {
	exact: string;
	/** `rescaled`: the exact rescale of an accepted value, made by a confirmed split. */
	source: 'provider' | 'typed' | 'rescaled';
	provider: string;
	/** Untagged until a member checks it (E03-REQ-39); untagged and not suspicious, it is
	 * trusted (E03-REQ-128). */
	tag: 'to_review' | 'validated' | null;
	earlier: FactRevision[];
	/** Why a check flags it, tagged or not (E03-REQ-129). */
	suspicious: SuspiciousReason | null;
	/** Typed by hand: the EODHD value it replaces, if any (E03-REQ-138). */
	replaces: { value: string; provider: string; at: string } | null;
};
/** Why a check flags a figure (E03-REQ-129): codes and figures, the page writes the words. */
export type SuspiciousReason =
	| { reason: 'change'; from: number; change: string }
	| { reason: 'sign_change'; from: number }
	| { reason: 'missing'; before: number; after: number }
	| { reason: 'does_not_add_up' | 'high_below_low' };
/** A figure that a check flags and that no member checked yet (E03-REQ-131). */
export type Suspicious = SuspiciousReason & { figure: YearlyKind; year: number };
/** A figure typed by hand in the window (E03-REQ-141). */
export type TypedFigure = {
	figure: YearlyKind;
	year: number;
	author: string | null;
	at: string;
	/** Typed for a year outside the ten years that the study shows: not used. */
	outside: boolean;
};
export const YEARLY_KINDS = [
	'sales',
	'eps',
	'high_price',
	'low_price',
	'dividend_per_share',
	'pre_tax_profit',
	'book_value_per_share'
] as const;
export type YearlyKind = (typeof YEARLY_KINDS)[number];
export type StudyYear = {
	year: number;
	cells: Record<YearlyKind, FactCell | null>;
};
/** A line through the years, or the reason there is none. */
export type Line =
	| { growth: string; spread: string; first: number; last: number }
	| { reason: 'not_positive'; year: number }
	| { reason: 'too_few_years'; kept: number }
	| { reason: 'out_of_range' };
type Figure = string | null;
/** The growth that a line proposes while its judgment is empty, and its warnings (AD-6). */
export type Proposal = {
	growth: string;
	spread: string;
	warnings: ('fast_growth' | 'irregular')[];
} | null;
export type Ratio = { kind: 'ratio'; value: string } | { kind: 'unbounded' } | { kind: 'unknown' };
/** The verdict bar (E03-REQ-77 to 82): calculated by the server, shown by the page. */
export type Position = 'buy' | 'hold' | 'sell' | 'forecast_to_review' | 'above_forecast_high' | null;
/** A criterion as a fact: met, unmet, unknown (inputs insufficient), withheld (the price is
 * outside the forecast range). */
export type Criterion = 'met' | 'unmet' | 'unknown' | 'withheld';
/** The four SSG criteria (E03-REQ-103). */
export type Criteria = {
	ratio: Criterion;
	relative_value: Criterion;
	low_zone: Criterion;
	appreciation: Criterion;
};
export type Verdict = {
	position: Position;
	ratio: Ratio;
	return: Figure;
	integrity: 'full' | 'provisional';
	reasons: (
		| 'waiting_split'
		| 'review'
		| 'missing'
		| 'to_review'
		| 'proposed'
		| 'stale'
		| 'low_confidence'
	)[];
	criteria: Criteria | null;
};
/** What blocks a validation, with its place (E03-REQ-91). */
export type Blocker =
	| { kind: 'waiting_split'; date: string; new_shares: string; old_shares: string }
	| { kind: 'suspicious' | 'to_review' | 'missing'; figure: YearlyKind; year: number }
	| { kind: 'currency'; figure: YearlyKind; year: number; currency: string }
	| { kind: 'proposed' | 'empty_judgment'; field: DecimalJudgment }
	| {
			kind:
				| 'review'
				| 'rationale'
				| 'stale_price'
				| 'missing_price'
				| 'few_years'
				| 'no_figures'
				| 'not_full'
				| 'already_validated';
	  };
/** What differs from the validation enough to show the band (E03-REQ-104). */
export type Difference =
	| 'zone'
	| 'ratio'
	| 'relative_value'
	| 'low_zone'
	| 'appreciation'
	| 'method'
	/** E04-REQ-82 — data wait beside the study. */
	| 'new_data';
/** One figure of the comparison (E03-REQ-105): numbers are display strings; the position, the
 * criteria, the ratio and the method are codes. `present` is null when the present figures do
 * not calculate together. */
export type ComparedRow =
	| { key: 'position'; validated: Position; present: Position | null; differs: boolean }
	| { key: 'ratio'; validated: Ratio; present: Ratio | null; differs: boolean }
	| {
			key:
				| 'criterion_ratio'
				| 'criterion_relative_value'
				| 'criterion_low_zone'
				| 'criterion_appreciation';
			validated: Criterion;
			present: Criterion | null;
			differs: boolean;
	  }
	| { key: 'method'; validated: string; present: string | null; differs: boolean }
	/** E01-REQ-27 — the start of the earnings projection, validated and present. */
	| { key: 'start'; validated: StartShown | null; present: StartShown | null; differs: boolean }
	| {
			key:
				| 'price'
				| 'relative_value'
				| 'appreciation'
				| 'total_return'
				| 'forecast_low'
				| 'buy_top'
				| 'hold_top'
				| 'forecast_high';
			validated: Figure;
			present: Figure;
			differs: boolean;
	  };
/** The latest validation of a study (E03-REQ-98). */
/** The latest validation read at the latest known price by the server (story 3.13): the same
 * computation in the list and on the study page. Figures are decimal strings. */
export type AtPrice = {
	position: Position;
	ratio: Ratio;
	/** The projected total annual return of §5, % a year. */
	return: Figure;
	/** The judged projected EPS growth of the validation, % a year. */
	eps_growth: Figure;
	/** Where the price stands in the forecast range: 0 at the low, 100 at the high, outside 0–100
	 * beyond them (E03-REQ-186). */
	range: Figure;
	/** The price is stale or a split waits. */
	provisional: boolean;
	/** Why it is provisional: a split waits for a member. */
	split_waiting: boolean;
	/** E01-REQ-27 — the start the validation recorded, on the shares of now. */
	start: StartShown | null;
	/** The validation recorded no start (before ssg-1.7.0): the trend line, its rule. */
	start_of_its_rule: boolean;
};
/** The starting point of the projections (E01-REQ-23). */
export type ProjectionStart = 'trailing_twelve_months' | 'latest_fiscal_year' | 'trend_line';
/** Why the latest fiscal year stands in for the trailing twelve months (E01-REQ-24, 32). */
export type StartFallback =
	| { reason: 'no_ttm' | 'ttm_not_positive' | 'ttm_sales_not_same_end' | 'ttm_sales_not_collected' }
	| { reason: 'ttm_other_currency'; ttm: string; statements: string }
	| { reason: 'ttm_older_than_latest_year'; period_end: string };
/** The start of a projection, as the server says it (E01-REQ-26), or why there is none. */
export type StartShown =
	| {
			basis: ProjectionStart;
			value: string | null;
			year: number;
			period_end: string | null;
			fallback: StartFallback | null;
			/** For the latest fiscal year: the later years left out of the lines, which it skips. */
			left_out?: number[];
			none?: undefined;
	  }
	| { none: 'no_usable_year' | 'no_line' | 'latest_year_not_positive'; fallback?: StartFallback | null };
export type Validation = {
	by: string;
	at: string;
	revision: number;
	differences: Difference[];
	rows: ComparedRow[];
	at_price: AtPrice | null;
	/** E01-REQ-38 to 41 — read again under the current method: its verdict is the one in force. */
	rereading: Rereading | null;
};
/** The forecast range of a verdict, as shown. */
export type RangeShown = { low: string; buy_top: string; hold_top: string; high: string };
/** A validation read again under a later method (E01-REQ-38 to 41). */
export type Rereading = {
	/** What « Confirm the new range » names. */
	id: string;
	/** `1.8.0` */
	method_version: string;
	at: string;
	range_moved: boolean;
	/** The range moved and no member confirmed it yet. */
	to_review: boolean;
	/** The range kept at the validation, and the one in force. */
	kept: RangeShown | null;
	now: RangeShown | null;
	/** By how much each bound moved. */
	change: RangeShown | null;
	/** The parts of the verdict, beside the range, that changed: `quality`, `zone`, `ratio`,
	 * `relative_value`, `low_zone`, `appreciation`, `total_return`. */
	other_changes: string[];
	confirmed_by: string | null;
	confirmed_at: string | null;
};
export type Trend = 'up' | 'even' | 'down' | null;
export type Figures = {
	low_confidence: boolean;
	s1: {
		sales_growth: Figure;
		eps_growth: Figure;
		sales_line: Line;
		eps_line: Line;
		projected_sales_growth: Figure;
		projected_eps_growth: Figure;
		sales_proposal: Proposal;
		eps_proposal: Proposal;
		/** The latest usable year's EPS against the line, percent (negative below it). */
		eps_gap: Figure;
		/** E03-REQ-153 — the latest usable year's sales (in millions, as the chart) and EPS. */
		latest: {
			sales: { year: number; value: string } | null;
			eps: { year: number; value: string } | null;
		};
		/** E01-REQ-26, 28 — where each projection starts. Sales in millions. */
		eps_start: StartShown;
		sales_start: StartShown;
	};
	s2: {
		rows: { year: number; a: Figure; b: Figure }[];
		avg_a: Figure;
		avg_b: Figure;
		avg_a_years: number;
		avg_b_years: number;
		trend_a: Trend;
		trend_b: Trend;
	};
	s3: {
		rows: {
			year: number;
			a: Figure;
			b: Figure;
			c: Figure;
			d: Figure;
			e: Figure;
			f: Figure;
			g: Figure;
			h: Figure;
		}[];
		avg_d: Figure;
		avg_e: Figure;
		avg_g: Figure;
		avg_h: Figure;
		avg_pe: Figure;
		current_pe: Figure;
		relative_value: Figure;
	};
	s4: {
		high_pe: Figure;
		high_eps: Figure;
		high_eps_source: 'entered' | 'judged_growth' | 'proposed' | null;
		forecast_high: Figure;
		low_pe: Figure;
		low_eps: Figure;
		candidates: { a: Figure; b: Figure; c: Figure; d: Figure };
		option: 'a' | 'b' | 'c' | 'd';
		forecast_low: Figure;
		zones: {
			low: string;
			buy_top: string;
			hold_top: string;
			high: string;
		} | null;
		ratio: Ratio;
		target: Figure;
	};
	s5: {
		present_yield: Figure;
		avg_yield: Figure;
		yield_payout: Figure;
		yield_high_pe: Figure;
		appreciation: Figure;
		annual_appreciation: Figure;
		total_return: Figure;
	};
};
export const DECIMAL_JUDGMENTS = [
	'judged_avg_high_pe',
	'judged_avg_low_pe',
	'estimated_high_eps',
	'estimated_low_eps',
	'projected_sales_growth_pct',
	'projected_eps_growth_pct',
	'recent_severe_low',
	'present_full_year_dividend'
] as const;
export type DecimalJudgment = (typeof DECIMAL_JUDGMENTS)[number];
/** The judgments drawn as lines that the lock holder drags on the charts (E03-REQ-85). */
export type LineJudgment =
	| 'judged_avg_high_pe'
	| 'judged_avg_low_pe'
	| 'projected_sales_growth_pct'
	| 'projected_eps_growth_pct';
/** A growth on the semi-log chart, from the line's latest kept year to the horizon: judged, or
 * proposed while the growth is not judged (E03-REQ-84). */
export type Projection = {
	from: { year: number; value: string; basis: ProjectionStart; period_end: string | null };
	to: { year: number; value: string };
	growth: string;
	proposed: boolean;
} | null;
/** The chart of section 1, from the frame of the verdict (E03-REQ-83). Its sales, in the series
 * and in the projection, are in millions, as on the NAIC form (E03-REQ-144). */
export type Chart = {
	series: {
		year: number;
		usable: boolean;
		sales: Figure;
		eps: Figure;
		high_price: Figure;
		low_price: Figure;
		/** The figures of the year typed by hand: another point shape (E03-REQ-139). */
		typed: ('sales' | 'eps' | 'high_price' | 'low_price')[];
	}[];
	horizon: number | null;
	sales: Projection;
	eps: Projection;
};
export type JudgmentField =
	| DecimalJudgment
	| 'forecast_low_option'
	| 'excluded_years'
	| 'projection_start'
	| 'rationale';
export type ForecastLowOption = 'a' | 'b' | 'c' | 'd';
export type Basis = { author: string; at: string; revision: number; method_version: string };
/** The judgments as typed, exact, with who set each one (E03-REQ-45 to 50). */
export type JudgmentState = {
	values: Record<DecimalJudgment, string | null>;
	option: ForecastLowOption;
	excluded_years: number[];
	projection_start: ProjectionStart;
	rationale: string | null;
	basis: Partial<Record<JudgmentField, Basis>>;
};
/** Every figure comes from the server (AD-10): the page calculates nothing. */
export type Study = {
	id: string;
	symbol: string;
	company_name: string | null;
	exchange: string | null;
	quote_currency: string;
	statement_currency: string | null;
	created_by: string;
	created_at: string;
	/** Archived: read only, notes aside, until it is brought back (E03-REQ-192, 194). */
	archived: Archiving | null;
	/** The reader may delete it (E03-REQ-206, 213); the server decides again. */
	may_delete: boolean;
	revision: { number: number; author: string; at: string };
	/** The version that an entry names (E03-REQ-33). */
	version: number;
	/** `session` is given to the holder only: a tab compares it with its own (E03-REQ-60). */
	editor: { name: string; since: string; you: boolean; session?: string | null } | null;
	/** The currency typed for an empty study, when the provider's one applies since. */
	typed_currency: string | null;
	judgment: JudgmentState;
	state: 'draft' | 'validated' | 'changed';
	validation: Validation | null;
	blockers: Blocker[];
	/** The figures that a check flags and no member checked, in the order of the table. */
	suspicious: Suspicious[];
	/** The figures typed by hand in the window, in the order of the table. */
	typed: TypedFigure[];
	/** The first year « Add a year » offers; `null`: any (story 3.10, review pass 2). */
	first_year: number | null;
	open_splits: OpenSplit[];
	price: {
		value: string;
		currency: string;
		date: string;
		source: 'provider' | 'typed';
		author: string | null;
		at: string;
		/** Older than 7 days: the verdict is provisional. */
		stale: boolean;
	} | null;
	/** The last update of the security failed, and why (E04-REQ-43). */
	last_update: UpdateFailure | null;
	/** What waits beside the study (E04-REQ-65 to 67); `null` when nothing waits. */
	new_data: NewData | null;
	/** The review of new data (E04-REQ-76, 80): the judgments that the verdict uses and that
	 * await "Confirm" or "Change", and those done, in the order of the form. */
	review: ReviewState;
	/** The saved time zone that the server does not know: the age of the price counts in
	 * Europe/Zurich. */
	unknown_zone: string | null;
	trailing_eps: {
		value: string;
		currency: string;
		start: string;
		end: string;
	} | null;
	folded: number[];
	years: StudyYear[];
	figures: Figures | null;
	chart: Chart | null;
	verdict: Verdict | null;
	/** Oldest first; empty for an earlier revision (E03-REQ-106 to 111). */
	notes: Note[];
};
/** The judgments that a review of new data asks to confirm or change (E04-REQ-76). */
export type ReviewJudgment =
	| DecimalJudgment
	| 'forecast_low_option'
	| 'excluded_years'
	| 'projection_start';
export type ReviewState = {
	unfinished: boolean;
	awaiting: ReviewJudgment[];
	done: ReviewJudgment[];
};
/** A value of a yearly figure, rounded for display, with its currency. */
export type ShownValue = { value: string; currency: string };
/** The yearly facts that wait beside a study (E04-REQ-65 to 67). `year`: the newest year new to
 * the study, which the band names; `null` when only revised figures wait. Each line: the waiting
 * value beside the one the study uses (`null` for a new figure). */
export type NewData = {
	year: number | null;
	lines: {
		kind: YearlyKind;
		year: number;
		new_year: boolean;
		/** The waiting revision, which "Apply" and "Decline" name (E04-REQ-74, 75). */
		fact: string;
		waiting: ShownValue | null;
		in_use: ShownValue | null;
	}[];
};
/** A note: plain text, shown as text, never as HTML. */
export type Note = {
	id: string;
	author: string;
	at: string;
	text: string;
	concern: boolean;
	/** The earlier note that this one corrects (E03-REQ-108). */
	corrects: string | null;
	corrected_by: string | null;
	/** An administrator's withdrawal is for a closed account (E03-REQ-111). */
	withdrawal: { by: string; at: string; for_closed_account: boolean } | null;
	can_correct: boolean;
	can_withdraw: boolean;
};
export const readStudy = (id: string) => ask<Study>('GET', `studies/${encodeURIComponent(id)}`);
/** E04-REQ-62 — the statements at every run, or once a week. */
export const saveStatementFrequency = (daily: boolean) =>
	ask<void>('PUT', 'provider/statements', { daily });
/** "Refresh price": the run of kind "one" of the study's security (E04-REQ-105). */
export const refreshPrice = (id: string) =>
	ask<OneUpdate>('POST', `studies/${encodeURIComponent(id)}/price`);
export const saveFold = (id: string, section: number, folded: boolean) =>
	ask<void>('PUT', `studies/${encodeURIComponent(id)}/folds`, {
		section,
		folded
	});

/** The lock of a study: its session, its token and the version the next entry names (AD-8). */
export type Lock = { session: string; token: string; version: number };
export const takeLock = (id: string) =>
	ask<Lock>('POST', `studies/${encodeURIComponent(id)}/lock`);
export const endLock = (id: string, token: string) =>
	ask<void>('POST', `studies/${encodeURIComponent(id)}/lock/end`, { token });

/** The lock and the version, as an open page asks for them every 5 seconds (E03-REQ-64). Times
 * come from the server's clock: `now` is its time of the answer. */
export type LockState = {
	version: number;
	/** Who saved the latest version (E03-REQ-66). */
	saved_by: string;
	now: string;
	editor: {
		name: string;
		since: string;
		you: boolean;
		/** For the holder and administrators. */
		session: string | null;
		/** For the holder: the end without more input (E03-REQ-56). */
		ends_at: string | null;
		/** For the holder and administrators (E03-REQ-62). */
		last_input: string | null;
	} | null;
	/** The end of the session that the page asked about (E03-REQ-58). */
	ended: {
		at: string;
		reason: 'finished' | 'replaced' | 'idle' | 'administrator';
		by: string | null;
	} | null;
	/** The splits to decide now: an open page learns of one that starts or stops waiting. */
	open_splits: OpenSplit[];
	/** The open judgment proposals of the study: the page reads them again when they change. */
	proposals: string[];
};
export const readLock = (id: string, session: string | null) =>
	ask<LockState>(
		'GET',
		`studies/${encodeURIComponent(id)}/lock` +
			(session ? `?session=${encodeURIComponent(session)}` : '')
	);
/** A key typed, a line dragged, "Keep editing": input that keeps the lock (E03-REQ-54). */
export const signalActivity = (id: string, token: string) =>
	ask<void>('POST', `studies/${encodeURIComponent(id)}/lock/activity`, { token });
/** An administrator ends the session they saw (E03-REQ-61). */
export const endLockOf = (id: string, session: string) =>
	ask<void>('POST', `studies/${encodeURIComponent(id)}/lock/end-for`, { session });

/** One confirmed entry. Decimals as `12.5`, never a float (AD-10). */
export type Entry =
	| { kind: 'figure'; figure: YearlyKind; year: number; value: string | null }
	| { kind: 'check'; figure: YearlyKind; year: number; checked: boolean }
	| { kind: 'judgment'; field: DecimalJudgment; value: string | null }
	| { kind: 'option'; letter: ForecastLowOption }
	| { kind: 'start'; basis: ProjectionStart }
	| { kind: 'excluded'; year: number; excluded: boolean }
	| { kind: 'rationale'; text: string }
	| { kind: 'price'; value: string }
	/** The proposed growth becomes the member's judgment; the server calculates it (E03-REQ-72). */
	| { kind: 'accept'; field: 'projected_sales_growth_pct' | 'projected_eps_growth_pct' }
	/** E04-REQ-74, 75 — a waiting value applied or declined, by its revision. */
	| { kind: 'apply' | 'decline'; figure: YearlyKind; year: number; fact: string }
	/** E04-REQ-79 — a judgment confirmed unchanged after new data. */
	| { kind: 'confirm'; field: ReviewJudgment };
/** The answer is the study, calculated again (E03-REQ-49). */
export const enter = (id: string, token: string, version: number, entry: Entry) =>
	ask<Study>('POST', `studies/${encodeURIComponent(id)}/entries`, { token, version, entry });
/** E03-REQ-87 — the study calculated with a line where it is dragged; the server stores nothing. */
export const preview = (
	id: string,
	token: string,
	version: number,
	field: LineJudgment,
	value: string
) =>
	ask<Study>('POST', `studies/${encodeURIComponent(id)}/preview`, {
		token,
		version,
		entry: { kind: 'judgment', field, value }
	});
/** E07-REQ-70 — the open judgment proposals of a study. */
export const readStudyProposals = (id: string) =>
	ask<{ proposals: JudgmentProposal[] }>(
		'GET',
		`studies/${encodeURIComponent(id)}/judgment-proposals`
	);
/** E07-REQ-71, 72 — the lock holder accepts a proposal as their own entry; the answer is the
 * study, calculated again. */
export const acceptJudgmentProposal = (
	id: string,
	proposal: string,
	token: string,
	version: number
) =>
	ask<Study>(
		'POST',
		`studies/${encodeURIComponent(id)}/judgment-proposals/${encodeURIComponent(proposal)}/acceptance`,
		{ token, version }
	);
/** E03-REQ-98 — validate the study; refused with `validation_blocked` while something blocks it. */
export const validate = (id: string, token: string, version: number) =>
	ask<Study>('POST', `studies/${encodeURIComponent(id)}/validation`, { token, version });
/** E01-REQ-41 — confirm the moved range of a validation read again under the current method. */
export const confirmRereading = (id: string, rereading: string) =>
	ask<Study>('POST', `studies/${encodeURIComponent(id)}/rereading/confirmation`, { rereading });
export const undo = (id: string, token: string, version: number) =>
	ask<Study>('POST', `studies/${encodeURIComponent(id)}/undo`, { token, version });

export type JudgmentDetails = {
	basis: Basis | null;
	facts: { kind: string; period: string; value: string; currency: string; revision: number }[];
};
export const readJudgment = (id: string, field: JudgmentField) =>
	ask<JudgmentDetails>(
		'GET',
		`studies/${encodeURIComponent(id)}/judgments/${encodeURIComponent(field)}`
	);

/** E03-REQ-106, 108 — a note without the lock; with `corrects`, the correction of one's own. */
export const addNote = (id: string, text: string, concern: boolean, corrects: string | null) =>
	ask<{ notes: Note[] }>('POST', `studies/${encodeURIComponent(id)}/notes`, {
		text,
		concern,
		corrects
	});
/** E03-REQ-187 — archive a study, with an optional reason; the answer is the study. */
export const archiveStudy = (id: string, reason: string) =>
	ask<Study>('POST', `studies/${encodeURIComponent(id)}/archive`, { reason: reason.trim() || null });
/** E03-REQ-190 — bring an archived study back. */
export const bringBackStudy = (id: string) =>
	ask<Study>('POST', `studies/${encodeURIComponent(id)}/bring-back`);
/** E03-REQ-205, 209 — delete a study completely, with its symbol typed again and a reason; the
 * answer is the symbol of its security. */
export const deleteStudy = (id: string, symbol: string, reason: string) =>
	ask<{ symbol: string }>('POST', `studies/${encodeURIComponent(id)}/deletion`, { symbol, reason });

/** One line of the log of the administration (E03-REQ-211): a study deleted. */
export type LogLine = {
	id: string;
	kind: 'study_deleted';
	symbol: string;
	by: string;
	at: string;
	reason: string;
};
/** E03-REQ-211 — the log of the administration, newest first. */
export const readLog = () => ask<{ lines: LogLine[] }>('GET', 'log');
/** E03-REQ-110, 111 — withdraw a concern; the note stays. */
export const withdrawConcern = (id: string, note: string) =>
	ask<{ notes: Note[] }>(
		'POST',
		`studies/${encodeURIComponent(id)}/notes/${encodeURIComponent(note)}/withdrawal`
	);

/** One line of the history, newest first (E03-REQ-113). */
export type HistoryItem =
	| {
			type: 'revision';
			number: number;
			kind: 'created' | 'entry' | 'undo' | 'validation' | 'split';
			/** `judgment:judged_avg_high_pe`, `fact:sales:2024`, `tag:sales:2024`, `price`… */
			target: string | null;
			undoes: number | null;
			author: string;
			at: string;
			/** The key of the agent whose proposed value the author accepted (epic 7, story 5). */
			proposed_by: string | null;
	  }
	| { type: 'note'; note: string; author: string; at: string; concern: boolean; corrects: boolean }
	| { type: 'withdrawal'; note: string; by: string; at: string; author: string }
	| {
			/** An archiving, or a bringing back; by a portfolio entry, its number (E03-REQ-194, 198). */
			type: 'archive';
			id: string;
			archived: boolean;
			by: string;
			at: string;
			reason: string | null;
			entry: number | null;
	  }
	| {
			/** E01-REQ-38 — a validation read again under a later method, by the application. */
			type: 'rereading';
			revision: number;
			/** `1.8.0` */
			method_version: string;
			range_moved: boolean;
			/** Not read under that method, and why: `no_full_verdict`, `unreadable`. */
			skipped: string | null;
			at: string;
	  }
	| {
			/** E01-REQ-41 — a member confirmed the moved range of a validation read again. */
			type: 'rereading_confirmed';
			revision: number;
			method_version: string;
			by: string;
			at: string;
	  };
export const readHistory = (id: string) =>
	ask<{ items: HistoryItem[] }>('GET', `studies/${encodeURIComponent(id)}/history`);
/** E03-REQ-114 — an earlier revision, for reading, with its verdict. */
export const readRevision = (id: string, number: number) =>
	ask<Study>('GET', `studies/${encodeURIComponent(id)}/revisions/${number}`);

// Epic 5, story 1 — the group's portfolio: bank accounts, the entries of their cash, and the
// correction or cancellation of an entry by a reversal that keeps it.

/** A bank account as an entry names it. */
export type AccountRef = { id: string; name: string; currency: string };
export type BankAccount = AccountRef & {
	/** Oldest first: the last is in use (E05-REQ-05). */
	names: { name: string; by: string; at: string }[];
	/** Exact decimals in the account's currency and in CHF; `null`: no rate to CHF yet. */
	cash: string;
	cash_chf: string | null;
	/** The latest rate to CHF, for an account in another currency. */
	rate: { rate: string; session: string } | null;
	/** The first day the cash was below zero, and the day it came back, if it did (E05-REQ-16). */
	negative: { from: string; until: string | null } | null;
};
/** Story 3 adds opening cash: a deposit's twin, marked as an opening balance. */
export type CashKind = 'deposit' | 'withdrawal' | 'transfer' | 'opening_cash';
/** Epic 5, story 2 — a buy or a sell of a security. */
export type TradeKind = 'buy' | 'sell';
/** Epic 5, story 5 — a dividend, a fee or other income. */
export type IncomeKind = 'dividend' | 'fee' | 'other_income';
/** Epic 5, story 3 — a holding that the group already had, with its typed cost; no cash moves. */
export type EntryKind = CashKind | TradeKind | 'opening_holding' | IncomeKind;
/** Epic 5, story 6 — a trailing stop set or changed, and its removal: entries that move nothing. */
export type StopKind = 'stop' | 'stop_removal';
/** What an entry of a stop did, read in order: set where none stood, changed, removed; a removal
 * where none stood anymore did nothing. */
export type StopAct = 'set' | 'changed' | 'removed' | 'nothing';
/** A trailing stop set, changed or removed (E05-REQ-77). */
export type StopFacts = {
	security: { symbol: string; company: string | null };
	/** The percentage set; null for a removal. */
	percentage: string | null;
	act: StopAct | null;
};
/** A trailing stop that stands, the club's rule, not part of the NAIC method; every value from the
 * server (E05-REQ-69, 74, 75). */
export type HoldingStop = {
	percentage: string;
	/** The day it was set: its highest close counts from that day's close. */
	since: string;
	changed_on: string | null;
	/** The highest close of the provider since then, on the shares of now. */
	highest: { close: string; session: string } | null;
	level: string | null;
	close: { close: string; session: string } | null;
	/** From the latest close down to the level, in percent of the close. */
	distance: string | null;
	/** What the holding would lose from the latest close down to the level, in CHF. */
	fall_chf: string | null;
	/** The latest close is at or below the level. */
	reached: boolean;
	/** A split waits or is not read into the holding: no level until then. */
	provisional: boolean;
};
/** What a dividend, a fee or other income says beyond its date, bank account and amount. */
export type IncomeFacts = {
	/** A dividend: its security, the currency of its gross amount and tax withheld, the two
	 * amounts, the country that withheld the tax, the ex-dividend date and the rate to CHF of its
	 * pay date (none in CHF). */
	security: { symbol: string; company: string | null } | null;
	currency: string | null;
	gross: string | null;
	withheld: string | null;
	/** The country that withheld a dividend's tax, or that a withholding refund comes from. */
	country: string | null;
	ex_date: string | null;
	rate: { rate: string; session: string | null; typed: boolean } | null;
	/** A fee or other income: what it is for. */
	description: string | null;
	/** Other income: a withholding refund, and the dividend it refunds. */
	refund: boolean;
	refunds: { id: string; number: number } | null;
};
/** What a buy, a sell or an opening holding says beyond its date and bank account. */
export type TradeFacts = {
	security: { symbol: string; company: string | null };
	quote_currency: string;
	quantity: string;
	/** A buy or a sell: the price, and the fees in the bank account's currency. */
	price: string | null;
	fees: string | null;
	/** The rate to CHF kept with the trade: stored (with its session) or typed; none in CHF. */
	rate: { rate: string; session: string | null; typed: boolean } | null;
	/** An opening holding: its total cost in the quote currency and in CHF. */
	cost: string | null;
	cost_chf: string | null;
};
/** What an entry moves; a reversal shows those of the entry it reverses. For a trade, `amount`
 * is the settled amount; an opening holding has none. */
export type Money = {
	kind: EntryKind | StopKind;
	date: string;
	/** None for a stop, which names no bank account. */
	account: AccountRef | null;
	amount: string | null;
	to_account: AccountRef | null;
	to_amount: string | null;
	member: { id: string; name: string } | null;
	trade: TradeFacts | null;
	income: IncomeFacts | null;
};
export type PortfolioEntry = {
	id: string;
	number: number;
	kind: EntryKind | StopKind | 'reversal';
	money: Money;
	author: string;
	recorded_at: string;
	reason: string | null;
	reverses: { id: string; number: number; author: string } | null;
	replacement: { id: string; number: number } | null;
	reversed_by: { id: string; number: number; author: string; corrected: boolean } | null;
	replaces: { id: string; number: number } | null;
	/** A trailing stop set, changed or removed. */
	stop: StopFacts | null;
};
export type Portfolio = {
	may_record: boolean;
	/** Today in the installation's time zone: no entry is dated later. */
	today: string;
	accounts: BankAccount[];
	total_chf: string;
	/** The names of the accounts that the total leaves out, for lack of a rate. */
	left_out: string[];
	members: { id: string; name: string; closed: boolean }[];
	/** The only open member, named without asking (E05-REQ-10). */
	only_member: string | null;
	/** Newest first. */
	entries: PortfolioEntry[];
	/** The securities held, by symbol (E05-REQ-38). */
	holdings: Holding[];
	/** The securities that a trade may name (E05-REQ-28). */
	securities: { symbol: string; company: string | null; quote_currency: string }[];
	/** The portfolio's value, cost, gain and cash in CHF (E05-REQ-49). */
	totals: PortfolioTotals;
	/** Why the totals and the weights are incomplete, each cause once (E05-REQ-52). */
	incomplete: IncompleteCause[];
	/** Story 9 — the chart, the time-weighted return and the gain or loss now. */
	history: PortfolioHistory;
	/** E05-REQ-79 — what each confirmed split did to a bank account's holding, oldest first. */
	split_rescales: SplitRescale[];
};
/** One bank account's holding before and after a confirmed split; every figure from the server. */
export type SplitRescale = {
	symbol: string;
	quote_currency: string;
	date: string;
	new_shares: string;
	old_shares: string;
	by: string;
	at: string;
	account: { id: string; name: string; currency: string };
	quantity_before: string;
	quantity_after: string;
	average_before: string;
	average_after: string;
	cost_chf: string;
};
/** Story 9 — every amount and rate computed by the server (E05-REQ-98); the page places the points. */
export type PortfolioHistory = {
	/** Oldest first: each Friday from the first entry, and today (E05-REQ-93). */
	points: HistoryPoint[];
	since_start: TimeWeightedReturn | null;
	/** Null while the history is shorter than 52 weeks, or when no period of them counts. */
	last_52_weeks: TimeWeightedReturn | null;
	/** Why there is no rate of 52 weeks: the history is shorter, or every period of it is left out. */
	last_52_weeks_none: 'too_short' | 'no_period' | null;
	/** Null without an entry. */
	gain: GainNow | null;
	/** The causes of the points the return since the first entry rests on, even without a rate. */
	rate_causes: IncompleteCause[];
};
export type HistoryPoint = {
	date: string;
	value_chf: string;
	contributions_chf: string;
	/** Value minus contributions: the portfolio gain or loss. */
	difference_chf: string;
	difference_kind: GainKind;
	incomplete: boolean;
	/** A waiting split, or one not read into a holding yet (E05-REQ-97). */
	provisional: boolean;
	causes: IncompleteCause[];
};
export type TimeWeightedReturn = {
	from: string;
	to: string;
	/** In percent, two decimals. */
	cumulative: string;
	/** A rate a year, over more than one year only. */
	annualised: string | null;
	skipped: { from: string; to: string; why: 'no_value' | 'provisional' | 'left_out' }[];
	incomplete: boolean;
	provisional: boolean;
	causes: IncompleteCause[];
};
export type GainNow = {
	value_chf: string;
	contributions_chf: string;
	gain_chf: string;
	kind: GainKind;
	/** The latest close that the total rests on; null without a valued holding. */
	session: string | null;
	/** The day before it with a close, and the change since then. */
	previous: string | null;
	change_chf: string | null;
	change_kind: GainKind | null;
	/** Why the change is not given although there is a day before: a split waits on either day,
	 * the value of either day leaves an amount out, or a contribution between them has no rate
	 * (the change is then null). */
	change_withheld: 'provisional' | 'left_out' | 'contribution' | null;
	incomplete: boolean;
	provisional: boolean;
	previous_incomplete: boolean;
	previous_causes: IncompleteCause[];
};
/** A gain in words beside its sign, never by colour alone (E05-REQ-47). */
export type GainKind = 'gain' | 'loss' | 'even';
export type PortfolioTotals = {
	/** The holdings' value plus the cash. */
	value_chf: string;
	holdings_value_chf: string;
	cost_chf: string;
	/** The cost of the holdings that have a value in CHF. */
	valued_cost_chf: string;
	/** The gain of the holdings that have a value: their value minus their cost. */
	gain_chf: string;
	gain_chf_kind: GainKind;
	cash_chf: string;
	/** In percent; null without a bank account or a value. */
	cash_weight: string | null;
	incomplete: boolean;
};
export type IncompleteCause =
	| { cause: 'no_price'; symbol: string }
	| { cause: 'stale_price'; symbol: string; session: string }
	| { cause: 'price_currency'; symbol: string; currency: string }
	| { cause: 'no_rate'; currency: string; of: string[] }
	| { cause: 'stale_rate'; currency: string; session: string; of: string[] }
	| { cause: 'split_waiting' | 'not_calculated'; symbol: string }
	| { cause: 'negative_day'; symbol: string; date: string }
	| { cause: 'no_weight' }
	| { cause: 'no_contribution_rate'; currency: string; date: string };
/** A security held, summed over the bank accounts, with each account's quantity. */
export type Holding = {
	symbol: string;
	company: string | null;
	quote_currency: string;
	quantity: string;
	/** Per share, in the quote currency, fees included. */
	average: string;
	/** The cost in the quote currency. */
	cost: string;
	cost_chf: string;
	/** The net dividends it brought, in CHF; null before its first (E05-REQ-63). */
	dividends_chf: string | null;
	accounts: { id: string; name: string; quantity: string }[];
	/** Its splits to decide (E05-REQ-92). */
	open_splits: OpenSplit[];
	/** Story 4 — every value from the server (E05-REQ-54). The latest close, on the shares of now,
	 * in the quote currency. */
	close: { close: string; session: string; stale: boolean; typed_by: string | null } | null;
	/** The latest rate to CHF of the quote currency; null for CHF. */
	rate: { rate: string; session: string; stale: boolean } | null;
	value: string | null;
	value_chf: string | null;
	gain: string | null;
	gain_kind: GainKind | null;
	gain_chf: string | null;
	gain_chf_kind: GainKind | null;
	/** In percent of the portfolio's value, cash included. */
	weight: string | null;
	provisional: 'split_waiting' | null;
	/** The first day whose sales took a bank account below zero: no value until the entries are
	 * corrected. */
	negative_day: string | null;
	/** A bank account's quantity cannot be counted through its splits: no value, gain or weight. */
	not_calculated?: boolean;
	/** Its study has a validation: the zone below is read at the latest price. */
	validated: boolean;
	zone: { position: Position; provisional: boolean; split_waiting: boolean } | null;
	/** The price the zone is read at, when it is not the close of the value. */
	zone_price: { session: string; typed_by: string | null } | null;
	/** Its trailing stop; one row per security carries it (story 6). */
	stop: HoldingStop | null;
};
/** What the trade form shows while the member types: every value from the server (AD-10). */
export type TradePreview = {
	quote_currency: string | null;
	company: string | null;
	account_currency: string | null;
	proposed_amount: string | null;
	implied_rate: string | null;
	rate: { rate: string; session: string } | null;
	rate_needed: boolean;
	/** A buy is refused: shares bought in this former quote currency are still held. */
	currency_held: string | null;
	/** A dividend: the country of the security's exchange, proposed (E05-REQ-58). */
	country: string | null;
	/** The splits of the security awaiting a decision: an entry dated on or after one's day is on
	 * the new shares (E05-REQ-82). */
	open_splits: OpenSplit[];
};
/** An entry as the forms send it; a bank account or a member left out is the only one there is. */
export type SentEntry = {
	kind: EntryKind;
	date: string;
	bank_account?: string;
	amount: string;
	to_bank_account?: string;
	to_amount?: string;
	member?: string;
	security?: string;
	quantity?: string;
	price?: string;
	fees?: string;
	rate?: string;
	/** The trade preview of a correction: the entry it replaces, whose rate to CHF it keeps. */
	corrects?: string;
	/** An opening holding: its total cost in the quote currency and in CHF. */
	cost?: string;
	cost_chf?: string;
	/** A dividend (E05-REQ-56 to 59). */
	currency?: string;
	gross?: string;
	withheld?: string;
	country?: string;
	ex_date?: string;
	/** A fee or other income (E05-REQ-64 to 66). */
	description?: string;
	refund?: boolean;
	refunds?: string;
};
export type Recorded = { entries: number[]; bank_account: string | null };

/** A random command key (E05-REQ-22). Built from `getRandomValues`, which a page served over
 * plain HTTP has, unlike `randomUUID`. */
export function commandKey(): string {
	const bytes = crypto.getRandomValues(new Uint8Array(16));
	bytes[6] = (bytes[6]! & 0x0f) | 0x40;
	bytes[8] = (bytes[8]! & 0x3f) | 0x80;
	const hex = Array.from(bytes, (b) => b.toString(16).padStart(2, '0')).join('');
	return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}`;
}

export const readPortfolio = () => ask<Portfolio>('GET', 'portfolio');
export const createBankAccount = (key: string, name: string, currency: string) =>
	ask<Recorded>('POST', 'portfolio/bank-accounts', { key, name, currency });
export const renameBankAccount = (key: string, id: string, name: string) =>
	ask<Recorded>('POST', `portfolio/bank-accounts/${encodeURIComponent(id)}/names`, { key, name });
export const previewTrade = (entry: SentEntry) =>
	ask<TradePreview>('POST', 'portfolio/trade-preview', entry);
/** `confirmArchived`: the member confirmed that the entry brings back the archived study of its
 * security (E03-REQ-197); without it, such an entry is refused with `study_archived_confirm`. */
export const recordEntry = (key: string, entry: SentEntry, confirmArchived = false) =>
	ask<Recorded>('POST', 'portfolio/entries', { key, entry, confirm_archived: confirmArchived });
export const correctEntry = (
	key: string,
	id: string,
	reason: string,
	entry: SentEntry,
	confirmArchived = false
) =>
	ask<Recorded>('POST', `portfolio/entries/${encodeURIComponent(id)}/correction`, {
		key,
		reason,
		entry,
		confirm_archived: confirmArchived
	});
/** E05-REQ-67, 71 — a trailing stop of a held security set, or its percentage changed. */
export const setStop = (key: string, security: string, percentage: string) =>
	ask<Recorded>('POST', 'portfolio/stops', { key, security, percentage });
/** What the stop form shows while the member types a percentage: the level it would give, from the
 * highest close that the stop keeps, and the stop that stands; every value from the server. */
export type StopPreview = {
	percentage: string;
	highest: { close: string; session: string } | null;
	level: string | null;
	current: { percentage: string; level: string | null } | null;
	/** A looser percentage lowers the level of the stop that stands. */
	lowers: boolean;
};
export const previewStop = (security: string, percentage: string) =>
	ask<StopPreview>('POST', 'portfolio/stops/preview', { security, percentage });
/** E05-REQ-72 — the trailing stop of a security removed. */
export const removeStop = (key: string, security: string) =>
	ask<Recorded>('POST', 'portfolio/stops/removal', { key, security });
export const cancelEntry = (key: string, id: string, reason: string, confirmArchived = false) =>
	ask<Recorded>('POST', `portfolio/entries/${encodeURIComponent(id)}/cancellation`, {
		key,
		reason,
		confirm_archived: confirmArchived
	});
