<!-- Story 3.13 (E03-REQ-180) — a small clock before the company name when the latest price of the
     security is stale (E04-REQ-50): never a row colour (owner, for colour-blind members). Its text
     is the name of its button for a screen reader, and a tooltip shows the same words on hover and
     on keyboard focus; Escape or a touch elsewhere closes it (WCAG 1.4.13). The tooltip is hidden
     from a screen reader, which would read the name twice. Placed like the help bubbles: fixed, outside the
     scrolling table. -->
<script lang="ts">
	let { text }: { text: string } = $props();

	let tip = $state<HTMLElement | null>(null);
	let icon = $state<HTMLButtonElement | null>(null);
	let open = $state(false);
	let place = $state({ x: 0, y: 0 });
	let focused = false;
	let leaving: ReturnType<typeof setTimeout> | undefined;

	/** Below the clock, inside the window. */
	function follow() {
		if (!icon) return;
		const r = icon.getBoundingClientRect();
		const width = Math.min(288, window.innerWidth - 16);
		place = { x: Math.max(8, Math.min(r.left, window.innerWidth - width - 8)), y: r.bottom + 4 };
	}

	function show() {
		clearTimeout(leaving);
		follow();
		open = true;
	}

	/** The pointer left the clock or its tooltip: it closes unless it comes back at once. */
	function leave() {
		clearTimeout(leaving);
		leaving = setTimeout(() => {
			if (!focused) open = false;
		}, 200);
	}

	/** Escape closes it wherever the focus is, as it may show under the pointer alone. */
	function anyKey(e: KeyboardEvent) {
		if (e.key !== 'Escape' || !open) return;
		e.stopPropagation();
		clearTimeout(leaving);
		open = false;
	}

	/** A touch does not always move the focus: one elsewhere closes it. */
	function elsewhere(e: PointerEvent) {
		const target = e.target as Node | null;
		if (open && !icon?.contains(target) && !tip?.contains(target)) open = false;
	}
</script>

<!-- The focus itself may scroll the page to the clock: the tooltip follows, it does not close. -->
<svelte:window
	onkeydowncapture={anyKey}
	onpointerdown={elsewhere}
	onscrollcapture={() => open && follow()}
	onresize={() => open && follow()}
/>

<button
	bind:this={icon}
	type="button"
	class="clock"
	aria-label={text}
	data-stale-clock
	onmouseenter={show}
	onmouseleave={leave}
	onfocus={() => {
		focused = true;
		show();
	}}
	onblur={() => {
		focused = false;
		open = false;
	}}
	onclick={show}
	><svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true" focusable="false">
		<circle cx="8" cy="8" r="6.5" fill="none" stroke="currentColor" stroke-width="1.5" />
		<path d="M8 4.5V8l2.5 1.5" fill="none" stroke="currentColor" stroke-width="1.5" />
	</svg></button
><span
	bind:this={tip}
	aria-hidden="true"
	class="tip"
	hidden={!open}
	style="left: {place.x}px; top: {place.y}px"
	onmouseenter={() => clearTimeout(leaving)}
	onmouseleave={leave}
	data-stale-tip>{text}</span
>

<style>
	.clock {
		display: inline-flex;
		/* A target of 24 px (WCAG 2.5.8), which does not make the line taller. */
		width: 1.5rem;
		height: 1.5rem;
		margin: -0.25rem 0.125rem -0.25rem -0.25rem;
		padding: 0;
		border: 0;
		background: none;
		align-items: center;
		justify-content: center;
		color: var(--color-ink);
		vertical-align: middle;
		cursor: help;
	}
	.clock:focus-visible {
		outline: 2px solid var(--color-primary);
		outline-offset: 1px;
		border-radius: 2px;
	}
	.tip {
		position: fixed;
		z-index: 40;
		max-width: min(18rem, calc(100vw - 1rem));
		padding: 0.375rem 0.625rem;
		border: 1px solid var(--color-field);
		border-radius: 0.375rem;
		background: white;
		color: var(--color-ink);
		font-size: 0.875rem;
		font-weight: 400;
		white-space: normal;
		box-shadow: 0 2px 6px rgb(0 0 0 / 0.12);
	}
	.tip[hidden] {
		display: none;
	}
</style>
