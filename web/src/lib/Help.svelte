<!-- Story 3.11 (E03-REQ-156, 157) — the help of a field or a parameter: a "?" beside its label
     opens a bubble on hover, focus, click or touch. The bubble stays while the pointer is over it,
     Escape closes it without moving the focus (WCAG 1.4.13), and a click elsewhere closes one
     opened by a click. Its text is the description of the "?" at all times, so a screen reader
     reads it on focus; `aria-expanded` says whether it shows. Placed like the tooltip of a typed
     figure (story 3.10): fixed, outside any scrolling table, following its "?" as the page scrolls.
     Story 3.12 (E03-REQ-162) — the bubble ends with a "Glossary" link to the term it explains: Tab
     from the "?" reaches it, and the bubble stays open while the focus is inside it. The link is
     outside the tooltip's text, which stays the description of the "?". -->
<script lang="ts">
	import { glossaryHref, HELP_TERMS } from './glossary.ts';
	import { t } from './text.svelte.ts';

	type Props = {
		/** The name of the field, for the name of the "?". */
		label: string;
		/** The key of the help in the catalogue (`help-…`); it names the glossary term too. */
		key: string;
	};
	let { label, key }: Props = $props();

	const text = $derived(t(key));
	const term = $derived(HELP_TERMS[key]);

	const id = $props.id();
	let button = $state<HTMLButtonElement | null>(null);
	let open = $state(false);
	/** Opened by a click or a touch: it stays until Escape, another click or a click elsewhere. */
	let pinned = $state(false);
	let focused = false;
	let hovered = false;
	let place = $state({ x: 0, y: 0 });
	let leaving: ReturnType<typeof setTimeout> | undefined;
	let bubble = $state<HTMLElement | null>(null);
	/** The focus is given back to the "?" by Escape: it must not open the bubble again. */
	let givingBack = false;

	/** The focus went to the "?" or into the bubble. */
	const inside = (target: EventTarget | null) =>
		target instanceof Node && (button?.contains(target) || bubble?.contains(target));

	/** Below the "?", inside the window. */
	function follow() {
		if (!button) return;
		const r = button.getBoundingClientRect();
		const width = Math.min(288, window.innerWidth - 16);
		place = {
			x: Math.max(8, Math.min(r.left, window.innerWidth - width - 8)),
			y: r.bottom + 4
		};
	}

	function show() {
		clearTimeout(leaving);
		follow();
		open = true;
	}

	function close() {
		clearTimeout(leaving);
		open = false;
		pinned = false;
	}

	/** The pointer left the "?" or the bubble: it closes unless it comes back at once. */
	function leave() {
		hovered = false;
		clearTimeout(leaving);
		leaving = setTimeout(() => {
			if (!hovered && !focused && !pinned) open = false;
		}, 200);
	}

	/** Escape closes a bubble shown under the pointer too, wherever the focus is. Caught before it
	 * reaches the focused element, and stopped there: closing the help must not also close the
	 * check panel or give back the value of a field being typed. From the glossary link, the focus
	 * goes back to the "?", so that it is not lost with the bubble. */
	function anyKey(e: KeyboardEvent) {
		if (e.key !== 'Escape' || !open) return;
		e.stopPropagation();
		e.preventDefault();
		const fromBubble = bubble?.contains(document.activeElement) ?? false;
		close();
		if (fromBubble) {
			givingBack = true;
			button?.focus();
			givingBack = false;
		}
	}

	/** The focus left the "?" or the bubble: it closes unless the focus stays with them. */
	function focusLeft(e: FocusEvent) {
		if (inside(e.relatedTarget)) return;
		focused = false;
		if (!hovered && !pinned) open = false;
	}

	function elsewhere(e: PointerEvent) {
		if (!open || !pinned) return;
		const target = e.target as Node | null;
		if (inside(target)) return;
		close();
	}
</script>

<svelte:window
	onkeydowncapture={anyKey}
	onpointerdown={elsewhere}
	onscrollcapture={() => open && follow()}
	onresize={() => open && follow()}
/>

<button
	bind:this={button}
	type="button"
	class="help"
	aria-label={t('help-of', { label })}
	aria-expanded={open}
	aria-controls="{id}-bubble"
	aria-describedby="{id}-help"
	data-help
	onclick={() => {
		if (open && pinned) close();
		else {
			show();
			pinned = true;
		}
	}}
	onfocus={() => {
		focused = true;
		if (!givingBack) show();
	}}
	onblur={focusLeft}
	onmouseenter={() => {
		hovered = true;
		show();
	}}
	onmouseleave={leave}>?</button
><span
	bind:this={bubble}
	id="{id}-bubble"
	role="group"
	aria-label={t('help-of', { label })}
	class="help-bubble"
	hidden={!open}
	style="left: {place.x}px; top: {place.y}px"
	data-help-bubble
	onfocusout={focusLeft}
	onmouseenter={() => {
		hovered = true;
		clearTimeout(leaving);
	}}
	onmouseleave={leave}
	><span id="{id}-help" role="tooltip">{text}</span>
	<a href={glossaryHref(term)} class="help-glossary" data-glossary-link>{t('glossary-link')}</a></span
>

<style>
	.help {
		display: inline-flex;
		align-items: center;
		justify-content: center;
		width: 1.5rem;
		height: 1.5rem;
		margin-left: 0.25rem;
		border: 1px solid var(--color-field);
		border-radius: 9999px;
		font-size: 0.75rem;
		font-weight: 600;
		line-height: 1;
		color: var(--color-ink);
		background: white;
		vertical-align: middle;
		cursor: help;
	}
	/* A target of 32 px on a phone (UX review 2026-12-18). */
	@media (max-width: 39.99rem) {
		.help {
			width: 2rem;
			height: 2rem;
		}
	}
	.help:focus-visible {
		outline: 2px solid var(--color-primary);
		outline-offset: 1px;
	}
	.help-bubble {
		position: fixed;
		z-index: 40;
		max-width: min(18rem, calc(100vw - 1rem));
		padding: 0.5rem 0.75rem;
		border: 1px solid var(--color-field);
		border-radius: 0.375rem;
		background: white;
		color: var(--color-ink);
		font-size: 0.875rem;
		font-weight: 400;
		line-height: 1.35;
		text-align: left;
		white-space: normal;
		box-shadow: 0 2px 6px rgb(0 0 0 / 0.12);
	}
	.help-bubble[hidden] {
		display: none;
	}
	.help-glossary {
		display: block;
		width: fit-content;
		margin-top: 0.25rem;
		color: var(--color-primary);
		text-decoration: underline;
		text-underline-offset: 2px;
	}
	.help-glossary:focus-visible {
		outline: 2px solid var(--color-primary);
		outline-offset: 1px;
	}
</style>
