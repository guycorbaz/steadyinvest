<!-- Story 3.13 (E03-REQ-180) — a small clock before the company name when the latest price of the
     security is stale (E04-REQ-50): never a row colour (owner, for colour-blind members). Its text
     is the name of its button for a screen reader, and a tooltip shows the same words on hover and
     on keyboard focus; Escape closes it (WCAG 1.4.13). Placed like the help bubbles: fixed, outside the
     scrolling table. -->
<script lang="ts">
	let { text }: { text: string } = $props();

	const id = $props.id();
	let icon = $state<HTMLButtonElement | null>(null);
	let open = $state(false);
	let place = $state({ x: 0, y: 0 });

	function show() {
		if (!icon) return;
		const r = icon.getBoundingClientRect();
		const width = Math.min(288, window.innerWidth - 16);
		place = { x: Math.max(8, Math.min(r.left, window.innerWidth - width - 8)), y: r.bottom + 4 };
		open = true;
	}

	function key(e: KeyboardEvent) {
		if (e.key === 'Escape' && open) {
			e.stopPropagation();
			open = false;
		}
	}
</script>

<svelte:window onscrollcapture={() => (open = false)} />

<button
	bind:this={icon}
	type="button"
	class="clock"
	aria-label={text}
	aria-describedby="{id}-tip"
	data-stale-clock
	onmouseenter={show}
	onmouseleave={() => (open = false)}
	onfocus={show}
	onblur={() => (open = false)}
	onkeydown={key}
	onclick={() => (open ? (open = false) : show())}
	><svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true" focusable="false">
		<circle cx="8" cy="8" r="6.5" fill="none" stroke="currentColor" stroke-width="1.5" />
		<path d="M8 4.5V8l2.5 1.5" fill="none" stroke="currentColor" stroke-width="1.5" />
	</svg></button
><span
	id="{id}-tip"
	role="tooltip"
	class="tip"
	hidden={!open}
	style="left: {place.x}px; top: {place.y}px"
	data-stale-tip>{text}</span
>

<style>
	.clock {
		display: inline-flex;
		padding: 0;
		border: 0;
		background: none;
		align-items: center;
		margin-right: 0.25rem;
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
