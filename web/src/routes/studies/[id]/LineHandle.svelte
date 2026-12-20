<!-- E03-REQ-85, 88 — a judgment line that the lock holder drags with the mouse (or a finger) or
     moves with the arrow keys, one step for each key. Each move goes to the page, which previews
     it; the value is stored once the line is released, once the keys rest, or when the line loses
     the focus. Without the lock, the line is drawn and nothing more. -->
<script lang="ts">
	import { stepped } from '#lib/chart.ts';

	type Props = {
		/** The visible line, and a wider one that is easy to grab. */
		path: string;
		/** Where the handle sits. */
		x: number;
		y: number;
		/** The value the line shows, or where an unset line starts. */
		value: string;
		set: boolean;
		label: string;
		valueText: string;
		min: number;
		max: number;
		editing: boolean;
		/** The value at a vertical position of the chart, at the step of the line. */
		at: (y: number) => string;
		onmove: (value: string) => void;
		onsettle: (value: string) => void;
		/** The line went away while held or moved by keys, before its release: nothing is stored. */
		onabandon?: () => void;
		/** How the line looks: judged lines are solid or dashed, a proposed one dotted. */
		dash?: string;
		width?: number;
	};
	let {
		path,
		x,
		y,
		value,
		set,
		label,
		valueText,
		min,
		max,
		editing,
		at,
		onmove,
		onsettle,
		onabandon = () => {},
		dash,
		width = 2.5
	}: Props = $props();

	/** The last value moved to and not stored yet. */
	let pending: string | null = null;
	let dragging = $state(false);
	/** Screens, section 3 — no line dragging on a phone: the fields stay. */
	let wide = $state(true);
	$effect(() => {
		const query = window.matchMedia('(min-width: 40rem)');
		wide = query.matches;
		const changed = () => (wide = query.matches);
		query.addEventListener('change', changed);
		return () => query.removeEventListener('change', changed);
	});
	let timer: ReturnType<typeof setTimeout> | null = null;
	/** A line that goes away (the editing ended, a narrow window) stores nothing later, and lets
	 * the page know that it is no longer held. */
	function abandon() {
		if (timer) clearTimeout(timer);
		timer = null;
		const held = pending !== null || dragging;
		pending = null;
		dragging = false;
		if (held) onabandon();
	}
	$effect(() => {
		if (!(editing && wide)) abandon();
	});
	$effect(() => () => abandon());

	function move(next: string) {
		// The value it already shows is no move: a click with a little jitter on a proposed or
		// unset line stores nothing (AD-6, INV-1).
		if (next === pending || (pending === null && next === value)) return;
		pending = next;
		onmove(next);
	}

	function settle() {
		if (timer) clearTimeout(timer);
		timer = null;
		const last = pending;
		pending = null;
		if (last !== null) onsettle(last);
	}

	function position(e: PointerEvent): number | null {
		const svg = (e.currentTarget as SVGGraphicsElement).ownerSVGElement;
		const matrix = svg?.getScreenCTM()?.inverse();
		if (!svg || !matrix) return null;
		return new DOMPoint(e.clientX, e.clientY).matrixTransform(matrix).y;
	}

	function down(e: PointerEvent) {
		if (!editing || e.button !== 0) return;
		e.preventDefault();
		(e.currentTarget as Element).setPointerCapture(e.pointerId);
		(e.currentTarget as SVGGElement).focus();
		dragging = true;
	}

	function drag(e: PointerEvent) {
		if (!dragging) return;
		const where = position(e);
		if (where !== null) move(at(where));
	}

	function up() {
		if (!dragging) return;
		dragging = false;
		settle();
	}

	function key(e: KeyboardEvent) {
		if (!editing) return;
		const direction =
			e.key === 'ArrowUp' || e.key === 'ArrowRight'
				? 1
				: e.key === 'ArrowDown' || e.key === 'ArrowLeft'
					? -1
					: 0;
		if (direction === 0) return;
		e.preventDefault();
		const next = stepped(pending ?? value, direction);
		if (Number(next) < min || Number(next) > max) return;
		move(next);
		if (timer) clearTimeout(timer);
		timer = setTimeout(settle, 800);
	}
</script>

{#if editing && wide}
	<g
		class="handle"
		class:dragging
		role="slider"
		tabindex="0"
		aria-label={label}
		aria-valuenow={Number(value)}
		aria-valuetext={valueText}
		aria-valuemin={min}
		aria-valuemax={max}
		aria-orientation="vertical"
		onpointerdown={down}
		onpointermove={drag}
		onpointerup={up}
		onpointercancel={up}
		onkeydown={key}
		onblur={settle}
	>
		<path d={path} class="line" stroke-width={width} stroke-dasharray={dash} />
		<path d={path} class="grip" />
		<circle cx={x} cy={y} r="11" class="ring" />
		<circle cx={x} cy={y} r="6" class="knob" class:unset={!set} />
	</g>
{:else}
	<g aria-hidden="true">
		<path d={path} class="line" stroke-width={width} stroke-dasharray={dash} />
	</g>
{/if}

<style>
	.line {
		fill: none;
		stroke: var(--color-ink);
	}
	/* A target wider than the line: easy to grab, still precise. */
	.grip {
		fill: none;
		stroke: transparent;
		stroke-width: 18;
	}
	.handle {
		cursor: grab;
		touch-action: none;
		outline: none;
	}
	.handle.dragging {
		cursor: grabbing;
	}
	.knob {
		fill: var(--color-ink);
		stroke: white;
		stroke-width: 2;
	}
	.knob.unset {
		fill: white;
		stroke: var(--color-ink);
	}
	.ring {
		fill: none;
		stroke: var(--color-primary);
		stroke-width: 2.5;
		visibility: hidden;
	}
	.handle:hover .ring,
	.handle:focus-visible .ring,
	.handle.dragging .ring {
		visibility: visible;
	}
</style>
