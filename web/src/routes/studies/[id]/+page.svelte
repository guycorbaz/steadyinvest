<!-- E03-REQ-21 to 30 — a study opens for reading, as the SSG form: the header, then sections 1 to 5,
     each foldable with a summary line. Every figure comes from the server (AD-10): this page only
     changes the separators of the numbers.
     E03-REQ-31 to 51, 67 — "Edit" takes the lock; each confirmed entry is saved at once and the
     server sends the study back, calculated again.
     E03-REQ-52 to 66 — a visible page asks for the lock and the version every 5 seconds: the others
     see who edits, the holder sees the end coming, a lock that ended says when and why, and a
     reader is told of a newer version without values changing under their eyes.
     E03-REQ-83 to 90 — the charts of sections 1 and 3: the lock holder drags a judgment line or
     moves it with the arrow keys; the server previews each move, one request at a time, and the
     value is stored once, by an ordinary entry, when the line is released.
     E03-REQ-91 to 105 — in edit mode, the panel lists what blocks the validation, each item leading
     to its place, and "Validate" waits until it is empty; the state, the band and the comparison
     with the validation are for every reader.
     E03-REQ-106 to 116 — notes without the lock, the open concerns beside the verdict, the history
     with an earlier revision; on a narrow screen only the verdict bar, the judgments and the notes
     with "Add a note" (no grid entry, no line dragging). -->
<script lang="ts">
	import { goto, replaceState } from '$app/navigation';
	import { page } from '$app/state';
	import { tick, untrack } from 'svelte';
	import Button from '#lib/Button.svelte';
	import * as server from '#lib/commands.ts';
	import { editable, typedNumber } from '#lib/decimal.ts';
	import Entry from '#lib/Entry.svelte';
	import Help from '#lib/Help.svelte';
	import Terms from '#lib/Terms.svelte';
	import TermsScope from '#lib/TermsScope.svelte';
	import { asRefusal, session } from '#lib/session.svelte.ts';
	import { amount, momentDay, numberFormat, shortDay, shortMoment, shortTime, t } from '#lib/text.svelte.ts';
	import {
		blockerItems,
		CRITERIA,
		criterionName,
		criterionText,
		gapText,
		proposalText,
		proposedSource,
		ratioText,
		startName,
		startText,
		verdictSummary,
		warningTexts
	} from '#lib/verdict.ts';
	import { suspiciousText, typedItem } from '#lib/figures.ts';
	import { Editing, type Ended } from './editing.svelte.ts';
	import CheckPanel from './CheckPanel.svelte';
	import Comparison from './Comparison.svelte';
	import GrowthChart from './GrowthChart.svelte';
	import History from './History.svelte';
	import JudgmentProposals from './JudgmentProposals.svelte';
	import Notes from './Notes.svelte';
	import PeChart from './PeChart.svelte';
	import NewData from './NewData.svelte';
	import VerdictBar from './VerdictBar.svelte';
	import WaitingSplits from '#lib/WaitingSplits.svelte';

	type Kind = server.YearlyKind;
	const id = $derived(page.params.id ?? '');

	let study = $state<server.Study | null>(null);
	let refusal = $state<server.Refusal | null>(null);
	let done = $state<string | null>(null);
	/** What the last decision on an agent's proposal did, said in the judgments panel. */
	let proposalSaid = $state('');
	let refreshing = $state(false);
	/** Which "Refresh price" was chosen, the header's or the one beside a blocker: its refusal
	 * stands under it (E04-REQ-115). */
	let refreshFrom = $state<'header' | 'blockers'>('header');
	let refreshRefusal = $state<server.Refusal | null>(null);
	let folded = $state<number[]>([]);
	let opened = $state<{ year: number; kind: Kind } | null>(null);
	const changes = $derived(session.installation?.member?.access_level !== 'read_only');
	const administrator = $derived(session.installation?.member?.access_level === 'administrator');
	/** A preview of the study while a line moves (E03-REQ-87): shown, never stored. */
	let preview = $state<server.Study | null>(null);
	/** The line that moves, and the value it shows, not stored yet (E03-REQ-85). */
	let moving = $state<{ field: server.LineJudgment; value: string } | null>(null);
	/** The study as shown: the preview of a moving line, or the study as stored. */
	const shown = $derived(preview ?? study);
	const f = $derived(shown?.figures ?? null);

	/** The lock of this tab, its poll and the queue of its changes. */
	const edit = new Editing({
		id: () => id,
		study: () => study,
		read,
		changing: () => {
			allChecked = false;
			const before = study ? verdictSummary(study) : '';
			return (changed) => {
				study = changed;
				announce(before);
			};
		},
		refuse: (refused) => (refusal = refused),
		dropPreview: () => dropPreview(),
		readSplits,
		dragging: () => dragging,
		proposals: followProposals
	});
	const editing = $derived(edit.editing);
	const fieldsShown = $derived(edit.fieldsShown);
	/** The cell being typed in, opened by a key. */
	let typing = $state<{ year: number; kind: Kind; initial?: string } | null>(null);
	let extraYears = $state<number[]>([]);
	let newYear = $state('');
	let details = $state<{ field: server.JudgmentField; read: server.JudgmentDetails } | null>(null);
	let allChecked = $state(false);
	/** Up to this many typed figures are named on the line at the top; beyond, behind « See the
	 * list » (story 3.10 review). */
	const TYPED_INLINE = 5;
	/** The check panel is open (E03-REQ-133). */
	let checking = $state(false);
	/** The verdict said to screen readers, politely, once a recalculation ends (screens, section 6). */
	let announced = $state('');
	/** What a step of the review of new data did, said to screen readers. */
	let reviewSaid = $state('');
	const decimal = $derived(numberFormat() === 'space' ? ',' : '.');
	const openedCell = $derived(
		opened && study
			? (study.years.find((y) => y.year === opened!.year)?.cells[opened.kind] ?? null)
			: null
	);
	/** The years of the form, with those added for typing. */
	const rows = $derived.by(() => {
		const years = [...(study?.years ?? [])];
		for (const year of extraYears) {
			if (!years.some((y) => y.year === year)) {
				const cells = Object.fromEntries(server.YEARLY_KINDS.map((k) => [k, null]));
				years.push({ year, cells: cells as server.StudyYear['cells'] });
			}
		}
		return years.sort((a, b) => a.year - b.year);
	});

	const none = () => t('study-none');
	/** A figure from the server in the member's number format, or "—". */
	const n = (value: string | null | undefined) => (value == null ? none() : amount(value));
	const pct = (value: string | null | undefined) => (value == null ? none() : `${amount(value)} %`);

	/** Epic 7, story 5 — the open values that agents propose for the judgments of this study. */
	let agentProposals = $state<server.JudgmentProposal[]>([]);
	/** The proposal being decided here, and by which button. */
	let proposing = $state<{ id: string; accept: boolean } | null>(null);
	const proposalsOf = (field: server.DecimalJudgment) =>
		agentProposals.filter((p) => p.field === field);
	const idsOf = (ids: string[]) => [...ids].sort().join(' ');

	async function readProposals() {
		const asked = id;
		const read = await server.readStudyProposals(asked);
		if (asked === id) agentProposals = read.proposals;
	}

	/** The poll names the open proposals: a new one, or one decided elsewhere, is read again. */
	function followProposals(ids: string[]) {
		if (idsOf(ids) === idsOf(agentProposals.map((p) => p.id))) return;
		void edit.attempt(readProposals).then((r) => {
			if (r) refusal = r;
		});
	}

	/** A value with its unit: the currency of a per-share value, % for a growth. */
	function valueText(field: server.DecimalJudgment, value: string | null, currency: string | null) {
		if (value == null) return none();
		if (currency) return `${amount(value)} ${currency}`;
		return field.endsWith('_pct') ? `${amount(value)} %` : amount(value);
	}

	/** E07-REQ-71 to 73 — the lock holder enters the proposed value as their own entry, after a
	 * question that names the value it replaces. */
	async function acceptAgentValue(p: server.JudgmentProposal) {
		if (!study) return;
		const judgment = judgmentName(p.field);
		const value = valueText(p.field, p.value, p.currency);
		const now = study.judgment.values[p.field];
		const question =
			now == null
				? t('study-proposal-accept-question', { value, judgment, name: p.key.name })
				: t('study-proposal-replace-question', {
						now: valueText(p.field, now, p.currency),
						value,
						judgment,
						name: p.key.name
					});
		if (!confirm(question)) return;
		proposalSaid = '';
		proposing = { id: p.id, accept: true };
		const saved = await edit.send(
			(held, version) => server.acceptJudgmentProposal(id, p.id, held, version),
			() => void acceptAgentValue(p)
		);
		proposing = null;
		await afterDecision(p, saved ? t('study-proposal-accepted-now', { value, judgment }) : '');
	}

	/** After a decision the proposal and its focused button are gone: the panel says what was done,
	 * in its own live region, and the focus goes to the next proposal of the same judgment, to the
	 * judgment's field, or to that sentence (review of #347, as for "Exact" in #337). A target that
	 * the screen hides, such as the field on a narrow screen (`offsetParent` null), takes no focus:
	 * the sentence takes it instead. */
	async function afterDecision(p: server.JudgmentProposal, said: string) {
		proposalSaid = said;
		const failed = await edit.attempt(readProposals);
		if (failed) refusal = failed;
		await tick();
		const focused = document.activeElement;
		if (focused && focused !== document.body && focused.isConnected) return;
		const shown = (element: HTMLElement | null) =>
			element && element.offsetParent !== null ? element : null;
		const target =
			shown(
				document.querySelector<HTMLElement>(`[data-judgment-proposal="${p.field}"] summary`)
			) ??
			shown(document.getElementById(`j-${p.field}`)) ??
			document.getElementById('proposal-said');
		target?.focus();
	}

	/** E07-REQ-75 — any member who works on studies rejects, without the lock. */
	async function rejectAgentValue(p: server.JudgmentProposal) {
		const judgment = judgmentName(p.field);
		const value = valueText(p.field, p.value, p.currency);
		if (!confirm(t('study-proposal-reject-question', { value, judgment }))) return;
		proposalSaid = '';
		proposing = { id: p.id, accept: false };
		let said = '';
		refusal = await edit.attempt(async () => {
			await server.rejectProposal(p.id);
			said = t('study-proposal-rejected-now', { value, judgment });
		});
		proposing = null;
		await afterDecision(p, said);
	}

	/** E03-REQ-187 — « Archive » opened: the reason, optional, before the member confirms. */
	let archiving = $state(false);
	let archiveReason = $state('');
	let archiveBusy = $state(false);
	/** Where the focus goes once the study is archived, brought back, or the form opens. */
	let archivedBanner = $state<HTMLElement | null>(null);
	let heading = $state<HTMLElement | null>(null);
	let reasonField = $state<HTMLTextAreaElement | null>(null);
	let archiveOpener = $state<HTMLElement | null>(null);

	/** The form closed without archiving: the focus goes back to « Archive ». */
	async function closeArchiving() {
		archiving = false;
		await tick();
		archiveOpener?.querySelector('button')?.focus();
	}

	async function openArchiving() {
		archiving = true;
		await tick();
		reasonField?.focus();
	}

	async function archive(event: SubmitEvent) {
		event.preventDefault();
		if (archiveBusy) return;
		archiveBusy = true;
		done = null;
		refusal = await edit.attempt(async () => {
			await server.archiveStudy(id, archiveReason);
			await read();
			archiving = false;
			archiveReason = '';
			done = t('study-archived-now');
		});
		archiveBusy = false;
		// The button that was pressed has gone: the banner that says what was done takes the focus.
		if (!refusal) {
			await tick();
			archivedBanner?.focus();
		}
	}

	/** E01-REQ-41 — « Confirm the new range » of a validation read again under the current method:
	 * the study is no longer to review. */
	async function confirmReread(rereading: string) {
		done = null;
		refusal = await edit.attempt(async () => {
			await server.confirmRereading(id, rereading);
			await read();
			done = t('study-reread-confirmed-now');
		});
	}

	/** E03-REQ-190 — « Bring back »: the study is as it was before its archiving. */
	async function bringBack() {
		if (archiveBusy) return;
		archiveBusy = true;
		done = null;
		refusal = await edit.attempt(async () => {
			await server.bringBackStudy(id);
			await read();
			done = t('study-brought-back-now');
		});
		archiveBusy = false;
		// « Bring back » and the banner have gone: the name of the study takes the focus.
		if (!refusal) {
			await tick();
			heading?.focus();
		}
	}

	/** E03-REQ-209 — « Delete the study »: a dialog that says it is final and asks for the symbol and
	 * a reason; its button acts once the symbol typed is the study's. */
	let deleting = $state(false);
	let deleteDialog = $state<HTMLDialogElement | null>(null);
	let deleteOpener = $state<HTMLElement | null>(null);
	let deleteSymbol = $state('');
	let deleteReason = $state('');
	let deleteBusy = $state(false);
	let deleteRefusal = $state<server.Refusal | null>(null);
	$effect(() => {
		if (deleting && deleteDialog && !deleteDialog.open) deleteDialog.showModal();
	});
	/** As the server compares them: spaces around it and the case aside. */
	const symbolTyped = $derived(
		!!study && deleteSymbol.trim().toUpperCase() === study.symbol.toUpperCase()
	);
	const deleteReasonOf = $derived(
		!symbolTyped
			? t('button-reason-type-symbol')
			: deleteReason.trim() === ''
				? t('button-reason-give-reason')
				: null
	);

	function openDeleting() {
		deleteSymbol = '';
		deleteReason = '';
		deleteRefusal = null;
		deleting = true;
	}

	/** Closed without deleting: the focus goes back to « Delete the study ». */
	async function closedDeleting() {
		deleting = false;
		await tick();
		deleteOpener?.querySelector('button')?.focus();
	}

	/** E03-REQ-205, 213 — once deleted, the Studies list says so. */
	async function deleteConfirmed(event: SubmitEvent) {
		event.preventDefault();
		if (deleteBusy || deleteReasonOf !== null) return;
		deleteBusy = true;
		deleteRefusal = null;
		try {
			const { symbol } = await server.deleteStudy(id, deleteSymbol, deleteReason);
			await goto('/studies', { state: { deleted: symbol } });
		} catch (e) {
			deleteRefusal = asRefusal(e);
		}
		deleteBusy = false;
	}

	async function read() {
		const fresh = await server.readStudy(id);
		await edit.beforeShowing(fresh);
		study = fresh;
		// The preview is of the version before; a moved value not saved yet stays shown, like a
		// typed one (E03-REQ-37).
		dropPreview(true);
		folded = study.folded;
		edit.afterShowing(fresh);
		await readProposals();
	}

	$effect(() => {
		if (!id) return;
		opened = null;
		// E03-REQ-200 — opened from the watchlist on a study that another member created
		// meanwhile: the page says that it existed. Read once, not followed, and taken out of the
		// history entry, so that going back to the page does not say it again.
		done = untrack(() => {
			if (!page.state.existed) return null;
			void tick().then(() => replaceState('', {}));
			return t('study-existed');
		});
		edit.reset();
		typing = null;
		details = null;
		extraYears = [];
		announced = '';
		reviewSaid = '';
		dropPreview();
		agentProposals = [];
		proposing = null;
		proposalSaid = '';
		edit.attempt(read).then((r) => (refusal = r));
	});

	/** E03-REQ-66 — the reader asks for the newer version; the focus stays where it is. */
	async function showNewer() {
		refusal = await edit.attempt(read);
	}

	/** E03-REQ-61, 62 — an administrator ends the session they see, after confirming it with the
	 * holder's last input. */
	async function endTheirEditing() {
		const holder = study?.editor;
		if (!holder) return;
		const state = await server.readLock(id, null).catch((e) => {
			refusal = asRefusal(e);
			return null;
		});
		const open = state?.editor;
		if (!open?.session || !open.last_input) return;
		asking = {
			name: open.name,
			session: open.session,
			question: t('study-end-question', { name: open.name, time: when(open.last_input) })
		};
	}

	/** The administrator's question before ending another member's editing, in the page. */
	let asking = $state<{ name: string; session: string; question: string } | null>(null);
	let askingDialog = $state<HTMLDialogElement | null>(null);
	$effect(() => {
		if (asking && askingDialog && !askingDialog.open) askingDialog.showModal();
	});

	async function endConfirmed() {
		const asked = asking;
		askingDialog?.close();
		if (!asked) return;
		refusal = await edit.attempt(async () => {
			await server.endLockOf(id, asked.session);
			done = t('study-ended-by-you', { name: asked.name });
		});
		await edit.poll(true);
	}

	/** A time of today as `14:05`, of another day with its date. */
	function when(at: string): string {
		return new Date(at).toDateString() === new Date().toDateString()
			? shortTime(at)
			: shortMoment(at);
	}

	function endedText(end: Ended): string {
		if (end.at === null) return t('study-ended-unknown');
		const time = when(end.at);
		if (end.reason === 'idle') return t('study-ended-idle', { time });
		if (end.reason === 'administrator') return t('study-ended-administrator', { name: end.by ?? '', time });
		if (end.reason === 'replaced') return t('study-ended-replaced', { time });
		return t('study-ended-finished', { time });
	}

	/** The fields of an ended lock are put away. */
	function closeEnded() {
		edit.ended = null;
		typing = null;
	}

	async function startEditing() {
		done = null;
		refusal = await edit.start();
	}

	async function finishEditing() {
		if (edit.token) refusal = await edit.finish(edit.token, () => (typing = null));
	}

	/** Say the verdict once when a recalculation changed it: after a saved entry here, after the
	 * end of a drag in the chart of story 3.6, never during one. */
	function announce(before: string) {
		if (!study) return;
		const now = verdictSummary(study);
		if (now !== before) announced = now;
	}

	/** The preview in flight, the move that waits for it, and a count that a stored entry raises:
	 * an answer to a preview sent before it is dropped. */
	let flight: Promise<void> | null = null;
	let nextMove: { field: server.LineJudgment; value: string } | null = null;
	let generation = 0;
	/** A line is held, from its first move to its release: a split change waits for the release. */
	let dragging = false;

	function dropPreview(keepMoved = false) {
		generation += 1;
		nextMove = null;
		if (!keepMoved) {
			moving = null;
			dragging = false;
			edit.released();
		}
		preview = null;
	}

	/** The value a line and its fields show: where it is moved to, else as stored. */
	function lineValue(field: server.DecimalJudgment): string | null {
		return moving?.field === field ? moving.value : (study?.judgment.values[field] ?? null);
	}

	/** E03-REQ-85, 87 — a line moves: the line and its fields show the value at once; the server
	 * previews it, one request at a time, the last value last. A drag is input (E03-REQ-54). */
	function moveLine(field: server.LineJudgment, value: string) {
		if (!editing) return;
		dragging = true;
		moving = { field, value };
		void edit.signal();
		nextMove = { field, value };
		if (!flight) flight = previewMoves().finally(() => (flight = null));
	}

	async function previewMoves() {
		while (nextMove) {
			const asked = nextMove;
			nextMove = null;
			const held = edit.token;
			const at = study;
			if (!held || !at) return;
			const sent = generation;
			try {
				const seen = await server.preview(id, held, at.version, asked.field, asked.value);
				if (sent === generation && moving) preview = seen;
			} catch (e) {
				// A lost lock shows at once; any other refusal waits for the release, whose entry
				// says what became of it.
				const code = asRefusal(e).code;
				if (code === 'no_lock' || code === 'not_signed_in') void edit.poll(true);
			}
		}
	}

	/** E03-REQ-86, 90 — the line is released: its value is stored by an ordinary entry, after the
	 * preview in flight, and the verdict is said once. */
	async function settleLine(field: server.LineJudgment, value: string) {
		nextMove = null;
		dragging = false;
		if (flight) await flight;
		generation += 1;
		// Not saved: the line and its fields keep the value, and Retry saves it (E03-REQ-37).
		const saving = save({ kind: 'judgment', field, value });
		// In the queue after the entry of the release.
		edit.released();
		await saving;
		// Another line moved meanwhile keeps its own preview.
		if (!moving || moving.field === field) preview = null;
	}

	/** The held line went away before its release: nothing is stored, so the line and its fields
	 * show the stored value again, and a split change put off for it is read now. */
	function abandonLine() {
		dropPreview();
	}

	/** E04-REQ-74, 75 — a waiting line applied or declined, by its revision. Once no line is
	 * left, the focus goes to the band that asks for the judgments, and the page says what was
	 * done: the list that said it is gone. */
	async function decideLine(
		line: server.NewData['lines'][number],
		apply: boolean
	): Promise<boolean> {
		const kind = apply ? 'apply' : 'decline';
		const saved = await save({ kind, figure: line.kind, year: line.year, fact: line.fact });
		// A value that waits no more: the page reads the study again, with the list as it is, and
		// the focus goes to the next line, to "Review", or to the band that follows the lines.
		if (!saved && edit.status?.kind === 'failed' && edit.status.refusal.code === 'not_waiting') {
			await read();
			await tick();
			const next =
				document.querySelector<HTMLElement>('#new-data-lines:not([hidden]) [data-apply]') ??
				document.getElementById('new-data-review') ??
				document.getElementById('review-band');
			if (next) reveal(next);
			else focusVerdict();
		}
		if (saved && !study?.new_data) {
			const name = { figure: kindName(line.kind), year: String(line.year) };
			reviewSaid = t(apply ? 'new-data-applied' : 'new-data-declined', name);
			await tick();
			document.getElementById('review-band')?.focus();
		}
		return saved;
	}

	/** E04-REQ-79 — a judgment confirmed unchanged; the last one ends the review (E04-REQ-78). */
	async function confirmReview(field: server.ReviewJudgment) {
		if (!(await save({ kind: 'confirm', field }))) return;
		reviewSaid = study?.review.unfinished
			? t('review-confirmed', { judgment: judgmentName(field) })
			: `${t('review-confirmed', { judgment: judgmentName(field) })} ${t('review-finished')}`;
		// The button is gone: the focus goes to the next judgment that awaits, or to the verdict.
		await tick();
		const next = nextToConfirm();
		if (next) reveal(next);
		else focusVerdict();
	}

	/** The first "Confirm" still waiting, or the first "Change" of a judgment without a value. */
	function nextToConfirm(): HTMLElement | null {
		return (
			document.querySelector<HTMLElement>('[data-review="awaits"] [data-confirm]') ??
			document.querySelector<HTMLElement>('[data-review="awaits"] [data-change]')
		);
	}

	/** The verdict bar takes the focus, as the place where the review ends. */
	function focusVerdict() {
		reveal(document.getElementById('study-verdict'));
	}

	/** "Change": the field of the judgment takes the focus; a value typed there is the change. */
	function changeReview(field: server.ReviewJudgment) {
		const target =
			field === 'forecast_low_option'
				? document.querySelector<HTMLElement>('input[name="forecast-low-option"]:checked')
				: field === 'excluded_years'
					? document.querySelector<HTMLElement>('[data-excluded-years] input')
					: field === 'projection_start'
						? document.getElementById('j-projection-start')
						: document.getElementById(`j-${field}`);
		reveal(target);
	}

	/** E03-REQ-72 — the proposal becomes this member's judgment; the server calculates it. */
	function acceptProposal(field: 'projected_sales_growth_pct' | 'projected_eps_growth_pct') {
		void save({ kind: 'accept', field });
	}

	async function save(entry: server.Entry): Promise<boolean> {
		const saved = await edit.send(
			(held, version) => server.enter(id, held, version, entry),
			() => void save(entry)
		);
		// A judgment of the moved line is stored (its release, Retry, or a value typed in its
		// field): the line shows the study again.
		if (saved && entry.kind === 'judgment' && moving?.field === entry.field) moving = null;
		return saved;
	}

	/** E03-REQ-98 — the server validates only when nothing blocks it, with the lock. */
	function validateStudy() {
		void edit.send(
			(held, version) => server.validate(id, held, version),
			() => validateStudy()
		);
	}

	/** The height of the sticky block, so that a place brought into view clears it (app.css). */
	let stickyHeight = $state(0);
	$effect(() => {
		document.documentElement.style.setProperty('--sticky-height', `${stickyHeight}px`);
		return () => document.documentElement.style.removeProperty('--sticky-height');
	});

	/** E03-REQ-109 — the concerns not withdrawn, beside the verdict. */
	const concerns = $derived(study?.notes.filter((n) => n.concern && n.withdrawal === null) ?? []);

	/** E03-REQ-115 — an earlier value in its field, as if typed: the holder confirms it or presses
	 * Escape (INV-1: the copy saves nothing). */
	function copyValue(field: server.DecimalJudgment | 'rationale', text: string) {
		const box = document.getElementById(`j-${field}`);
		if (!(box instanceof HTMLInputElement || box instanceof HTMLTextAreaElement)) return;
		box.value = text;
		box.dispatchEvent(new Event('input', { bubbles: true }));
		box.focus();
	}

	/** E03-REQ-91 — the panel's items, each leading to its place. */
	const blockers = $derived(
		study ? blockerItems(study.blockers, (field) => judgmentName(field as server.JudgmentField)) : []
	);

	/** An item of the panel leads to its place: the figure, the judgment, the rationale, the
	 * price, or the year to add. */
	async function goTo(place: server.Blocker) {
		// E03-REQ-133 — the suspicious figures are answered one at a time, in the check panel.
		if (place.kind === 'suspicious') {
			checking = true;
			await tick();
			document.getElementById('check-panel')?.scrollIntoView({ block: 'nearest' });
			return;
		}
		if ('figure' in place) {
			if (folded.includes(1)) folded = folded.filter((s) => s !== 1);
			await focusCell(place.year, place.figure);
			return;
		}
		let target: string;
		switch (place.kind) {
			case 'proposed':
				// The proposal is accepted or replaced beside the judgment that gives it: the item
				// names that judgment (UX review 2026-12-18, item 1).
				target = `j-${proposedSource(place.field)}`;
				break;
			case 'empty_judgment':
				target = `j-${place.field}`;
				break;
			case 'rationale':
				target = 'j-rationale';
				break;
			case 'stale_price':
			case 'missing_price':
				target = 'typed-price';
				break;
			case 'review': {
				// "Review" while a line waits; otherwise the first judgment to confirm.
				await tick();
				const place = study?.new_data
					? document.getElementById('new-data-review')
					: nextToConfirm();
				reveal(place ?? document.getElementById('judgments-title'));
				return;
			}
			default:
				if (folded.includes(1)) folded = folded.filter((s) => s !== 1);
				target = 'add-year';
		}
		await tick();
		reveal(document.getElementById(target));
	}

	/** Focus a place and bring it into view below the sticky verdict bar: `scroll-margin-top`
	 * (app.css) keeps it clear of the bar (UX review, item 11). */
	function reveal(element: HTMLElement | null) {
		if (!element) return;
		element.focus({ preventScroll: true });
		element.scrollIntoView({ block: 'nearest' });
	}

	function undoLast() {
		void edit.send(
			(held, version) => server.undo(id, held, version),
			() => undoLast()
		);
	}

	/** E03-REQ-38 — a point or a comma; `undefined` when the text is not a number. */
	function number(text: string): string | null | undefined {
		const value = typedNumber(text, numberFormat() === 'comma');
		if (value === null) {
			edit.status = { kind: 'failed', refusal: new server.Refusal('invalid_number'), retry: null };
			return undefined;
		}
		return value === '' ? null : value;
	}

	async function confirmFigure(year: number, kind: Kind, text: string, how: 'enter' | 'leave') {
		const value = number(text);
		if (value === undefined) return false;
		const saved = await save({ kind: 'figure', figure: kind, year, value });
		if (saved) closeTyping(how);
		return saved;
	}

	function closeTyping(how: 'enter' | 'leave' | 'escape') {
		const was = typing;
		typing = null;
		if (was && how !== 'leave') focusCell(was.year, was.kind);
	}

	async function focusCell(year: number, kind: Kind) {
		await tick();
		reveal(document.getElementById(`cell-${year}-${kind}`));
	}

	async function confirmJudgment(field: server.DecimalJudgment, text: string) {
		const value = number(text);
		if (value === undefined) return false;
		return save({ kind: 'judgment', field, value });
	}

	async function confirmPrice(text: string) {
		const value = number(text);
		if (value === undefined) return false;
		if (value === null) return true;
		return save({ kind: 'price', value });
	}

	/** A ✓ cell is protected: it is typed only once its ✓ is cleared, and the page says so. */
	function startTyping(year: number, kind: Kind, cell: server.FactCell | null, initial?: string) {
		if (cell?.tag === 'validated') {
			edit.status = { kind: 'failed', refusal: new server.Refusal('checked_cell'), retry: null };
			return;
		}
		typing = { year, kind, initial };
	}

	/** E03-REQ-44 — the option is saved when chosen with the mouse, Space or Return, or when
	 * the focus leaves the group; arrow keys alone only move through the choices. */
	let arrowed = false;
	async function confirmOption(letter: 'a' | 'b' | 'c' | 'd') {
		if (!study || study.judgment.option === letter) return;
		const saved = await save({ kind: 'option', letter });
		if (!saved) {
			await tick();
			// A choice that was not saved is not shown as chosen.
			document
				.querySelectorAll<HTMLInputElement>('input[name="forecast-low-option"]')
				.forEach((r) => (r.checked = r.value === study?.judgment.option));
		}
	}

	function optionChange(e: Event) {
		const radio = e.currentTarget as HTMLInputElement;
		if (arrowed) arrowed = false;
		else void confirmOption(radio.value as 'a' | 'b' | 'c' | 'd');
	}

	function optionKey(e: KeyboardEvent) {
		const radio = e.currentTarget as HTMLInputElement;
		if (e.key.startsWith('Arrow')) arrowed = true;
		else if (e.key === 'Enter' && radio.checked) {
			e.preventDefault();
			void confirmOption(radio.value as 'a' | 'b' | 'c' | 'd');
		}
	}

	function optionLeave(e: FocusEvent) {
		const group = e.currentTarget as HTMLElement;
		if (group.contains(e.relatedTarget as Node | null)) return;
		arrowed = false;
		const chosen = group.querySelector<HTMLInputElement>('input:checked');
		if (chosen) void confirmOption(chosen.value as 'a' | 'b' | 'c' | 'd');
	}

	/** E03-REQ-41, 43 — Space sets ✓ on one cell; on a ✓ cell it sets "to review". */
	function check(year: number, kind: Kind, cell: server.FactCell) {
		void save({ kind: 'check', figure: kind, year, checked: cell.tag !== 'validated' });
	}

	/** E03-REQ-141 — a typed figure of the line at the top, shown and focused in the table. */
	async function goToTyped(typed: server.TypedFigure) {
		if (folded.includes(1)) folded = folded.filter((s) => s !== 1);
		await focusCell(typed.year, typed.figure);
	}

	/** E03-REQ-134, 136 — « Exact »: ✓ on the figure; on a missing one, the year is left out of
	 * the growth lines, as the member's judgment. */
	function checkExact(item: server.Suspicious): Promise<boolean> {
		return item.reason === 'missing'
			? save({ kind: 'excluded', year: item.year, excluded: true })
			: save({ kind: 'check', figure: item.figure, year: item.year, checked: true });
	}

	/** E03-REQ-135 — « Correct »: the figure is typed in its cell of the table. */
	async function checkCorrect(item: server.Suspicious, cell: server.FactCell | null) {
		if (folded.includes(1)) {
			folded = folded.filter((s) => s !== 1);
			await tick();
		}
		startTyping(item.year, item.figure, cell);
	}

	/** Escape or « Close »: the focus goes back to the item that opened the panel (E03-REQ-137). */
	async function closeCheck() {
		checking = false;
		await tick();
		document.getElementById('blocker-suspicious')?.focus();
	}

	/** A figure that a check flags and that no member answered yet (E03-REQ-131). */
	const pendingCheck = (year: number, kind: Kind) =>
		study?.suspicious.some((s) => s.year === year && s.figure === kind) ?? false;

	/** E03-REQ-40, 137 — the next cell after the focused one that is suspicious or to review. */
	async function nextUnchecked() {
		if (folded.includes(1)) {
			folded = folded.filter((s) => s !== 1);
			await tick();
		}
		const order = rows.flatMap((y) =>
			server.YEARLY_KINDS.map((kind) => ({ year: y.year, kind, cell: y.cells[kind] }))
		);
		const here = order.findIndex(
			(c) => document.activeElement?.id === `cell-${c.year}-${c.kind}`
		);
		const open = (c: (typeof order)[number]) =>
			(pendingCheck(c.year, c.kind) && document.getElementById(`cell-${c.year}-${c.kind}`) !== null) ||
			c.cell?.tag === 'to_review';
		const next = order.find((c, i) => i > here && open(c)) ?? order.find(open);
		allChecked = !next;
		if (next) focusCell(next.year, next.kind);
	}

	function cellKey(e: KeyboardEvent, year: number, kind: Kind, cell: server.FactCell | null) {
		if (!editing || e.ctrlKey || e.metaKey || e.altKey) return;
		if (e.key === ' ') {
			e.preventDefault();
			if (cell) check(year, kind, cell);
		} else if (e.key === 'Enter' || e.key === 'F2') {
			e.preventDefault();
			startTyping(year, kind, cell);
		} else if (/^[0-9.,-]$/.test(e.key)) {
			e.preventDefault();
			startTyping(year, kind, cell, e.key);
		}
	}

	/** E03-REQ-54 — whatever changes a field (a key, a paste, a cut) is input; the chart of story
	 * 3.6 calls `edit.signal()` when a line is dragged. */
	function pageInput(e: Event) {
		const target = e.target as HTMLElement | null;
		if (editing && target?.closest('input, textarea')) void edit.signal();
	}

	/** N, anywhere but in a field. */
	function pageKey(e: KeyboardEvent) {
		if (e.key === 'Escape' && tip) {
			tip = null;
			return;
		}
		if (!editing || e.ctrlKey || e.metaKey || e.altKey) return;
		const target = e.target as HTMLElement | null;
		if (target?.closest('input, textarea, select')) return;
		if (e.key === 'n' || e.key === 'N') {
			e.preventDefault();
			void nextUnchecked();
		}
	}

	/** « Add a year » offers no year before the ten years of the study (review pass 2 of story
	 * 3.10): a figure typed there would never be seen. The reason stands beside the button. */
	const yearTooEarly = $derived.by(() => {
		const year = Number(newYear);
		const first = study?.first_year ?? null;
		return first !== null && /^\d{4}$/.test(newYear.trim()) && year < first;
	});

	function addYear() {
		if (yearTooEarly) return;
		const year = Number(newYear);
		if (Number.isInteger(year) && year >= 1900 && year <= 2200) {
			extraYears = [...extraYears, year];
			newYear = '';
		} else {
			edit.status = { kind: 'failed', refusal: new server.Refusal('invalid_entry'), retry: null };
		}
	}

	/** E03-REQ-51 — who set a judgment, when, under which method, from which facts. */
	async function showDetails(field: server.JudgmentField) {
		refusal = await edit.attempt(async () => {
			details = { field, read: await server.readJudgment(id, field) };
		});
	}

	function judgmentName(field: server.JudgmentField): string {
		switch (field) {
			case 'judged_avg_high_pe':
				return t('study-j-judged-avg-high-pe');
			case 'judged_avg_low_pe':
				return t('study-j-judged-avg-low-pe');
			case 'estimated_high_eps':
				return t('study-j-estimated-high-eps');
			case 'estimated_low_eps':
				return t('study-j-estimated-low-eps');
			case 'projected_sales_growth_pct':
				return t('study-j-projected-sales-growth-pct');
			case 'projected_eps_growth_pct':
				return t('study-j-projected-eps-growth-pct');
			case 'recent_severe_low':
				return t('study-j-recent-severe-low');
			case 'present_full_year_dividend':
				return t('study-j-present-full-year-dividend');
			case 'forecast_low_option':
				return t('study-j-forecast-low-option');
			case 'excluded_years':
				return t('study-j-excluded-years');
			case 'projection_start':
				return t('study-j-projection-start');
			default:
				return t('study-j-rationale');
		}
	}

	/** E01-REQ-23 — the starting point is saved when chosen. */
	async function chooseStart(e: Event) {
		const select = e.currentTarget as HTMLSelectElement;
		const basis = select.value as server.ProjectionStart;
		if (!study || study.judgment.projection_start === basis) return;
		const saved = await save({ kind: 'start', basis });
		if (!saved) select.value = study.judgment.projection_start;
	}

	/** E03-REQ-147 — one axis or separate axes on the growth chart, saved for the member. */
	const axes = $derived(session.installation?.member?.chart_axes ?? 'one');
	/** The reason of a refusal, said beside the choice by the chart, or `null` once saved. */
	async function chooseAxes(chosen: server.ChartAxes): Promise<string | null> {
		const refused = await session.attempt(() => session.chooseChartAxes(chosen));
		return refused ? refused.text() : null;
	}

	/** E03-REQ-156, 162 — the key of the help of a judgment in the catalogue. */
	const judgmentHelp = (field: server.JudgmentField) => `help-j-${field.replaceAll('_', '-')}`;
	/** The key of the help of a yearly figure. */
	const figureHelp = (kind: Kind) => `help-figure-${kind.replaceAll('_', '-')}`;

	/** E03-REQ-153 — the values the NAIC form uses for a judgment, shown beside it; every one
	 * from the server, the moved line's preview included. */
	function references(field: server.JudgmentField): string[] {
		if (!f) return [];
		const chart = shown?.chart ?? null;
		const latestEps = f.s1.latest.eps;
		const yearly = (title: string, rows: { year: number; value: string | null }[]) => {
			const known = rows.filter((r) => r.value != null);
			if (known.length === 0) return `${title} ${t('ref-none')}`;
			return `${title} ${known
				.map((r) => t('ref-yearly', { year: String(r.year), value: amount(r.value!) }))
				.join(' · ')}`;
		};
		const horizon = (key: 'sales' | 'eps') => {
			const p = chart?.[key];
			if (!p) return [];
			const text = t(key === 'sales' ? 'ref-horizon-sales' : 'ref-horizon-eps', {
				year: String(p.to.year),
				value: amount(p.to.value)
			});
			return [p.proposed ? t('ref-horizon-proposed', { text }) : text];
		};
		const latest = (key: 'sales' | 'eps') => {
			const l = key === 'sales' ? f!.s1.latest.sales : latestEps;
			return l
				? [
						t(key === 'sales' ? 'ref-latest-sales' : 'ref-latest-eps', {
							year: String(l.year),
							value: amount(l.value)
						})
					]
				: [];
		};
		const option = (letter: server.ForecastLowOption) =>
			t('ref-option', { option: optionName(letter), value: n(f!.s4.candidates[letter]) });
		switch (field) {
			case 'projected_sales_growth_pct':
				return [
					t('ref-historical', { value: pct(f.s1.sales_growth) }),
					...latest('sales'),
					...horizon('sales')
				];
			case 'projected_eps_growth_pct':
				return [
					t('ref-historical', { value: pct(f.s1.eps_growth) }),
					...latest('eps'),
					...horizon('eps')
				];
			case 'estimated_high_eps':
			case 'estimated_low_eps':
				return [
					...latest('eps'),
					...horizon('eps'),
					t('ref-trailing-eps', { value: n(study?.trailing_eps?.value) })
				];
			case 'judged_avg_high_pe':
				return [
					t('ref-average-high-pe', { value: n(f.s3.avg_d) }),
					yearly(
						t('ref-high-pe-years'),
						f.s3.rows.map((r) => ({ year: r.year, value: r.d }))
					)
				];
			case 'judged_avg_low_pe':
				return [
					t('ref-average-low-pe', { value: n(f.s3.avg_e) }),
					yearly(
						t('ref-low-pe-years'),
						f.s3.rows.map((r) => ({ year: r.year, value: r.e }))
					)
				];
			case 'recent_severe_low':
				return [
					yearly(
						t('ref-low-prices'),
						f.s3.rows.map((r) => ({ year: r.year, value: r.b }))
					),
					t('ref-option-c', { value: n(f.s4.candidates.c) })
				];
			case 'present_full_year_dividend':
				return [
					yearly(
						t('ref-dividends'),
						f.s3.rows.map((r) => ({ year: r.year, value: r.f }))
					),
					t('ref-option-d', { value: n(f.s4.candidates.d) })
				];
			case 'forecast_low_option':
				return (['a', 'b', 'c', 'd'] as const).map(option);
			default:
				return [];
		}
	}

	function optionName(letter: server.ForecastLowOption): string {
		if (letter === 'a') return t('study-j-option-a');
		if (letter === 'b') return t('study-j-option-b');
		if (letter === 'c') return t('study-j-option-c');
		return t('study-j-option-d');
	}

	function tagName(tag: server.FactCell['tag']): string {
		if (tag === 'validated') return t('study-tag-validated');
		if (tag === 'to_review') return t('study-tag-to-review');
		return t('study-tag-none');
	}

	/** Why a missing figure is suspicious, in words; `null` when it is not (E03-REQ-129). */
	function missingReason(year: number, kind: Kind): string | null {
		const item = study?.suspicious.find((s) => s.year === year && s.figure === kind);
		return item ? suspiciousText(kind, year, item) : null;
	}

	/** E03-REQ-138 — the tooltip of a typed figure, outside the scrolling table so that it is
	 * never cut; Escape closes it (WCAG 1.4.13). */
	let tip = $state<{
		text: string;
		x: number;
		y: number;
		anchor: HTMLElement;
		hover: boolean;
	} | null>(null);
	function showTip(e: Event, cell: server.FactCell) {
		if (cell.source !== 'typed') return;
		const anchor = e.currentTarget as HTMLElement;
		const r = anchor.getBoundingClientRect();
		const text = `${t('study-cell-typed')}. ${typedTip(cell)}`;
		tip = { text, x: r.right, y: r.top, anchor, hover: e.type === 'mouseenter' };
	}

	/** A scroll closes a tooltip shown under the pointer (review pass 2); one shown by the focus
	 * follows its cell, which the browser may scroll into view as it takes the focus. */
	function scrolled() {
		if (!tip) return;
		if (tip.hover) {
			tip = null;
			return;
		}
		const r = tip.anchor.getBoundingClientRect();
		tip = { ...tip, x: r.right, y: r.top };
	}

	/** E03-REQ-138 — who typed a figure, when, and the EODHD value it replaces. */
	function typedTip(cell: server.FactCell): string {
		const by = t('typed-by', { author: cell.author ?? none(), date: shortMoment(cell.at) });
		const replaces = cell.replaces
			? t('typed-replaces', { value: amount(cell.replaces.value) })
			: t('typed-replaces-none');
		return `${by} ${replaces}`;
	}

	function figureName(kind: string): string {
		return (server.YEARLY_KINDS as readonly string[]).includes(kind) ? kindName(kind as Kind) : kind;
	}

	let downloading = $state(false);
	/** The PDF of the study as a download; on a refusal, the page says why (E03-REQ-117). */
	async function downloadPdf() {
		if (downloading) return;
		downloading = true;
		const failed = await edit.attempt(async () => {
			const { pdf, name } = await server.readStudyPdf(id);
			const address = URL.createObjectURL(pdf);
			const link = document.createElement('a');
			link.href = address;
			link.download = name;
			link.click();
			setTimeout(() => URL.revokeObjectURL(address), 60_000);
		});
		if (failed) refusal = failed;
		downloading = false;
	}

	async function refresh(from: 'header' | 'blockers' = 'header') {
		if (refreshing) return;
		refreshing = true;
		refreshFrom = from;
		done = null;
		refreshRefusal = null;
		// The run of kind "one" of this security (E04-REQ-105, 106): done, failed with its cause, or
		// still going after 25 seconds.
		refreshRefusal = await edit.attempt(async () => {
			const symbol = study?.symbol ?? '';
			const outcome = await server.refreshPrice(id);
			if (outcome.state === 'failed') {
				// The cause of the failure stands beside the price as well (E04-REQ-43).
				await read();
				throw new server.UpdateFailed(symbol, outcome);
			}
			if (outcome.state === 'going') {
				done = t('one-going', { symbol });
				return;
			}
			const before = study ? verdictSummary(study) : '';
			await read();
			// A new price recalculates the verdict: said once, like after an entry.
			announce(before);
			done = t('study-price-refreshed');
		});
		refreshing = false;
	}

	/** A split starts or stops waiting: the verdict and the blockers change, and are said once. */
	/** The lines of new data are shown. */
	let reviewOpen = $state(false);
	/** A split waits on the new data (`split_review_first`): Review opens, with the focus on it. */
	async function openReview() {
		reviewOpen = true;
		await tick();
		document.getElementById('new-data-review')?.focus();
	}

	async function readSplits() {
		const before = study ? verdictSummary(study) : '';
		await read();
		announce(before);
	}

	/** The fold state is kept for this member and this study (E03-REQ-22). */
	async function toggle(section: number) {
		const before = folded;
		const fold = !folded.includes(section);
		folded = fold ? [...folded, section] : folded.filter((s) => s !== section);
		const failed = await edit.attempt(() => server.saveFold(id, section, fold));
		// The page shows only what the server kept.
		if (failed) {
			folded = before;
			refusal = failed;
		}
	}

	function kindName(kind: Kind): string {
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
			case 'book_value_per_share':
				return t('study-kind-book-value');
		}
	}

	function sourceName(cell: { source: server.FactCell['source']; provider?: string }): string {
		if (cell.source === 'rescaled') return t('study-source-rescaled');
		return cell.source === 'typed' ? t('study-source-typed') : t('study-source-provider');
	}

	function lineText(line: server.Line): string {
		if ('growth' in line) {
			return t('study-line', {
				growth: amount(line.growth),
				spread: amount(line.spread),
				first: String(line.first),
				last: String(line.last)
			});
		}
		if (line.reason === 'not_positive') return t('study-line-not-positive', { year: String(line.year) });
		if (line.reason === 'too_few_years') return t('study-line-too-few-years', { kept: line.kept });
		return t('study-line-out-of-range');
	}

	function trendText(trend: server.Trend): string {
		if (trend === 'up') return t('study-trend-up');
		if (trend === 'even') return t('study-trend-even');
		if (trend === 'down') return t('study-trend-down');
		return none();
	}

	function stateText(state: server.Study['state']): string {
		if (state === 'validated') return t('study-state-validated');
		if (state === 'changed') return t('study-state-changed');
		return t('study-state-draft');
	}

	const sections = $derived([
		{ number: 1, title: t('study-s1-title') },
		{ number: 2, title: t('study-s2-title') },
		{ number: 3, title: t('study-s3-title') },
		{ number: 4, title: t('study-s4-title') },
		{ number: 5, title: t('study-s5-title') }
	]);

	/** The line shown in place of a folded section. */
	function summary(section: number): string {
		if (!f) return t('study-figures-unavailable');
		switch (section) {
			case 1:
				return t('study-s1-summary', { sales: pct(f.s1.sales_growth), eps: pct(f.s1.eps_growth) });
			case 2:
				return t('study-s2-summary', { a: pct(f.s2.avg_a), b: pct(f.s2.avg_b) });
			case 3:
				return t('study-s3-summary', { average: n(f.s3.avg_pe), current: n(f.s3.current_pe) });
			case 4:
				return t('study-s4-summary', {
					high: n(f.s4.forecast_high),
					low: n(f.s4.forecast_low),
					ratio: ratioText(f.s4.ratio)
				});
			default:
				return t('study-s5-summary', { total: pct(f.s5.total_return) });
		}
	}

	const cellClass =
		'w-full rounded px-1 py-0.5 text-right tabular-nums hover:bg-surface aria-[pressed=true]:bg-primary/10';
	const th = 'px-2 py-1 text-right font-medium';
	const td = 'px-2 py-1 text-right tabular-nums';
</script>

<!-- A scroll of the page or of the table closes the tooltip of a typed figure (review pass 2). -->
<svelte:window onkeydown={pageKey} oninput={pageInput} onscrollcapture={scrolled} />

<!-- Screens, section 6 — every draggable line has a labelled number field beside its chart: drag
     and type stay in step (E03-REQ-85). -->
{#snippet lineFields(fields: server.LineJudgment[])}
	{#if fieldsShown}
		<p class="mt-4 text-muted">{t('chart-edit-hint')}</p>
		<div class="mt-2 flex flex-wrap gap-4">
			{#each fields as field (field)}
				<label class="flex flex-col">
					<span>{t('chart-line-of', { judgment: judgmentName(field) })}</span>
					<Entry
						id="line-{field}"
						value={editable(lineValue(field), decimal)}
						readonly={!editing}
						confirm={(text) => confirmJudgment(field, text)}
						class="w-32 rounded border border-field px-2 py-1 text-right read-only:bg-surface"
					/>
				</label>
			{/each}
		</div>
	{/if}
{/snippet}

<svelte:head>
	<title>{study ? (study.company_name ?? study.symbol) : t('studies-title')} · {t('app-name')}</title>
</svelte:head>

<div role="alert">
	{#if refusal}
		<p class="mb-4 rounded bg-error-soft px-3 py-2 text-sm text-error">{refusal.text()}</p>
	{/if}
</div>
<div role="status">
	{#if refreshing && study}
		<p class="mb-4 text-sm">{t('one-updating', { symbol: study.symbol })}</p>
	{:else if done}<p class="mb-4 text-sm">{done}</p>{/if}
</div>

<!-- Why "Refresh price" was refused, the budget of the day for one, under the button chosen
     (E04-REQ-115). -->
{#snippet refreshRefused(from: 'header' | 'blockers')}
	<div role="alert">
		{#if refreshRefusal && refreshFrom === from}
			<p class="mt-2 rounded bg-error-soft px-3 py-2 text-sm text-error" data-refusal>
				{refreshRefusal.text()}
			</p>
		{/if}
	</div>
{/snippet}

<!-- E03-REQ-213 — « Delete the study », for a member whom E03-REQ-206 allows, never while a member
     holds the edit hand; its dialog says that it is final, and acts once the symbol is typed. -->
{#snippet deleteButton()}
	{#if study?.may_delete && !editing && !study.editor}
		<span class="flex items-center" bind:this={deleteOpener}>
			<Button class="px-3 py-1 text-sm" label={t('study-delete')} onclick={openDeleting} />
			<Help label={t('study-delete')} key="help-study-delete" />
		</span>
	{/if}
{/snippet}

<!-- Drawn outside the header, so that a re-read that hides the button leaves it open (review). -->
{#if deleting && study}
	<dialog
		bind:this={deleteDialog}
		onclose={closedDeleting}
		aria-labelledby="delete-title"
		aria-describedby="delete-final"
		class="m-auto max-w-lg rounded-lg border border-line bg-white p-4 text-sm backdrop:bg-black/30"
		data-delete-dialog
	>
		<form class="space-y-3" onsubmit={deleteConfirmed}>
			<h2 id="delete-title" class="text-lg font-semibold">
				{t('study-delete-title', { symbol: study.symbol })}
			</h2>
			<p id="delete-final" class="font-medium">{t('study-delete-final')}</p>
			<p>{t('study-delete-stays')}</p>
			<div>
				<label class="block" for="delete-symbol">{t('study-delete-symbol', { symbol: study.symbol })}</label>
				<input
					id="delete-symbol"
					class="mt-1 w-48 rounded border border-field px-2 py-1"
					autocomplete="off"
					spellcheck="false"
					bind:value={deleteSymbol}
				/>
			</div>
			<div>
				<label class="block" for="delete-reason">{t('study-delete-reason')}</label>
				<textarea
					id="delete-reason"
					class="mt-1 h-20 w-full rounded border border-field px-2 py-1"
					maxlength="500"
					bind:value={deleteReason}
				></textarea>
			</div>
			<div role="alert">
				{#if deleteRefusal}
					<p class="rounded bg-error-soft px-3 py-2 text-error">{deleteRefusal.text()}</p>
				{/if}
			</div>
			<div class="flex flex-wrap items-center justify-end gap-2">
				<Button class="px-3 py-1" label={t('notes-cancel')} onclick={() => deleteDialog?.close()} />
				<Button
					type="submit"
					filled
					class="px-3 py-1"
					label={t('study-delete-confirm')}
					reason={deleteReasonOf}
					working={deleteBusy}
					workingLabel={t('button-working')}
				/>
			</div>
		</form>
	</dialog>
{/if}

{#if study}
	<!-- Header of the form -->
	<header class="rounded-lg border border-line bg-white px-4 py-3">
		<div class="flex flex-wrap items-start justify-between gap-4">
			<div>
				<p class="text-sm text-muted">{t('study-form-title')}</p>
				<h1 class="text-2xl font-semibold" tabindex="-1" bind:this={heading}>{study.company_name ?? study.symbol}</h1>
			</div>
			<div class="flex flex-wrap items-center gap-3">
				<!-- E03-REQ-165 — the glossary explains every term of the study. -->
				<a href="/glossary" class="text-sm underline underline-offset-4" data-glossary>{t('glossary-link')}</a>
				<!-- E03-REQ-117 — any reader downloads the study, in their own language; a refusal is
				     said on the page. A phone reads it too (UX review 2026-12-18, item 18). -->
				<button
					type="button"
					onclick={downloadPdf}
					aria-disabled={downloading ? 'true' : undefined}
					title={t('study-pdf-hint')}
					class="button min-h-6 px-2 text-sm max-sm:min-h-8"
				>
					{downloading ? t('button-downloading') : t('study-pdf')}
				</button>
				<!-- The state as a filled tag, not a button (UX review, item 6). -->
				<p class="rounded-full bg-line px-3 py-0.5 text-sm font-medium max-sm:hidden" data-state-tag>
					{stateText(study.state)}
				</p>
			</div>
		</div>
		{#if study.archived}
			<!-- E03-REQ-194 — archived, in words, on a phone too; its reason as the member wrote it. -->
			<div
				class="mt-3 rounded border-2 border-ink px-3 py-2 text-sm"
				tabindex="-1"
				bind:this={archivedBanner}
				data-archived-banner
			>
				<p class="font-medium">
					{t('study-archived-by', { name: study.archived.by, date: momentDay(study.archived.at) })}
				</p>
				{#if study.archived.reason}
					<p class="mt-1 whitespace-pre-line">{t('study-archived-reason', { reason: study.archived.reason })}</p>
				{/if}
				<p class="mt-1">{t('study-archived-read-only')}</p>
			</div>
		{/if}
		<!-- E03-REQ-116 — a narrow screen keeps the name of the study, not its details. -->
		<dl
			class="mt-3 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-sm max-sm:hidden sm:grid-cols-[auto_1fr_auto_1fr]"
		>
			<dt class="text-muted">{t('watchlist-symbol')}</dt>
			<dd>{study.symbol}</dd>
			<dt class="text-muted">{t('watchlist-exchange')}</dt>
			<dd>{study.exchange ?? none()}</dd>
			<dt class="text-muted">{t('watchlist-quote-currency')}</dt>
			<dd>{study.quote_currency}</dd>
			<dt class="text-muted">{t('watchlist-statement-currency')}</dt>
			<dd>{study.statement_currency ?? none()}</dd>
			<dt class="text-muted">{t('study-price')}</dt>
			<dd>
				{#if study.price}
					{t(study.price.stale ? 'study-price-of-stale' : 'study-price-of', {
						value: amount(study.price.value),
						currency: study.price.currency,
						date: shortDay(study.price.date)
					})}
				{:else}
					{none()}
				{/if}
			</dd>
			<dt class="text-muted">{t('study-trailing-eps')}</dt>
			<dd>
				{#if study.trailing_eps}
					{t('study-trailing-eps-of', {
						value: amount(study.trailing_eps.value),
						currency: study.trailing_eps.currency,
						end: shortDay(study.trailing_eps.end)
					})}
				{:else}
					{none()}
				{/if}
			</dd>
			<dt class="text-muted">{t('study-prepared')}</dt>
			<dd>{t('study-prepared-by', { name: study.created_by, date: shortMoment(study.created_at) })}</dd>
		</dl>
		{#if study.statement_currency && study.statement_currency !== study.quote_currency}
			<p class="mt-3 text-sm max-sm:hidden">
				{t('study-currencies-differ', {
					statements: study.statement_currency,
					quote: study.quote_currency
				})}
			</p>
		{/if}
		{#if study.unknown_zone}
			<!-- The age of the price counts from today in Europe/Zurich (story 3). -->
			<p class="mt-3 text-sm">{t('days-zone-unknown', { zone: study.unknown_zone })}</p>
		{/if}
		{#if study.typed_currency}
			<p class="mt-3 text-sm max-sm:hidden">
				{t('study-typed-currency', { quote: study.quote_currency, typed: study.typed_currency })}
			</p>
		{/if}
		{#if changes && study.archived}
			<!-- E03-REQ-190, 194 — « Bring back », not on a phone, like every entry. -->
			<div class="mt-3 flex flex-wrap items-center gap-x-4 gap-y-2 max-sm:hidden">
				<Button
					class="px-3 py-1 text-sm"
					label={t('study-bring-back')}
					working={archiveBusy}
					workingLabel={t('button-working')}
					onclick={bringBack}
				/>
				<Help label={t('study-bring-back')} key="help-study-bring-back" />
				{@render deleteButton()}
			</div>
		{:else if changes}
			<!-- E03-REQ-116 — no entry on a narrow screen: no "Edit", no typed price. -->
			<div class="mt-3 flex flex-wrap items-center gap-x-4 gap-y-2 max-sm:hidden">
				<!-- `aria-disabled`, not disabled, during the wait: the focus stays on the button, as on
				     the watchlist; it says that it works, and the status above what goes on. -->
				<Button
					class="px-3 py-1 text-sm"
					label={t('study-refresh-price')}
					working={refreshing && refreshFrom === 'header'}
					workingLabel={t('button-updating')}
					reason={refreshing && refreshFrom !== 'header' ? t('button-reason-updating') : null}
					onclick={() => refresh('header')}
				/>
				{#if fieldsShown}
					<!-- The label stands on the line of its field and of "Refresh price" (UX review, item 17). -->
					<label class="flex items-center gap-2 text-sm">
						<span>{t('study-typed-price')}</span>
						<Entry
							id="typed-price"
							value=""
							readonly={!editing}
							confirm={(text) => confirmPrice(text)}
							class="w-32 rounded border border-field px-2 py-1 text-right read-only:bg-surface"
						/>
					</label>
				{/if}
				{#if editing}
					<!-- The tools of the holder follow below the header. -->
				{:else if study.editor && !study.editor.you}
					<!-- E03-REQ-53 — another member holds the lock: "Edit" is there, inactive, with its
					     reason beside it; the holder band just below says more (E04-REQ-111). -->
					<Button
						class="px-3 py-1 text-sm"
						label={t('study-edit')}
						reason={t('button-reason-held', { name: study.editor.name })}
						describedby="holder-band"
					/>
				{:else if !study.editor}
					<button
						type="button"
						onclick={startEditing}
						class="button-filled px-3 py-1 text-sm"
					>
						{edit.ended ? t('study-edit-again') : t('study-edit')}
					</button>
				{/if}
				<!-- E03-REQ-187 to 189 — « Archive », with its reason; not while a member holds the
				     edit hand, whose band says who; refused for a held security, or when someone took
				     the hand meanwhile, with the server's words. -->
				{#if !editing && !archiving && !study.editor}
					<span class="flex items-center" bind:this={archiveOpener}>
						<Button
							class="px-3 py-1 text-sm"
							label={t('study-archive')}
							onclick={openArchiving}
						/>
						<Help label={t('study-archive')} key="help-study-archive" />
					</span>
					{@render deleteButton()}
				{/if}
			</div>
			{#if archiving}
				<form class="mt-3 max-w-xl space-y-2 text-sm max-sm:hidden" onsubmit={archive} data-archive-form>
					<label class="block" for="archive-reason">{t('study-archive-reason')}</label>
					<textarea
						id="archive-reason"
						bind:this={reasonField}
						class="h-20 w-full rounded border border-field px-2 py-1"
						maxlength="500"
						bind:value={archiveReason}
					></textarea>
					<p class="text-muted">{t('study-archive-keeps')}</p>
					<div class="flex gap-2">
						<Button
							type="submit"
							class="button-filled px-3 py-1"
							label={t('study-archive-confirm')}
							working={archiveBusy}
							workingLabel={t('button-working')}
						/>
						<Button class="px-3 py-1" label={t('notes-cancel')} onclick={closeArchiving} />
					</div>
				</form>
			{/if}
			{@render refreshRefused('header')}
		{/if}
		<!-- E03-REQ-141 — the figures typed by hand, each leading to its cell. -->
		{#snippet typedLinks(list: server.TypedFigure[])}
			{#each list as typed, i (`${typed.year}:${typed.figure}`)}
				{#if typed.outside}<span data-typed-outside>{typedItem(typed)}</span
					>{:else}<button
						type="button"
						class="text-primary underline underline-offset-4"
						onclick={() => goToTyped(typed)}>{typedItem(typed)}</button
					>{/if}{#if i < list.length - 1}<span aria-hidden="true">·</span>{/if}
			{/each}
		{/snippet}
		{#if study.typed.length > TYPED_INLINE}
			<!-- Beyond five, the count, and the list behind a disclosure (story 3.10 review). -->
			<details class="mt-3 text-sm" data-typed-summary>
				<summary class="cursor-pointer">
					<span aria-hidden="true">✎</span>
					{t('typed-summary-many', { count: study.typed.length })}
					<span class="text-primary underline underline-offset-4">{t('typed-see-list')}</span>
				</summary>
				<p class="mt-1 flex flex-wrap items-baseline gap-x-2">{@render typedLinks(study.typed)}</p>
			</details>
		{:else if study.typed.length > 0}
			<p class="mt-3 flex flex-wrap items-baseline gap-x-2 text-sm" data-typed-summary>
				<span aria-hidden="true">✎</span>
				<span>{t('typed-summary', { count: study.typed.length })}</span>
				{@render typedLinks(study.typed)}
			</p>
		{/if}
	</header>

	<!-- The bands of the lock. None takes the focus (E03-REQ-66). -->
	<div role="status" class="text-sm max-sm:hidden">
		{#if edit.signedOut}
			<div class="mt-4 rounded-lg border border-error bg-error-soft px-4 py-2 text-error">
				<p>{t('study-signed-out')}</p>
				<button
					type="button"
					onclick={() => session.noticeEnded(new server.Refusal('not_signed_in'))}
					class="button mt-1 px-3 py-1"
				>
					{t('study-sign-in-here')}
				</button>
			</div>
		{/if}
		{#if edit.offline && fieldsShown}
			<p class="mt-4 rounded-lg border border-error bg-error-soft px-4 py-2 text-error">
				{t('study-offline')}
			</p>
		{/if}
		{#if editing && edit.endsAt && edit.endsAt.left <= 120_000}
			<!-- E03-REQ-56 — two minutes before the end without input: a warning by its word, its sign
			     and its colour, never by colour alone, with a countdown that a screen reader does not
			     hear each second (UX review 2026-12-18, item 8). The zone hues stay for the zones. -->
			<p
				class="mt-4 flex flex-wrap items-center gap-2 rounded-lg border-2 border-error bg-error-soft px-4 py-2"
				data-warning
			>
				<span aria-hidden="true" class="text-error">⚠</span>
				<strong>{t('study-attention')}</strong>
				{t('study-ends-at', { time: when(edit.endsAt.at) })}
				<span aria-hidden="true" class="tabular-nums" data-countdown>{edit.countdown(edit.endsAt)}</span>
				<button
					type="button"
					onclick={() => edit.keep()}
					class="button px-3 py-1"
				>
					{t('study-keep-editing')}
				</button>
			</p>
		{/if}
		{#if edit.ended}
			<!-- E03-REQ-58, 63 — when and why; the fields stay below, read-only. -->
			<div class="mt-4 rounded-lg border border-line bg-surface px-4 py-2">
				<p>{endedText(edit.ended)}</p>
				<p class="mt-1">{t('study-ended-fields')}</p>
				<button
					type="button"
					onclick={closeEnded}
					class="button mt-1 px-3 py-1"
				>
					{t('study-details-close')}
				</button>
			</div>
		{/if}
		{#if study.editor && !editing}
			<p class="mt-4 flex flex-wrap items-center gap-2 rounded-lg border border-line bg-surface px-4 py-2">
				{#if study.editor.you}
					<!-- E03-REQ-60 — the same member, in another tab. -->
					{t('study-other-tab')}
					<button
						type="button"
						onclick={startEditing}
						class="button px-3 py-1"
					>
						{t('study-edit-here')}
					</button>
				{:else if administrator}
					<span id="holder-band">{t('study-held-admin', { name: study.editor.name, since: when(study.editor.since) })}</span>
					<button
						type="button"
						onclick={endTheirEditing}
						class="button px-3 py-1"
					>
						{t('study-end-editing')}
					</button>
				{:else if changes}
					<!-- E03-REQ-52 — the studies level reads and adds a note (E03-REQ-106). -->
					<span id="holder-band">{t('study-held-note', { name: study.editor.name, since: when(study.editor.since) })}</span>
				{:else}
					<!-- E03-REQ-52 — the read-only level reads. -->
					<span id="holder-band">{t('study-held', { name: study.editor.name, since: when(study.editor.since) })}</span>
				{/if}
			</p>
		{/if}
		{#if asking}
			<dialog
				bind:this={askingDialog}
				onclose={() => (asking = null)}
				aria-labelledby="end-question"
				class="m-auto max-w-md rounded-lg border border-line bg-white p-4 backdrop:bg-black/30"
			>
				<p id="end-question">{asking.question}</p>
				<div class="mt-4 flex justify-end gap-2">
					<button
						type="button"
						onclick={() => askingDialog?.close()}
						class="button px-3 py-1"
					>
						{t('study-end-cancel')}
					</button>
					<button
						type="button"
						onclick={endConfirmed}
						class="button px-3 py-1"
					>
						{t('study-end-confirm')}
					</button>
				</div>
			</dialog>
		{/if}
		{#if edit.newer}
			<!-- E03-REQ-66 — the values shown stay until the reader asks. -->
			<p class="mt-4 flex flex-wrap items-center gap-2 rounded-lg border border-line bg-surface px-4 py-2">
				{t('study-newer', { name: edit.newer })}
				<button
					type="button"
					onclick={showNewer}
					class="button px-3 py-1"
				>
					{t('study-show-them')}
				</button>
			</p>
		{/if}
	</div>

	{#if study.new_data}
		<!-- E04-REQ-67, 72 — above the bar: new data wait, the judgments are unchanged; the lock
		     holder applies or declines each line. -->
		<NewData
			data={study.new_data}
			{kindName}
			{editing}
			suspended={study.open_splits.some((s) => s.state !== 'announced')}
			decide={decideLine}
			bind:open={reviewOpen}
		/>
	{:else if study.review.unfinished}
		<!-- E04-REQ-76, 77 — every line handled: each judgment marked below awaits "Confirm" or
		     "Change", and the verdict stays on the earlier figures until then. -->
		<p
			id="review-band"
			tabindex="-1"
			class="mt-4 rounded-lg border border-primary bg-white px-4 py-2"
			data-review-band
		>
			{t('review-band')}
		</p>
	{/if}
	<p class="sr-only" aria-live="polite">{reviewSaid}</p>

	<!-- E03-REQ-77 — the verdict bar stays in view at the top of the study, with the tools of the
	     lock holder below it. -->
	<div
		class="sticky top-0 z-10 mt-4 flex flex-col gap-2 bg-surface pb-1"
		bind:offsetHeight={stickyHeight}
		data-sticky
	>
		<div id="study-verdict" tabindex="-1">
			<VerdictBar study={shown ?? study} confirm={changes && !preview ? confirmReread : undefined} />
		</div>
		<!-- E04-REQ-29 — beside the verdict that it hatches, on a phone too. -->
		<div class="splits rounded-lg border-2 border-ink bg-white px-4 py-2">
			<WaitingSplits
				splits={study.open_splits}
				owner={study.id}
				archived={!!study.archived}
				read={readSplits}
				attempt={(work) => edit.attempt(work)}
				review={openReview}
			/>
		</div>
		{#if concerns.length > 0}
			<!-- E03-REQ-109, 112 — each concern stands beside the verdict until it is withdrawn; it
			     never blocks the validation. -->
			<section
				aria-label={t('notes-concerns')}
				class="rounded-lg border-2 border-ink bg-white px-4 py-2 text-sm"
				data-concerns
			>
				<ul class="flex flex-col gap-1">
					{#each concerns as concern (concern.id)}
						<!-- The whole concern wraps, on a phone too (UX review, item 5). -->
						<li class="break-words">
							<a class="underline underline-offset-4" href="#note-{concern.id}"
								>{t('notes-concern-of', { name: concern.author, date: shortMoment(concern.at) })}</a
							>
							{concern.text}
						</li>
					{/each}
				</ul>
			</section>
		{/if}
	{#if editing}
		<!-- The tools of the lock holder, and the status line of the entries (E03-REQ-37). -->
		<div class="rounded-lg border border-line bg-white px-4 py-2 text-sm max-sm:hidden">
			<div class="flex flex-wrap items-center gap-2">
				<button
					type="button"
					onclick={() => nextUnchecked()}
					aria-keyshortcuts="n"
					class="button px-3 py-1"
				>
					{t('study-next-unchecked')}
				</button>
				<button
					type="button"
					onclick={undoLast}
					class="button px-3 py-1"
				>
					{t('study-undo')}
				</button>
				<button
					type="button"
					onclick={finishEditing}
					class="button px-3 py-1"
				>
					{t('study-finish')}
				</button>
				<p role="status" class="ml-auto flex items-center gap-2">
					{#if edit.status?.kind === 'saving'}
						<span>{t('study-saving')}</span>
					{:else if edit.status?.kind === 'saved'}
						<span>{t('study-saved-at', { time: shortTime(edit.status.at) })}</span>
					{:else if edit.status?.kind === 'failed'}
						<span class="text-error">{t('study-not-saved')} — {edit.status.refusal.text()}</span>
						{#if edit.status.retry}
							<button
								type="button"
								onclick={edit.status.retry}
								class="button min-h-6 px-2 max-sm:min-h-8"
							>
								{t('study-retry')}
							</button>
						{/if}
					{/if}
					{#if allChecked}
						<span>{t('study-all-checked')}</span>
					{/if}
				</p>
			</div>
			<p class="mt-1 text-muted">{t('study-editing-hint')}</p>
			<!-- E03-REQ-91, 92 — what blocks the validation, each item leading to its place;
			     "Validate" waits until the list is empty. A visible title with the count, one item a
			     line, and a disabled "Validate" in grey outline with readable text (UX review
			     2026-12-18, item 2). -->
			<div class="mt-2 flex flex-wrap items-start gap-x-4 gap-y-2 border-t border-line pt-2">
				<Button
					filled
					class="px-3 py-1"
					label={t('validation-validate')}
					reason={blockers.length > 0 ? t('button-reason-blockers') : null}
					describedby="validation-blockers"
					onclick={validateStudy}
				/>
				<div id="validation-blockers">
					{#if blockers.length === 0}
						<p>{t('validation-nothing-blocks')}</p>
					{:else}
						<p id="validation-blockers-title" class="font-semibold">
							{t('validation-blockers-title', { count: blockers.length })}
						</p>
						<ul class="mt-1 flex flex-col gap-1" aria-labelledby="validation-blockers-title">
							{#each blockers as item (item.key)}
								<li class="flex items-center gap-1">
									{#if ['already_validated', 'not_full', 'waiting_split'].includes(item.place.kind)}
										<!-- No place to go: the state, said in text; a waiting split is rejected in
										     the band just above. -->
										<span>{item.text}</span>
									{:else}
										<button
											type="button"
											id="blocker-{item.key.replaceAll(':', '-')}"
											class="text-primary underline underline-offset-4"
											aria-expanded={item.place.kind === 'suspicious' ? checking : undefined}
											aria-controls={item.place.kind === 'suspicious' && checking ? 'check-panel' : undefined}
											onclick={() => goTo(item.place)}>{item.text}</button
										>
									{/if}
									{#if item.place.kind === 'stale_price' || item.place.kind === 'missing_price'}
										<Button
											class="min-h-6 px-2 max-sm:min-h-8"
											label={t('study-refresh-price')}
											working={refreshing && refreshFrom === 'blockers'}
											workingLabel={t('button-updating')}
											reason={refreshing && refreshFrom !== 'blockers'
												? t('button-reason-updating')
												: null}
											onclick={() => refresh('blockers')}
										/>
										{@render refreshRefused('blockers')}
									{/if}
								</li>
							{/each}
						</ul>
					{/if}
				</div>
			</div>
		</div>
	{/if}
	</div>
	{#if checking}
		<CheckPanel
			{study}
			{editing}
			busy={edit.status?.kind === 'saving'}
			exact={checkExact}
			correct={checkCorrect}
			close={closeCheck}
		/>
	{/if}
	{#if tip}
		<!-- Read by a screen reader as the description of its cell. -->
		<div class="typed-tip" style="left: {tip.x}px; top: {tip.y}px" aria-hidden="true" data-typed-tip>
			{tip.text}
		</div>
	{/if}
	<p id="verdict-announced" class="sr-only" aria-live="polite">{announced}</p>
	<div class="max-sm:hidden">
		<Comparison study={shown ?? study} />
	</div>

	<!-- E04-REQ-76 — while a review of new data is unfinished, each judgment that the verdict uses
	     says whether it awaits "Confirm" or "Change", in text; the lock holder has both buttons
	     once no line waits (tools for a wide screen, as every other one). -->
	{#snippet reviewRow(field: server.ReviewJudgment, hasValue: boolean)}
		{#if study?.review.unfinished && !study.new_data && (study.review.awaiting.includes(field) || study.review.done.includes(field))}
			{@const awaits = study.review.awaiting.includes(field)}
			<dd
				class="col-span-3 -mt-1 flex flex-wrap items-center gap-x-3 gap-y-1 text-sm max-sm:col-span-2 max-sm:mt-0"
				data-review={awaits ? 'awaits' : 'done'}
			>
				<span class="rounded border border-field px-1" class:font-semibold={awaits}
					>{awaits ? t('review-awaits') : t('review-done')}</span
				>
				{#if awaits && editing && !study.new_data}
					{#if hasValue}
						<button
							type="button"
							class="button min-h-6 px-2 max-sm:hidden"
							data-confirm
							aria-label={t('review-confirm-of', { judgment: judgmentName(field) })}
							onclick={() => confirmReview(field)}>{t('review-confirm')}</button
						>
					{/if}
					<button
						type="button"
						class="button min-h-6 px-2 max-sm:hidden"
						data-change
						aria-label={t('review-change-of', { judgment: judgmentName(field) })}
						onclick={() => changeReview(field)}>{t('review-change')}</button
					>
				{/if}
			</dd>
		{/if}
	{/snippet}

	<!-- E03-REQ-153 — beside a judgment, the values the NAIC form uses for it, from the server. -->
	{#snippet refs(field: server.JudgmentField)}
		{@const lines = references(field)}
		{#if lines.length > 0}
			<dd class="col-span-3 -mt-1 text-sm text-muted max-sm:col-span-2 lg:col-span-2" data-ref={field}>
				<ul aria-label={t('ref-title')} class="flex flex-col gap-0.5">
					{#each lines as line (line)}<li>{line}</li>{/each}
				</ul>
			</dd>
		{/if}
	{/snippet}

	<!-- E03-REQ-45 to 51 — the judgments of the study, typed by the lock holder. -->
	<!-- Story 3.11 (E03-REQ-154, 155) — the judgments and the values they need in one panel: at
	     desktop width a column beside the chart and the table that stays in view as the page
	     scrolls (sticky under the verdict bar, scrolling on its own when taller than the window);
	     below, in the flow above the sections; on a phone, the list to read. One panel rather than
	     a judgment in each section: one keyboard order, one place for « Before validating », the
	     review marks and the details, and nothing lost when a section is folded or hidden. -->
	<!-- Wider than the page's column when the window allows, so that the chart and the table keep
	     their room beside the panel. -->
	<div
		class="mt-6 flex flex-col gap-6 lg:mx-[min(0px,calc(50%_-_min(44rem,50vw_-_2.5rem)))] lg:grid lg:grid-cols-[minmax(0,1fr)_23rem] lg:items-start"
		data-study-body
	>
	<section
		class="rounded-lg border border-line bg-white px-4 py-3 lg:sticky lg:col-start-2 lg:row-start-1 lg:top-[calc(var(--sticky-height,0px)_+_0.5rem)] lg:max-h-[calc(100vh_-_var(--sticky-height,0px)_-_1rem)] lg:overflow-y-auto"
		aria-labelledby="judgments-title"
		data-judgments
	>
		<h2 id="judgments-title" class="text-lg font-semibold">{t('study-judgments')}</h2>
		<p class="text-sm text-muted">{t('study-judgments-rule')}</p>
		<!-- The decisions on agents' proposals are said here, near them; the sentence takes the
		     focus when nothing of the proposal is left to hold it. -->
		<p
			role="status"
			id="proposal-said"
			tabindex="-1"
			class="text-sm focus:outline-none"
			data-proposal-said>{proposalSaid}</p>
		<!-- E03-REQ-116 — on a narrow screen the judgments are for reading, even for the lock holder,
		     whose tools are hidden there: each value under its name, so a long one does not wrap word
		     by word; the fields are for a wide screen. -->
		<dl
			class="mt-3 grid grid-cols-[auto_1fr_auto] items-center gap-x-4 gap-y-2 text-sm max-sm:grid-cols-[1fr_auto] max-sm:gap-y-0 lg:grid-cols-[1fr_auto] lg:gap-y-1"
		>
			{#each server.DECIMAL_JUDGMENTS as field (field)}
				{@const value = lineValue(field)}
				<dt class="max-sm:col-span-2 max-sm:mt-2 max-sm:text-muted lg:col-span-2 lg:mt-2 lg:font-medium">
					{#if fieldsShown}
						<label for="j-{field}">{judgmentName(field)}</label>
					{:else}
						{judgmentName(field)}
					{/if}<Help label={judgmentName(field)} key={judgmentHelp(field)} />
				</dt>
				<dd>
					{#if fieldsShown}
						<Entry
							id="j-{field}"
							value={editable(value, decimal)}
							readonly={!editing}
							confirm={(text) => confirmJudgment(field, text)}
							class="w-32 rounded border border-field px-2 py-1 text-right read-only:bg-surface max-sm:hidden"
						/>
						<span class="sm:hidden" data-judgment={field}>{value == null ? none() : amount(value)}</span>
					{:else}
						{value == null ? none() : amount(value)}
					{/if}
				</dd>
				<dd>
					<button
						type="button"
						class="button min-h-6 px-2 max-sm:min-h-8"
						aria-label={t('study-j-details-of', { judgment: judgmentName(field) })}
						onclick={() => showDetails(field)}>{t('study-j-details')}</button
					>
				</dd>
				{@render refs(field)}
				{@render reviewRow(field, value != null)}
				<!-- E07-REQ-70 — what agents propose for this judgment, under it. -->
				<JudgmentProposals
					name={judgmentName(field)}
					proposals={proposalsOf(field)}
					now={study?.judgment.values[field] ?? null}
					show={(v, c) => valueText(field, v, c)}
					{editing}
					heldBy={study?.editor && !study.editor.you ? study.editor.name : null}
					mayDecide={changes}
					working={proposing}
					onaccept={acceptAgentValue}
					onreject={rejectAgentValue}
				/>
				{#if f && (field === 'projected_sales_growth_pct' || field === 'projected_eps_growth_pct')}
					<!-- E03-REQ-68 to 76 — while the growth is not judged, the line's growth is proposed
					     beside it, with its warnings in text, never blocking; without a line, the reason.
					     The proposal is never a judgment until the lock holder accepts or types one. -->
					{@const earnings = field === 'projected_eps_growth_pct'}
					{@const proposal = earnings ? f.s1.eps_proposal : f.s1.sales_proposal}
					{@const line = earnings ? f.s1.eps_line : f.s1.sales_line}
					{@const gap = earnings ? f.s1.eps_gap : null}
					{@const reason = value == null && !proposal && !('growth' in line)}
					{#if (value == null && proposal) || reason || gap != null}
						<dd class="col-span-3 -mt-1 flex flex-wrap max-sm:col-span-2 lg:col-span-2 max-sm:mt-0 items-center gap-x-3 gap-y-1 text-sm">
							{#if value == null && proposal}
								<span class="underline decoration-dotted underline-offset-4">{proposalText(proposal)}</span>
								{#if editing}
									<button
										type="button"
										class="button min-h-6 px-2 max-sm:min-h-8 max-sm:hidden"
										aria-label={t('study-accept-of', { judgment: judgmentName(field) })}
										onclick={() => acceptProposal(field)}>{t('study-accept')}</button
									>
								{/if}
								{#each warningTexts(proposal) as warning (warning)}
									<span class="rounded border border-field px-1">{warning}</span>
								{/each}
							{:else if reason}
								<span>{lineText(line)}</span>
							{/if}
							{#if gap != null}
								<span>{gapText(gap)}</span>
							{/if}
						</dd>
					{/if}
				{/if}
			{/each}
			<dt class="max-sm:col-span-2 max-sm:mt-2 max-sm:text-muted lg:col-span-2 lg:mt-2 lg:font-medium">
				{judgmentName('forecast_low_option')}<Help
					label={judgmentName('forecast_low_option')}
					key={judgmentHelp('forecast_low_option')}
				/>
			</dt>
			<dd>
				{#if editing}
					<span class="sm:hidden" data-judgment="forecast_low_option"
						>{optionName(study.judgment.option)}</span
					>
					<fieldset onfocusout={optionLeave} class="max-sm:hidden">
						<legend class="sr-only">{judgmentName('forecast_low_option')}</legend>
						{#each ['a', 'b', 'c', 'd'] as const as letter (letter)}
							<label class="flex min-h-6 items-center gap-2">
								<input
									class="size-4"
									type="radio"
									name="forecast-low-option"
									value={letter}
									checked={study.judgment.option === letter}
									onchange={optionChange}
									onkeydown={optionKey}
								/>
								{optionName(letter)}
							</label>
						{/each}
					</fieldset>
				{:else}
					{optionName(study.judgment.option)}
				{/if}
			</dd>
			<dd>
				<button
					type="button"
					class="button min-h-6 px-2 max-sm:min-h-8"
					aria-label={t('study-j-details-of', { judgment: judgmentName('forecast_low_option') })}
					onclick={() => showDetails('forecast_low_option')}>{t('study-j-details')}</button
				>
			</dd>
			{@render refs('forecast_low_option')}
			{@render reviewRow('forecast_low_option', true)}
			<dt class="max-sm:col-span-2 max-sm:mt-2 max-sm:text-muted lg:col-span-2 lg:mt-2 lg:font-medium">
				{#if editing}
					<label for="j-projection-start">{judgmentName('projection_start')}</label>
				{:else}
					{judgmentName('projection_start')}
				{/if}<Help
					label={judgmentName('projection_start')}
					key={judgmentHelp('projection_start')}
				/>
			</dt>
			<dd data-judgment="projection_start">
				{#if editing}
					<select
						id="j-projection-start"
						class="field min-h-6"
						value={study.judgment.projection_start}
						onchange={chooseStart}
					>
						{#each ['trailing_twelve_months', 'latest_fiscal_year', 'trend_line'] as const as start (start)}
							<option value={start}>{startName(start)}</option>
						{/each}
					</select>
				{:else}
					{startName(study.judgment.projection_start)}
				{/if}
				{#if f}
					<span class="block text-muted" data-start="eps"
						>{t('study-start-eps-is', { text: startText(f.s1.eps_start) })}</span
					>
					<span class="block text-muted" data-start="sales"
						>{t('study-start-sales-is', { text: startText(f.s1.sales_start) })}</span
					>
				{/if}
			</dd>
			<dd>
				<button
					type="button"
					class="button min-h-6 px-2 max-sm:min-h-8"
					aria-label={t('study-j-details-of', { judgment: judgmentName('projection_start') })}
					onclick={() => showDetails('projection_start')}>{t('study-j-details')}</button
				>
			</dd>
			{@render reviewRow('projection_start', true)}
			<dt class="max-sm:col-span-2 max-sm:mt-2 max-sm:text-muted lg:col-span-2 lg:mt-2 lg:font-medium">
				{judgmentName('excluded_years')}<Help
					label={judgmentName('excluded_years')}
					key={judgmentHelp('excluded_years')}
				/>
			</dt>
			<dd>
				{#if editing && study.years.length > 0}
					<span class="sm:hidden" data-judgment="excluded_years"
						>{study.judgment.excluded_years.length === 0
							? t('study-j-excluded-none')
							: study.judgment.excluded_years.join(', ')}</span
					>
					<fieldset class="flex flex-wrap gap-x-4 max-sm:hidden" data-excluded-years>
						<legend class="sr-only">{judgmentName('excluded_years')}</legend>
						{#each study.years as year (year.year)}
							<label class="flex min-h-6 items-center gap-2">
								<input
									class="size-4"
									type="checkbox"
									checked={study.judgment.excluded_years.includes(year.year)}
									onchange={(e) =>
										save({ kind: 'excluded', year: year.year, excluded: e.currentTarget.checked })}
								/>
								{t('study-j-exclude-year', { year: String(year.year) })}
							</label>
						{/each}
					</fieldset>
				{:else if study.judgment.excluded_years.length === 0}
					{t('study-j-excluded-none')}
				{:else}
					{study.judgment.excluded_years.join(', ')}
				{/if}
			</dd>
			<dd>
				<button
					type="button"
					class="button min-h-6 px-2 max-sm:min-h-8"
					aria-label={t('study-j-details-of', { judgment: judgmentName('excluded_years') })}
					onclick={() => showDetails('excluded_years')}>{t('study-j-details')}</button
				>
			</dd>
			{@render reviewRow('excluded_years', true)}
			<dt class="max-sm:col-span-2 max-sm:mt-2 max-sm:text-muted lg:col-span-2 lg:mt-2 lg:font-medium">
				{#if fieldsShown}
					<label for="j-rationale">{judgmentName('rationale')}</label>
				{:else}
					{judgmentName('rationale')}
				{/if}<Help label={judgmentName('rationale')} key={judgmentHelp('rationale')} />
			</dt>
			<dd>
				{#if fieldsShown}
					<Entry
						id="j-rationale"
						multiline
						value={study.judgment.rationale ?? ''}
						readonly={!editing}
						confirm={(text) => save({ kind: 'rationale', text })}
						class="h-24 w-full rounded border border-field px-2 py-1 read-only:bg-surface max-sm:hidden"
					/>
					<p class="whitespace-pre-line sm:hidden" data-judgment="rationale">{study.judgment.rationale ?? none()}</p>
				{:else}
					<p class="whitespace-pre-line">{study.judgment.rationale ?? none()}</p>
				{/if}
			</dd>
			<dd>
				<button
					type="button"
					class="button min-h-6 px-2 max-sm:min-h-8"
					aria-label={t('study-j-details-of', { judgment: judgmentName('rationale') })}
					onclick={() => showDetails('rationale')}>{t('study-j-details')}</button
				>
			</dd>
		</dl>
		<div aria-live="polite">
			{#if details}
				<section
					class="mt-3 rounded border border-field bg-surface px-3 py-2 text-sm"
					aria-labelledby="judgment-details-title"
				>
					<div class="flex items-start justify-between gap-4">
						<h3 id="judgment-details-title" class="font-semibold">
							{t('study-j-details-of', { judgment: judgmentName(details.field) })}
						</h3>
						<button
							type="button"
							class="button min-h-6 px-2 max-sm:min-h-8"
							onclick={() => (details = null)}>{t('study-details-close')}</button
						>
					</div>
					{#if details.read.basis}
						{@const basis = details.read.basis}
						<dl class="mt-2 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1">
							<dt class="text-muted">{t('study-j-set-by')}</dt>
							<dd>{basis.author}</dd>
							<dt class="text-muted">{t('study-j-set-at')}</dt>
							<dd>{shortMoment(basis.at)}</dd>
							<dt class="text-muted">{t('study-j-method')}</dt>
							<dd>{basis.method_version}</dd>
							<dt class="text-muted">{t('study-j-facts')}</dt>
							<dd>
								{#if details.read.facts.length === 0}
									{t('study-j-no-facts')}
								{:else}
									<ul class="columns-1 sm:columns-2">
										{#each details.read.facts as fact (`${fact.kind}-${fact.period}-${fact.revision}`)}
											<li>
												{t('study-j-fact', {
													figure: figureName(fact.kind),
													period: fact.period,
													value: amount(fact.value),
													currency: fact.currency,
													revision: fact.revision
												})}
											</li>
										{/each}
									</ul>
								{/if}
							</dd>
						</dl>
					{:else}
						<p class="mt-2">{t('study-j-not-set')}</p>
					{/if}
				</section>
			{/if}
		</div>
	</section>

	<div class="flex min-w-0 flex-col gap-6 lg:col-start-1 lg:row-start-1">
	{#if !f}
		<p class="text-sm max-sm:hidden">{t('study-figures-unavailable')}</p>
	{:else if f.low_confidence}
		<p class="text-sm max-sm:hidden">{t('study-low-confidence')}</p>
	{/if}

	{#each sections as section (section.number)}
		{@const isFolded = folded.includes(section.number)}
		<!-- E03-REQ-116 — sections 1 to 5, their grid and their charts: not on a narrow screen. -->
		<section
			class="rounded-lg border border-line bg-white max-sm:hidden"
			aria-labelledby="s{section.number}-title"
		>
			<h2 id="s{section.number}-title" class="text-lg font-semibold">
				<button
					type="button"
					class="flex w-full items-center gap-2 px-4 py-3 text-left"
					aria-expanded={!isFolded}
					aria-controls="s{section.number}-body"
					onclick={() => toggle(section.number)}
				>
					<span aria-hidden="true" class="w-4 text-muted">{isFolded ? '▸' : '▾'}</span>
					{section.number}. {section.title}
				</button>
			</h2>
			<!-- The element that the title controls stays, folded or not. -->
			<div id="s{section.number}-body">
			<!-- E03-REQ-163 — each section, folded or not, speaks each abbreviation's full form once. -->
			{#if isFolded}
				<TermsScope
					><p class="px-4 pb-3 text-sm text-muted"><Terms text={summary(section.number)} /></p></TermsScope
				>
			{:else}
				<TermsScope>
				<div class="overflow-x-auto px-4 pb-4 text-sm">
					{#if section.number === 1}
						{#if f}
							<dl class="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1">
								<dt>{t('study-s1-historical-sales')}</dt>
								<dd>{pct(f.s1.sales_growth)} · {lineText(f.s1.sales_line)}</dd>
								<dt>{t('study-s1-projected-sales')}</dt>
								<dd>{pct(f.s1.projected_sales_growth)}</dd>
								<dt>{t('study-s1-historical-eps')}</dt>
								<dd>{pct(f.s1.eps_growth)} · {lineText(f.s1.eps_line)}</dd>
								<dt>{t('study-s1-projected-eps')}</dt>
								<dd>{pct(f.s1.projected_eps_growth)}</dd>
							</dl>
						{/if}
						{#if shown?.chart && study.chart}
							<GrowthChart
								chart={shown.chart}
								frame={study.chart}
								values={{
									projected_sales_growth_pct: lineValue('projected_sales_growth_pct'),
									projected_eps_growth_pct: lineValue('projected_eps_growth_pct')
								}}
								{editing}
								{axes}
								onaxes={chooseAxes}
								names={{
									projected_sales_growth_pct: judgmentName('projected_sales_growth_pct'),
									projected_eps_growth_pct: judgmentName('projected_eps_growth_pct')
								}}
								onmove={moveLine}
								onsettle={settleLine}
								onabandon={abandonLine}
							/>
							{@render lineFields(['projected_sales_growth_pct', 'projected_eps_growth_pct'])}
						{/if}
						<h3 class="mt-4 font-semibold">{t('study-facts')}</h3>
						{#if rows.length === 0}
							<p class="mt-2">{t('study-no-facts')}</p>
						{/if}
						{#if editing}
							<div class="mt-2 flex items-end gap-2">
								<!-- E03-REQ-161 — the "?" stands beside the label, outside it: a button inside a
								     label would take its name. -->
								<div class="flex flex-col">
									<span
										><label for="add-year">{t('study-add-year-label')}</label><Help
											label={t('study-add-year-label')}
											key="help-add-year"
										/></span
									>
									<input
										id="add-year"
										type="text"
										inputmode="numeric"
										bind:value={newYear}
										class="w-24 rounded border border-field px-2 py-1"
									/>
								</div>
								<Button
									class="px-3 py-1"
									label={t('study-add-year')}
									reason={yearTooEarly ? t('error-outside-window') : null}
									onclick={addYear}
								/>
							</div>
						{/if}
						{#if rows.length > 0}
							<p class="mt-1 text-muted">
								{t('study-facts-hint', { mark: t('study-mark-provider') })}
							</p>
							<!-- A trusted figure has no mark; a suspicious one « ! », a typed one « ✎ »: never
							     by colour alone, and not "?", which means "to review" (story 3.10). -->
							<p class="mt-1 text-muted">{t('study-facts-suspicious')}</p>
							<p class="mt-1 text-muted">{t('study-facts-typed')}</p>
							<table class="mt-2 w-full border-collapse">
								<thead class="border-b border-line">
									<tr>
										<th scope="col" class="px-2 py-1 text-left font-medium">{t('study-year')}</th>
										{#each server.YEARLY_KINDS as kind (kind)}
											<!-- Named by its name only: the "?" stays out of each cell's
											     header (review of PR #338). -->
											<th scope="col" class={th} aria-labelledby="column-{kind}"
												><span id="column-{kind}">{kindName(kind)}</span><Help
													label={kindName(kind)}
													key={figureHelp(kind)}
												/></th
											>
										{/each}
									</tr>
								</thead>
								<tbody class="divide-y divide-line">
									{#each rows as year (year.year)}
										<tr>
											<th scope="row" class="px-2 py-1 text-left font-medium">{year.year}</th>
											{#each server.YEARLY_KINDS as kind (kind)}
												{@const cell = year.cells[kind]}
												<td class="relative px-1 py-0.5">
													{#if typing?.year === year.year && typing?.kind === kind}
														<Entry
															id="typing-{year.year}-{kind}"
															value={editable(cell?.exact ?? null, decimal)}
															initial={typing.initial}
															readonly={!editing}
															autofocus
															label={t('study-details-title', {
																figure: kindName(kind),
																year: String(year.year)
															})}
															confirm={(text, how) => confirmFigure(year.year, kind, text, how)}
															onescape={() => closeTyping('escape')}
															onsame={(how) => closeTyping(how)}
															class="w-full min-w-20 rounded border border-primary px-1 py-0.5 text-right"
														/>
													{:else if cell}
														<button
															type="button"
															id="cell-{year.year}-{kind}"
															class="{cellClass} {pendingCheck(year.year, kind) ? 'suspicious' : ''}"
															aria-describedby={cell.source === 'typed' ? `typed-${year.year}-${kind}` : undefined}
															aria-pressed={opened?.year === year.year && opened?.kind === kind}
															onclick={() => (opened = { year: year.year, kind })}
															onfocus={(e) => {
																showTip(e, cell);
																if (editing) opened = { year: year.year, kind };
															}}
															onblur={() => (tip = null)}
															onmouseenter={(e) => showTip(e, cell)}
															onmouseleave={() => (tip = null)}
															ondblclick={() => editing && startTyping(year.year, kind, cell)}
															onkeydown={(e) => {
																if (e.key === 'Escape' && tip) {
																	e.stopPropagation();
																	tip = null;
																	return;
																}
																cellKey(e, year.year, kind, cell);
															}}
														>
															{#if pendingCheck(year.year, kind)}<span
																	aria-hidden="true"
																	class="mr-0.5 font-bold text-error"
																	data-suspicious-mark>!</span
																>{/if}{#if cell.source === 'typed'}<span
																	aria-hidden="true"
																	class="mr-0.5"
																	data-typed-mark>✎</span
																>{/if}{amount(cell.value)}<sup aria-hidden="true" class="ml-0.5 text-[0.6rem] text-muted"
																>{cell.source === 'typed'
																	? t('study-mark-typed')
																	: cell.source === 'rescaled'
																		? t('study-mark-rescaled')
																		: t('study-mark-provider')}</sup
															>{#if cell.tag}<span
																	aria-hidden="true"
																	class="ml-0.5 font-semibold {cell.tag === 'validated'
																		? 'text-ink'
																		: 'text-muted'}">{cell.tag === 'validated' ? '✓' : '?'}</span
																>{/if}
															<span class="sr-only"
																>{cell.tag
																	? t('study-cell-label-tagged', {
																			figure: kindName(kind),
																			year: String(year.year),
																			source: sourceName(cell),
																			tag: tagName(cell.tag)
																		})
																	: t('study-cell-label', {
																			figure: kindName(kind),
																			year: String(year.year),
																			source: sourceName(cell)
																		})}</span
															>{#if pendingCheck(year.year, kind) && cell.suspicious}<!-- The « ! » said in words. --><span
																	class="sr-only"
																	data-suspicious-word
																	>{' '}{t('study-cell-suspicious', {
																		reason: suspiciousText(kind, year.year, cell.suspicious)
																	})}</span
																>{/if}
														</button>
														{#if cell.source === 'typed'}<!-- E03-REQ-138 — who typed it, when, and what it
														     replaces: the description of the cell; the tooltip below shows it. --><span
																id="typed-{year.year}-{kind}"
																class="sr-only"
																>{t('study-cell-typed')}. {typedTip(cell)}</span
															>{/if}
													{:else if editing}
														<button
															type="button"
															id="cell-{year.year}-{kind}"
															class="{cellClass} text-muted italic"
															ondblclick={() => (typing = { year: year.year, kind })}
															onkeydown={(e) => cellKey(e, year.year, kind, null)}
														>
															{#if pendingCheck(year.year, kind)}<span
																	aria-hidden="true"
																	class="mr-0.5 font-bold text-error not-italic"
																	data-suspicious-mark>!</span
																>{/if}{t('study-missing')}<span class="sr-only"
																>{t('study-cell-label-missing', {
																	figure: kindName(kind),
																	year: String(year.year)
																})}{#if missingReason(year.year, kind)}{' '}{t('study-cell-suspicious', {
																		reason: missingReason(year.year, kind) ?? ''
																	})}{/if}</span
															>
														</button>
													{:else}
														<span class="block text-right text-muted italic">{t('study-missing')}</span>
													{/if}
												</td>
											{/each}
										</tr>
									{/each}
								</tbody>
							</table>
							<!-- While editing, the details follow the focused cell: they are not read out each time. -->
							<div aria-live={editing ? 'off' : 'polite'}>
								{#if opened && openedCell}
									<section
										class="mt-3 rounded border border-field bg-surface px-3 py-2"
										aria-labelledby="details-title"
									>
										<div class="flex items-start justify-between gap-4">
											<h4 id="details-title" class="font-semibold">
												{t('study-details-title', {
													figure: kindName(opened.kind),
													year: String(opened.year)
												})}
											</h4>
											<button
												type="button"
												class="button min-h-6 px-2 text-sm max-sm:min-h-8"
												onclick={() => (opened = null)}>{t('study-details-close')}</button
											>
										</div>
										<dl class="mt-2 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1">
											<dt class="text-muted">{t('study-details-value')}</dt>
											<dd>{amount(openedCell.exact)} {openedCell.currency}</dd>
											<dt class="text-muted">{t('study-details-source')}</dt>
											<dd>{sourceName(openedCell)}</dd>
											<dt class="text-muted">{t('study-details-date')}</dt>
											<dd>{shortMoment(openedCell.at)}</dd>
											<dt class="text-muted">{t('study-details-author')}</dt>
											<dd>{openedCell.author ?? none()}</dd>
											{#if openedCell.source === 'typed'}
												<dt class="text-muted">{t('study-cell-typed')}</dt>
												<dd data-typed-details>{typedTip(openedCell)}</dd>
											{/if}
											{#if openedCell.suspicious && pendingCheck(opened.year, opened.kind)}
												<dt class="text-muted">{t('check-title')}</dt>
												<dd>{suspiciousText(opened.kind, opened.year, openedCell.suspicious)}</dd>
											{/if}
											<dt class="text-muted">{t('study-details-earlier')}</dt>
											<dd>
												{#if openedCell.earlier.length === 0}
													{t('study-details-no-earlier')}
												{:else}
													<ul>
														{#each openedCell.earlier as earlier (earlier.revision)}
															<li>
																{t('study-details-earlier-value', {
																	value: amount(earlier.value),
																	currency: earlier.currency,
																	date: shortMoment(earlier.at),
																	name: earlier.author ?? none()
																})}
															</li>
														{/each}
													</ul>
												{/if}
											</dd>
										</dl>
									</section>
								{/if}
							</div>
						{/if}
					{:else if !f}
						<p>{t('study-figures-unavailable')}</p>
					{:else if section.number === 2}
						<table class="w-full border-collapse">
							<thead class="border-b border-line">
								<tr>
									<th scope="col" class="px-2 py-1 text-left font-medium">{t('study-year')}</th>
									<th scope="col" class={th}>{t('study-s2-a')}</th>
									<th scope="col" class={th}>{t('study-s2-b')}</th>
								</tr>
							</thead>
							<tbody class="divide-y divide-line">
								{#each f.s2.rows as row (row.year)}
									<tr>
										<th scope="row" class="px-2 py-1 text-left font-medium">{row.year}</th>
										<td class={td}>{n(row.a)}</td>
										<td class={td}>{n(row.b)}</td>
									</tr>
								{/each}
								<tr>
									<th scope="row" class="px-2 py-1 text-left font-medium">
										{t('study-average')}
									</th>
									<td class={td}>
										{n(f.s2.avg_a)}
										<span class="block text-xs text-muted">{t('study-years', { years: f.s2.avg_a_years })}</span>
									</td>
									<td class={td}>
										{n(f.s2.avg_b)}
										<span class="block text-xs text-muted">{t('study-years', { years: f.s2.avg_b_years })}</span>
									</td>
								</tr>
								<tr>
									<th scope="row" class="px-2 py-1 text-left font-medium">{t('study-trend')}</th>
									<td class={td}>{trendText(f.s2.trend_a)}</td>
									<td class={td}>{trendText(f.s2.trend_b)}</td>
								</tr>
							</tbody>
						</table>
						<p class="mt-2 text-muted"><Terms text={t('study-s2-legend')} /></p>
					{:else if section.number === 3}
						<table class="w-full border-collapse">
							<thead class="border-b border-line">
								<tr>
									<th scope="col" class="px-2 py-1 text-left font-medium">{t('study-year')}</th>
									<th scope="col" class={th}><Terms text={t('study-s3-a')} speak={false} /></th>
									<th scope="col" class={th}><Terms text={t('study-s3-b')} speak={false} /></th>
									<th scope="col" class={th}><Terms text={t('study-s3-c')} speak={false} /></th>
									<th scope="col" class={th}><Terms text={t('study-s3-d')} speak={false} /></th>
									<th scope="col" class={th}><Terms text={t('study-s3-e')} speak={false} /></th>
									<th scope="col" class={th}><Terms text={t('study-s3-f')} speak={false} /></th>
									<th scope="col" class={th}><Terms text={t('study-s3-g')} speak={false} /></th>
									<th scope="col" class={th}><Terms text={t('study-s3-h')} speak={false} /></th>
								</tr>
							</thead>
							<tbody class="divide-y divide-line">
								{#each f.s3.rows as row (row.year)}
									<tr>
										<th scope="row" class="px-2 py-1 text-left font-medium">{row.year}</th>
										<td class={td}>{n(row.a)}</td>
										<td class={td}>{n(row.b)}</td>
										<td class={td}>{n(row.c)}</td>
										<td class={td}>{n(row.d)}</td>
										<td class={td}>{n(row.e)}</td>
										<td class={td}>{n(row.f)}</td>
										<td class={td}>{n(row.g)}</td>
										<td class={td}>{n(row.h)}</td>
									</tr>
								{/each}
								<tr>
									<th scope="row" class="px-2 py-1 text-left font-medium">{t('study-average')}</th>
									<td class={td}></td>
									<td class={td}></td>
									<td class={td}></td>
									<td class={td}>{n(f.s3.avg_d)}</td>
									<td class={td}>{n(f.s3.avg_e)}</td>
									<td class={td}></td>
									<td class={td}>{n(f.s3.avg_g)}</td>
									<td class={td}>{n(f.s3.avg_h)}</td>
								</tr>
							</tbody>
						</table>
						{#if study.figures}
							<PeChart
								s3={f.s3}
								frame={{
									s3: study.figures.s3,
									values: {
										judged_avg_high_pe: study.judgment.values.judged_avg_high_pe,
										judged_avg_low_pe: study.judgment.values.judged_avg_low_pe
									}
								}}
								values={{
									judged_avg_high_pe: lineValue('judged_avg_high_pe'),
									judged_avg_low_pe: lineValue('judged_avg_low_pe')
								}}
								{editing}
								names={{
									judged_avg_high_pe: judgmentName('judged_avg_high_pe'),
									judged_avg_low_pe: judgmentName('judged_avg_low_pe')
								}}
								onmove={moveLine}
								onsettle={settleLine}
								onabandon={abandonLine}
							/>
							{@render lineFields(['judged_avg_high_pe', 'judged_avg_low_pe'])}
						{/if}
						<dl class="mt-3 grid grid-cols-[auto_1fr] gap-x-4 gap-y-1">
							<dt><Terms text={t('study-s3-average-pe')} /></dt>
							<dd>{n(f.s3.avg_pe)}</dd>
							<dt><Terms text={t('study-s3-current-pe')} /></dt>
							<dd>{n(f.s3.current_pe)}</dd>
							<dt>{t('study-s3-relative-value')}</dt>
							<dd>{pct(f.s3.relative_value)}</dd>
						</dl>
					{:else if section.number === 4}
						<dl class="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1">
							<dt>{t('study-s4-a')}</dt>
							<dd>
								<Terms
									text={t('study-s4-a-value', {
										pe: n(f.s4.high_pe),
										eps: n(f.s4.high_eps),
										high: n(f.s4.forecast_high)
									})}
								/>
							</dd>
							<dt>{t('study-s4-b')}</dt>
							<dd>
								<ul>
									<li><Terms text={t('study-s4-b-a', { pe: n(f.s4.low_pe), eps: n(f.s4.low_eps), value: n(f.s4.candidates.a) })} />{f.s4.option === 'a' ? ` · ${t('study-s4-chosen')}` : ''}</li>
									<li><Terms text={t('study-s4-b-b', { value: n(f.s4.candidates.b) })} />{f.s4.option === 'b' ? ` · ${t('study-s4-chosen')}` : ''}</li>
									<li><Terms text={t('study-s4-b-c', { value: n(f.s4.candidates.c) })} />{f.s4.option === 'c' ? ` · ${t('study-s4-chosen')}` : ''}</li>
									<li><Terms text={t('study-s4-b-d', { value: n(f.s4.candidates.d) })} />{f.s4.option === 'd' ? ` · ${t('study-s4-chosen')}` : ''}</li>
								</ul>
							</dd>
							<dt>{t('study-s4-low')}</dt>
							<dd>{n(f.s4.forecast_low)}</dd>
							<dt>{t('study-s4-c')}</dt>
							<dd>
								{#if f.s4.zones}
									{t('study-s4-c-value', {
										low: amount(f.s4.zones.low),
										lower: amount(f.s4.zones.buy_top),
										upper: amount(f.s4.zones.hold_top),
										high: amount(f.s4.zones.high)
									})}
								{:else}
									{t('study-s4-c-none')}
								{/if}
							</dd>
							<dt>{t('study-s4-d')}</dt>
							<dd>{ratioText(f.s4.ratio)}</dd>
							<dt>{t('study-s4-e')}</dt>
							<dd>{pct(f.s4.target)}</dd>
							{#if shown?.verdict?.criteria}
								{@const criteria = shown.verdict.criteria}
								<!-- E03-REQ-103 — the four criteria, stated as facts. -->
								<dt>{t('criteria-title')}</dt>
								<dd>
									<ul>
										{#each CRITERIA as criterion (criterion)}
											<li>
												{t('criterion-of', {
													criterion: criterionName(criterion),
													value: criterionText(criteria[criterion])
												})}
											</li>
										{/each}
									</ul>
								</dd>
							{/if}
						</dl>
					{:else}
						<dl class="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1">
							<dt>{t('study-s5-present-yield')}</dt>
							<dd>{pct(f.s5.present_yield)}</dd>
							<dt>{t('study-s5-average-yield')}</dt>
							<!-- E01-REQ-17 — average payout ÷ judged average high P/E, with both figures. -->
							<dd>
								{pct(f.s5.avg_yield)} · <Terms
									text={t('study-s5-yield-basis', {
										payout: pct(f.s5.yield_payout),
										pe: n(f.s5.yield_high_pe)
									})}
								/>
							</dd>
							<dt>{t('study-s5-appreciation')}</dt>
							<dd>{pct(f.s5.appreciation)}</dd>
							<dt>{t('study-s5-annual-appreciation')}</dt>
							<dd>{pct(f.s5.annual_appreciation)}</dd>
							<dt>{t('study-s5-total-return')}</dt>
							<dd>{pct(f.s5.total_return)}</dd>
						</dl>
					{/if}
				</div>
				</TermsScope>
			{/if}
			</div>
		</section>
	{/each}

	<!-- E03-REQ-106 to 111 — the notes, read by every member, added by the studies level. -->
	<Notes
		study={study.id}
		notes={study.notes}
		write={changes}
		onnotes={(notes) => {
			if (study) study.notes = notes;
		}}
	/>

	<div class="max-sm:hidden">
		<History
			study={study.id}
			{editing}
			{decimal}
			{judgmentName}
			{startName}
			{figureName}
			{optionName}
			copy={copyValue}
			mark={`${study.version}:${study.notes.map((n) => `${n.id}${n.withdrawal ? '-' : ''}`).join()}`}
		/>
	</div>
	</div>
	</div>
{:else if !refusal}
	<p role="status" class="py-10 text-center text-muted">{t('loading')}</p>
{/if}
